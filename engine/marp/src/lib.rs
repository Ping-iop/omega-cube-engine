//! Offline multilingual routing. Evidence scores are supplied only by a scoped caller.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
mod scheduler;
pub use scheduler::*;

#[derive(Deserialize)]
pub struct Domain {
    pub subdomains: Vec<String>,
    pub keywords: Vec<String>,
}
static DOMAINS: LazyLock<BTreeMap<String, Domain>> = LazyLock::new(|| {
    let mut m: BTreeMap<String, Domain> =
        serde_json::from_str(include_str!("taxonomy.json")).expect("embedded taxonomy");
    for (name, words) in [
        (
            "math",
            "matematica matematicas ecuacion teorema demostracion calculo algebra geometria estadistica probabilidad entropia derivada matriz calcula calculate suma sum igualdad equality",
        ),
        (
            "code",
            "codigo programacion funcion clase compilar algoritmo datos programar base_de_datos",
        ),
        (
            "science",
            "fisica quimica biologia ciencia experimento molecula atomo celula evolucion cuantica relatividad adn proteina neurona energy energia gravity gravedad mars marte water agua temperature temperatura astronomy astronomia",
        ),
        (
            "engineering",
            "ingenieria circuito voltaje mecanica estructura actuador propulsión camera camara cmos",
        ),
        (
            "language",
            "lengua lenguaje gramatica traduccion traduce ensayo poema cuento literatura linguistica sintaxis",
        ),
        (
            "law",
            "ley derecho contrato tribunal judicial estatuto patente",
        ),
        (
            "medical",
            "medicina medico diagnostico tratamiento medicamento cirugia paciente sintoma enfermedad terapia",
        ),
        (
            "business",
            "negocios empresa finanzas ingresos ganancia estrategia mercado inversion accion",
        ),
        (
            "philosophy",
            "filosofia etica epistemologia metafisica logica conciencia existencia moral",
        ),
        ("gaming", "juego videojuego jugador nivel estrategia logro"),
    ] {
        m.get_mut(name)
            .unwrap()
            .keywords
            .extend(words.split_whitespace().map(fold));
    }
    m
});
pub fn domains() -> &'static BTreeMap<String, Domain> {
    &DOMAINS
}
fn fold(t: &str) -> String {
    t.nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
}
pub const LABELS: [&str; 12] = [
    "math",
    "code",
    "science",
    "engineering",
    "language",
    "law",
    "medical",
    "business",
    "philosophy",
    "gaming",
    "general",
    "memory",
];
pub fn grammar() -> String {
    format!(
        "root ::= ({})",
        LABELS
            .iter()
            .map(|k| format!("\"{k}\""))
            .collect::<Vec<_>>()
            .join(" | ")
    )
}
pub fn policy_for(name: &str) -> String {
    match name.to_ascii_lowercase().as_str() {
        "math" => "MATHEMATICS".into(),
        "science" => "PHYSICS".into(),
        "code" => "COMPUTER_SCIENCE".into(),
        "engineering" => "ENGINEERING_CAMERA".into(),
        "medical" | "biology" => "BIOLOGY_HUMAN".into(),
        "language" | "general" | "business" | "law" | "gaming" | "memory" | "philosophy" => {
            "GENERAL".into()
        }
        _ => name.to_ascii_uppercase(),
    }
}
fn canonical(name: &str) -> String {
    match name.to_ascii_lowercase().as_str() {
        "mathematics" => "math".into(),
        "computer_science" => "code".into(),
        "physics" | "chemistry" | "astrophysics" => "science".into(),
        "engineering_camera" => "engineering".into(),
        "biology_human" | "biology" => "medical".into(),
        _ => name.to_ascii_lowercase(),
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Score {
    pub domain: String,
    pub keyword: f64,
    pub support: f64,
    pub total: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Ticket {
    pub domain: Option<String>,
    pub policy: Option<String>,
    pub reason: String,
    pub scores: Vec<Score>,
    pub bias_detected: bool,
    pub depth: String,
    pub format: String,
    pub audience: String,
    pub active_shards: Vec<String>,
    pub estimated_mib: u64,
}
pub fn route(q: &str, explicit: Option<&str>, support: &BTreeMap<String, f64>) -> Result<Ticket> {
    ensure!(!q.trim().is_empty() && q.len() <= 65536, "invalid_question");
    let t = fold(q);
    let words: BTreeSet<_> = t
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty())
        .collect();
    let any = |s: &str| s.split_whitespace().any(|w| words.contains(w));
    let mut priors = BTreeMap::new();
    for (name, &v) in support {
        let key = canonical(name);
        ensure!(
            domains().contains_key(&key) && (0.0..=1.0).contains(&v),
            "invalid_support"
        );
        let entry = priors.entry(key).or_insert(0_f64);
        *entry = entry.max(v);
    }
    let mut scores = Vec::new();
    for (key, d) in domains() {
        let hits = words
            .iter()
            .filter(|w| d.keywords.iter().any(|k| k == **w))
            .count();
        let mut k = hits as f64;
        if key == "code" && t.contains("base de datos") {
            k += 1.;
        }
        if key == "math" && q.chars().any(|c| c.is_ascii_digit()) && q.contains(['+', '*', '=']) {
            k += 1.;
        }
        if key == "language"
            && words.contains("write")
            && k == 1.
            && any("sum equality code function")
        {
            k = 0.;
        }
        let g = priors.get(key).copied().unwrap_or_default();
        if k > 0. || g > 0. {
            scores.push(Score {
                domain: key.clone(),
                keyword: k,
                support: g,
                total: 0.,
            });
        }
    }
    let max = scores.iter().map(|s| s.keyword).fold(1., f64::max);
    for s in &mut scores {
        s.keyword /= max;
        s.total = if priors.values().any(|v| *v > 0.) {
            0.4 * s.keyword + 0.6 * s.support
        } else {
            s.keyword
        };
    }
    scores.sort_by(|a, b| b.total.total_cmp(&a.total).then(a.domain.cmp(&b.domain)));
    let (domain, policy, reason) = if let Some(d) = explicit {
        let d = d.trim();
        ensure!(
            !d.is_empty()
                && d.len() <= 80
                && d.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
            "invalid_domain"
        );
        (Some(canonical(d)), Some(policy_for(d)), "explicit")
    } else if scores.is_empty() {
        (None, None, "no_match")
    } else if scores.len() > 1 && (scores[0].total - scores[1].total).abs() < 1e-9 {
        (None, None, "tie")
    } else {
        let top = &scores[0];
        let mut p = policy_for(&top.domain);
        if top.domain == "science" {
            if any("mars marte astronomy astronomia") {
                p = "ASTROPHYSICS".into();
            } else if any("water agua quimica chemistry") {
                p = "CHEMISTRY".into();
            }
        }
        (
            Some(top.domain.clone()),
            Some(p),
            if top.support > 0. {
                "combined"
            } else {
                "keyword"
            },
        )
    };
    Ok(Ticket {
        domain,
        policy,
        reason: reason.into(),
        scores,
        bias_detected: any("obviously claramente siempre never nunca"),
        depth: if any("advanced detailed deep detallado avanzada profundo") {
            "deep"
        } else {
            "standard"
        }
        .into(),
        format: if any("json") {
            "json"
        } else if any("table tabla") {
            "table"
        } else {
            "text"
        }
        .into(),
        audience: if any("beginner principiante simple") {
            "beginner"
        } else if any("expert experto") {
            "expert"
        } else {
            "general"
        }
        .into(),
        active_shards: vec![],
        estimated_mib: 0,
    })
}
pub fn softmax(logits: &[f64], temperature: f64) -> Result<Vec<f64>> {
    ensure!(
        temperature.is_finite()
            && temperature > 0.
            && !logits.is_empty()
            && logits.iter().all(|v| v.is_finite()),
        "invalid_logits"
    );
    let max = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut out: Vec<_> = logits
        .iter()
        .map(|v| ((v - max) / temperature).exp())
        .collect();
    let z = out.iter().sum::<f64>();
    for v in &mut out {
        *v /= z;
    }
    Ok(out)
}
pub fn uncertainty(logits: &[f64]) -> Result<f64> {
    let p = softmax(logits, 1.)?;
    if p.len() < 2 {
        return Ok(0.);
    }
    Ok(-p
        .iter()
        .filter(|&&v| v > 0.)
        .map(|v| v * v.ln())
        .sum::<f64>()
        / (p.len() as f64).ln())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calibration() {
        assert_eq!(softmax(&[1000., 1000.], 1.).unwrap(), [0.5, 0.5]);
        assert!(softmax(&[1.], 0.).is_err());
        assert_eq!(uncertainty(&[1., 1.]).unwrap(), 1.);
    }
    #[test]
    fn ambiguous() {
        for q in ["hello", "Rust y gravedad", "ley y álgebra"] {
            assert!(route(q, None, &BTreeMap::new()).unwrap().policy.is_none());
        }
    }
    #[test]
    fn override_and_alias() {
        let r = route("law", Some("PHYSICS"), &BTreeMap::new()).unwrap();
        assert_eq!(r.policy.unwrap(), "PHYSICS");
        let priors = BTreeMap::from([("science".into(), 0.5), ("PHYSICS".into(), 1.)]);
        let r = route("physics", None, &priors).unwrap();
        assert_eq!(r.scores.len(), 1);
        assert_eq!(r.scores[0].total, 1.);
    }
    #[test]
    fn whole_words() {
        assert!(
            route("trust", None, &BTreeMap::new())
                .unwrap()
                .domain
                .is_none()
        );
        assert!(grammar().contains("\"math\""));
    }
}

/// Optional compatibility mode. The caller provides a bounded local transport.
pub fn classify_with(q: &str, send: impl FnOnce(&str, &str) -> Result<String>) -> Result<String> {
    ensure!(!q.trim().is_empty() && q.len() <= 65536, "invalid_question");
    let s = fold(q);
    let tokens: BTreeSet<_> = s
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .collect();
    for (label, words) in [
        (
            "gaming",
            "juego game rpg roguelike minecraft fortnite steam gaming gamer jugador videojuego",
        ),
        (
            "business",
            "oferta demanda mercado economia precio inflacion pib gdp",
        ),
        (
            "memory",
            "recuerda remember preferencia preference configuracion perfil profile ajuste setting",
        ),
        (
            "general",
            "video imagen image audio foto photo editar edit generar generate dibuj draw pintar paint",
        ),
    ] {
        if words.split_whitespace().any(|w| tokens.contains(w)) {
            return Ok(label.to_owned());
        }
    }
    let prompt = include_str!("prompt.txt")
        .trim_end()
        .replace("\r\n", "\n")
        .replace("{domains}", &LABELS.join(", "))
        .replace("{query}", &q.chars().take(300).collect::<String>());
    let answer = send(&prompt, &grammar())?.trim().to_ascii_lowercase();
    ensure!(LABELS.contains(&answer.as_str()), "unrecognized_domain");
    Ok(answer)
}
#[test]
fn optional_classifier() {
    assert_eq!(
        classify_with("juego", |_, _| panic!("unexpected request")).unwrap(),
        "gaming"
    );
    assert!(classify_with("xyz", |_, _| Ok("invalid".into())).is_err());
    assert!(classify_with("xyz", |_, _| anyhow::bail!("offline")).is_err());
    assert_eq!(
        classify_with("teorema", |q, g| {
            assert!(q.ends_with("teorema\ndomain:"));
            assert!(g.contains("math"));
            Ok("math".into())
        })
        .unwrap(),
        "math"
    );
}
