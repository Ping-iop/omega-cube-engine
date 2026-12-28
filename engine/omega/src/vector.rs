use anyhow::{Result, ensure};
use md5::{Digest, Md5};
use rustfft::{FftPlanner, num_complex::Complex};
use sha1::Sha1;
use std::{collections::BTreeSet, sync::LazyLock};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
pub const DIM: usize = 256;
static STOP: LazyLock<BTreeSet<&str>> = LazyLock::new(|| {
    BTreeSet::from([
        "the",
        "a",
        "an",
        "is",
        "are",
        "was",
        "were",
        "be",
        "been",
        "being",
        "have",
        "has",
        "had",
        "do",
        "does",
        "did",
        "will",
        "would",
        "could",
        "should",
        "may",
        "might",
        "shall",
        "can",
        "need",
        "dare",
        "ought",
        "used",
        "to",
        "of",
        "in",
        "for",
        "on",
        "with",
        "at",
        "by",
        "from",
        "as",
        "into",
        "through",
        "during",
        "before",
        "after",
        "above",
        "below",
        "between",
        "out",
        "off",
        "over",
        "under",
        "again",
        "further",
        "then",
        "once",
        "here",
        "there",
        "when",
        "where",
        "why",
        "how",
        "all",
        "each",
        "every",
        "both",
        "few",
        "more",
        "most",
        "other",
        "some",
        "such",
        "no",
        "nor",
        "not",
        "only",
        "own",
        "same",
        "so",
        "than",
        "too",
        "very",
        "just",
        "because",
        "but",
        "and",
        "or",
        "if",
        "while",
        "about",
        "knowledge",
        "domain",
        "axiom",
        "concept",
        "instance",
    ])
});
pub fn terms(s: &str) -> BTreeSet<String> {
    let folded = s
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase();
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| {
            w.chars().count() > 1
                && !STOP.contains(*w)
                && !matches!(
                    *w,
                    "de" | "el"
                        | "en"
                        | "la"
                        | "al"
                        | "para"
                        | "por"
                        | "una"
                        | "que"
                        | "es"
                        | "las"
                        | "los"
                        | "del"
                        | "un"
                        | "se"
                        | "con"
                        | "como"
                        | "cual"
                )
        })
        .map(str::to_owned)
        .collect()
}
/// Hashing trick compatible with the 256-bin legacy encoder. No prefix cache.
pub fn encode(content: &str, hierarchy: &str) -> [f64; DIM] {
    let text = content.to_lowercase();
    let ws: Vec<_> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c| ".,;:!?()[]{}\"'-".contains(c)))
        .filter(|w| w.chars().count() > 1 && !STOP.contains(*w))
        .collect();
    let mut v = [0.; DIM];
    let mut add = |s: &str| {
        let pos = Md5::digest(s.as_bytes())[15] as usize;
        v[pos] += if Sha1::digest(s.as_bytes())[19] % 2 == 0 {
            1.
        } else {
            -1.
        };
    };
    for w in &ws {
        add(w);
    }
    for pair in ws.windows(2) {
        add(&format!("{}_{}", pair[0], pair[1]));
    }
    for w in hierarchy
        .to_lowercase()
        .replace(['.', '/'], " ")
        .split_whitespace()
        .filter(|w| w.chars().count() > 1)
    {
        add(w);
    }
    let norm = dot(&v, &v).sqrt();
    if norm > 0. {
        for x in &mut v {
            *x /= norm;
        }
    }
    v
}
pub fn dot(a: &[f64; DIM], b: &[f64; DIM]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>()
}
/// A real signal requires conjugate symmetry. Division by N follows rustfft's unscaled inverse.
pub fn bind(x: &[f64; DIM], key: &str, inverse: bool) -> Result<[f64; DIM]> {
    ensure!(
        !key.is_empty() && key.len() <= 512 && x.iter().all(|x| x.is_finite()),
        "invalid_binding"
    );
    let mut plan = FftPlanner::new();
    let mut v = x.map(|a| Complex::new(a, 0.));
    plan.plan_fft_forward(DIM).process(&mut v);
    for k in 1..DIM / 2 {
        let hash = sha2::Sha256::digest(format!("{key}/{k}").as_bytes());
        let phase = u32::from_le_bytes(hash[..4].try_into().unwrap()) as f64
            * std::f64::consts::TAU
            / 4294967296.0;
        let f = Complex::from_polar(1., if inverse { -phase } else { phase });
        v[k] *= f;
        v[DIM - k] *= f.conj();
    }
    plan.plan_fft_inverse(DIM).process(&mut v);
    let out = v.map(|z| z.re / DIM as f64);
    ensure!(out.iter().all(|x| x.is_finite()), "overflow");
    Ok(out)
}
pub fn mix_hues(pairs: &[(f64, f64)]) -> Option<f64> {
    let (mut x, mut y) = (0., 0.);
    for &(deg, weight) in pairs {
        if !deg.is_finite() || !weight.is_finite() || weight < 0. {
            return None;
        }
        let (s, c) = deg.to_radians().sin_cos();
        x += weight * c;
        y += weight * s;
    }
    (x.hypot(y) > 1e-12).then(|| y.atan2(x).to_degrees().rem_euclid(360.))
}
