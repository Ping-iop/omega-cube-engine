mod stdio;
use anyhow::Result;
use clap::Parser;
use omega_cube::{Graph, Mode, Node};
use serde_json::json;
use std::path::PathBuf;
#[path = "../../cli.rs"]
mod cli;
#[derive(Parser)]
#[command(version, about = "Inspect, import or query memory")]
struct Args {
    #[arg(long,value_parser=["en","es"],help="Help language")]
    lang: Option<String>,
    file: PathBuf,
    #[arg(long,requires="scope",conflicts_with_all=["query","suggest","provenance","quarantine","ingest","associate","add"],help="Read scoped tool requests from standard input")]
    stdio: bool,
    #[arg(long, requires = "query")]
    #[arg(help = "Run an offline cube move")]
    assemble: bool,
    #[arg(long, requires = "assemble")]
    expand: bool,
    #[arg(long, requires = "assemble", default_value_t = 0.3)]
    threshold: f64,
    #[arg(long, requires = "scope")]
    #[arg(help = "Return provenance without the stored text")]
    provenance: bool,
    #[arg(long,requires_all=["scope","out"])]
    #[arg(help = "Read paragraphs as unverified sessions")]
    ingest: Option<PathBuf>,
    #[arg(long, requires = "out")]
    associate: Vec<String>,
    #[arg(long, requires = "out")]
    #[arg(help = "Isolate malformed legacy paths")]
    quarantine: bool,
    #[arg(long, requires = "scope", conflicts_with = "suggest")]
    query: Option<String>,
    #[arg(long, requires = "scope")]
    suggest: Option<String>,
    #[arg(long)]
    #[arg(help = "Select a hierarchy path")]
    scope: Option<String>,
    #[arg(long, value_enum, default_value = "combined")]
    mode: Mode,
    #[arg(long, default_value_t = 5)]
    limit: usize,
    #[arg(long)]
    #[arg(help = "Publish to a new file only")]
    out: Option<PathBuf>,
    /// Add a JSON node to a new file
    #[arg(long, requires = "out")]
    add: Option<String>,
}
fn main() -> Result<()> {
    let args = cli::parse::<Args>();
    let mut g = Graph::import(&args.file, args.quarantine)?;
    if args.stdio {
        return stdio::serve(g, args.scope.as_deref().unwrap(), args.out.as_deref());
    }
    if let Some(n) = args.add {
        let mut s = g.snapshot().clone();
        s.insert(serde_json::from_str::<Node>(&n)?)?;
        g = Graph::new(s)?;
    }
    if !args.associate.is_empty() {
        anyhow::ensure!(args.associate.len() == 2, "two_ids_required");
        let mut s = g.snapshot().clone();
        s.associate(&args.associate[0], &args.associate[1])?;
        g = Graph::new(s)?;
    }
    if let Some(path) = args.ingest {
        use std::io::Read;
        let mut content = String::new();
        std::fs::File::open(path)?
            .take(1048577)
            .read_to_string(&mut content)?;
        let scope = args.scope.as_deref().unwrap();
        let mut s = g.snapshot().clone();
        s.ingest(scope, &content)?;
        g = Graph::new(s)?;
    }
    let mut result = g.stats();
    if let Some(scope) = args.scope {
        if args.provenance {
            result["provenance"] = g.provenance(&scope)?;
        }
        if let Some(q) = args.query {
            if args.assemble {
                result["assembly"] = json!(g.cube_move(
                    &q,
                    &scope,
                    args.limit,
                    args.threshold,
                    args.expand,
                    None
                )?);
            }
            result["results"] = json!(g.search(&q, &scope, args.limit, args.mode)?);
        }
        if let Some(q) = args.suggest {
            result["suggestions"] = json!(g.suggest(&q, &scope, args.limit)?);
        }
    }
    if let Some(out) = args.out {
        g.save_new(&out)?;
    }
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
