//! Scoped MCP stdio adapter. No HTTP, file or model selection from the client.
use anyhow::{Context, Result, bail, ensure};
use omega_cube::{Graph, Mode, path_key};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Read, Write},
    path::Path,
};

struct Session {
    graph: Graph,
    path: String,
    writable: bool,
}
fn tools(writable: bool) -> Vec<Value> {
    let string = json!({"type":"string","maxLength":65536});
    let count = json!({"type":"integer","minimum":1,"maximum":100});
    let mut tools = vec![];
    let mut add = |name: &str, description: &str, properties: Value, required: &[&str]| {
        tools.push(json!({"name":format!("omega_cube_{name}"),"description":description,"inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}}));
    };
    add(
        "query",
        "Scoped search / Búsqueda en la rama",
        json!({"query":string,"top_k":count,"mode":{"enum":["combined","holographic","hierarchical","diffusion","multisignal"]}}),
        &["query"],
    );
    add(
        "multi_topic",
        "Search several topics / Consultar varios temas",
        json!({"query":string,"topics":string,"top_k_per_topic":count}),
        &["query", "topics"],
    );
    add(
        "patterns",
        "Inspect a one-hop assembly / Examinar un salto del grafo",
        json!({"query":string,"min_strength":{"type":"number","minimum":0,"maximum":1}}),
        &["query"],
    );
    add(
        "stats",
        "Eligible records / Registros admitidos",
        json!({}),
        &[],
    );
    add(
        "verify",
        "Verify lineage / Verificar linaje",
        json!({"node_id":string}),
        &["node_id"],
    );
    add(
        "diffuse",
        "Three diffusion steps / Tres pasos de difusión",
        json!({"query":string,"top_k":count}),
        &["query"],
    );
    if writable {
        add(
            "learn",
            "Stage unverified paragraphs / Preparar párrafos sin verificar",
            json!({"content":string}),
            &["content"],
        );
        add(
            "associate",
            "Connect two eligible records / Asociar dos registros admitidos",
            json!({"node_id1":string,"node_id2":string}),
            &["node_id1", "node_id2"],
        );
    }
    tools
}
impl Session {
    fn call(&mut self, name: &str, args: &Value) -> Result<Value> {
        let defs = tools(self.writable);
        let schema = &defs
            .iter()
            .find(|d| d["name"] == name)
            .context("unknown_tool")?["inputSchema"];
        for (key, value) in args.as_object().context("invalid_arguments")? {
            let p = &schema["properties"][key];
            ensure!(!p.is_null(), "unexpected_argument");
            if let Some(options) = p["enum"].as_array() {
                ensure!(options.contains(value), "unknown_mode");
            }
            match p["type"].as_str() {
                Some("integer") => ensure!(
                    value.as_u64().is_some_and(|n| (1..=100).contains(&n)),
                    "invalid_limit"
                ),
                Some("number") => ensure!(
                    value.as_f64().is_some_and(|v| (0.0..=1.).contains(&v)),
                    "invalid_threshold"
                ),
                Some("string") => ensure!(
                    value
                        .as_str()
                        .is_some_and(|v| v.len() <= 65536 && !v.trim().is_empty()),
                    "invalid_text"
                ),
                _ => (),
            }
        }
        let arg = |key: &str| args[key].as_str().context("missing_argument");
        let scope = &self.path;
        let g = &self.graph;
        Ok(match name {
            "omega_cube_stats" => {
                json!({"eligible":g.provenance(scope)?["@graph"].as_array().unwrap().len()})
            }
            "omega_cube_verify" => json!({"verdict":g.gate(&[arg("node_id")?.to_owned()],scope)?}),
            "omega_cube_patterns" => json!(g.cube_move(
                arg("query")?,
                scope,
                10,
                args["min_strength"].as_f64().unwrap_or(0.3),
                true,
                None
            )?),
            "omega_cube_query" | "omega_cube_diffuse" => {
                let mode = if name.ends_with("diffuse") {
                    Mode::Diffusion
                } else {
                    match args["mode"].as_str() {
                        Some("holographic") => Mode::Holographic,
                        Some("hierarchical") => Mode::Hierarchical,
                        Some("diffusion") => Mode::Diffusion,
                        Some("multisignal") => Mode::Multisignal,
                        _ => Mode::Combined,
                    }
                };
                let hits = g.search(
                    arg("query")?,
                    scope,
                    args["top_k"].as_u64().unwrap_or(10) as usize,
                    mode,
                )?;
                let rows:Vec<_>=hits.iter().map(|hit|json!({"hit":hit,"unverified_text":g.snapshot().nodes[&hit.id].content.chars().take(512).collect::<String>()})).collect();
                json!(rows)
            }
            "omega_cube_multi_topic" => {
                let q = arg("query")?;
                let topics: Vec<_> = arg("topics")?
                    .split(',')
                    .map(|t| format!("{q} {}", t.trim()))
                    .collect();
                let limit = args["top_k_per_topic"].as_u64().unwrap_or(3) as usize;
                ensure!((1..=32).contains(&topics.len()), "topic_count");
                let mut rows = vec![];
                for topic in topics {
                    rows.push(g.search(&topic, scope, limit, Mode::Combined)?);
                }
                json!(rows)
            }
            "omega_cube_learn" if self.writable => {
                let mut s = g.snapshot().clone();
                let n = s.ingest(scope, arg("content")?)?;
                self.graph = Graph::new(s)?;
                json!({"staged":n,"eligible":false})
            }
            "omega_cube_associate" if self.writable => {
                let (a, b) = (arg("node_id1")?, arg("node_id2")?);
                ensure!(
                    g.gate(&[a.into(), b.into()], scope)? == "APPROVED",
                    "out_of_scope"
                );
                let mut s = g.snapshot().clone();
                s.associate(a, b)?;
                self.graph = Graph::new(s)?;
                json!({"staged":true})
            }
            _ => bail!("unknown_tool"),
        })
    }
    fn dispatch(&mut self, r: Value) -> Option<Value> {
        let id = r.get("id")?;
        let result = match r["method"].as_str() {
            Some("initialize") => {
                let v = r["params"]["protocolVersion"]
                    .as_str()
                    .filter(|v| {
                        matches!(
                            *v,
                            "2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25"
                        )
                    })
                    .unwrap_or("2025-06-18");
                json!({"protocolVersion":v,"capabilities":{"tools":{}},"serverInfo":{"name":"omega-cube","version":env!("CARGO_PKG_VERSION")}})
            }
            Some("ping") => json!({}),
            Some("tools/list") => json!({"tools":tools(self.writable)}),
            Some("tools/call") => {
                let args = r["params"].get("arguments").cloned().unwrap_or(json!({}));
                let (err, text) =
                    match self.call(r["params"]["name"].as_str().unwrap_or_default(), &args) {
                        Ok(v) => (false, v.to_string()),
                        Err(_) => (true, "invalid_or_unavailable".to_owned()),
                    };
                json!({"isError":err,"content":[{"type":"text","text":text}]})
            }
            _ => {
                return Some(
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}}),
                );
            }
        };
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
}
pub fn serve(graph: Graph, scope: &str, out: Option<&Path>) -> Result<()> {
    ensure!(out.is_none_or(|p| !p.exists()), "destination_exists");
    let path = path_key(scope)?;
    ensure!(path.contains('.'), "branch_required");
    let mut session = Session {
        graph,
        path,
        writable: out.is_some(),
    };
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = vec![];
    loop {
        line.clear();
        if input.by_ref().take(262145).read_until(b'\n', &mut line)? == 0 {
            break;
        }
        ensure!(line.len() <= 262144, "message_too_large");
        let message = match serde_json::from_slice(&line) {
            Ok(r) => session.dispatch(r),
            Err(_) => Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            ),
        };
        if let Some(msg) = message {
            writeln!(output, "{msg}")?;
            output.flush()?;
        }
    }
    if let Some(file) = out {
        session.graph.save_new(file)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn session() -> Session {
        Session {
            path: "PHYSICS.LAB".into(),
            graph: Graph::parse(include_bytes!("../../fixtures/lab.json")).unwrap(),
            writable: false,
        }
    }
    #[test]
    fn scoped() {
        let mut s = session();
        assert_eq!(tools(false).len(), 6);
        assert_eq!(tools(true).len(), 8);
        assert!(s.call("omega_cube_learn", &json!({"content":"x"})).is_err());
        assert!(
            s.call(
                "omega_cube_query",
                &json!({"query":"energy","scope":"PHYSICS.OTHER"})
            )
            .is_err()
        );
        let msg=s.dispatch(json!({"id":1,"method":"tools/call","params":{"name":"omega_cube_query","arguments":{"query":"energy"}}})).unwrap().to_string();
        assert!(msg.contains("VELA"));
        assert!(!msg.contains("WRONG_BRANCH"));
    }
    #[test]
    fn staging() {
        let mut s = session();
        s.writable = true;
        assert!(
            s.call(
                "omega_cube_associate",
                &json!({"node_id1":"energy","node_id2":"excluded"})
            )
            .is_err()
        );
        assert_eq!(
            s.call("omega_cube_learn", &json!({"content":"energy claim"}))
                .unwrap()["staged"],
            1
        );
        assert_eq!(
            s.call("omega_cube_stats", &json!({})).unwrap()["eligible"],
            1
        );
        assert!(
            s.dispatch(json!({"method":"notifications/initialized"}))
                .is_none()
        );
    }
}
