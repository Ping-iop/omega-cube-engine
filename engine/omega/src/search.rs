use super::*;
use vector::{DIM, dot, encode, terms};
pub(super) struct Features {
    paths: Vec<String>,
    terms: BTreeSet<String>,
    pub(super) v: Box<[f64; DIM]>,
}
impl Features {
    pub(super) fn new(n: &Node) -> Result<Self> {
        let paths = n
            .hierarchies
            .iter()
            .map(|h| path_key(h))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            v: Box::new(encode(
                &n.content,
                n.hierarchies.first().map_or("", String::as_str),
            )),
            terms: terms(&n.content),
            paths,
        })
    }
}
#[derive(Debug, Clone, Copy, Default, clap::ValueEnum, PartialEq)]
pub enum Mode {
    Holographic,
    Hierarchical,
    Multisignal,
    Diffusion,
    #[default]
    Combined,
}
#[derive(Debug, Serialize, PartialEq)]
pub struct Hit {
    pub id: String,
    pub score: f64,
    pub overlap: f64,
    pub cosine: f64,
    pub strength: f64,
}
#[derive(Default)]
pub struct ContextBlock {
    pub ids: Vec<String>,
    pub text: String,
}
fn descendant(path: &str, scope: &str) -> bool {
    path == scope || path.strip_prefix(scope).is_some_and(|s| s.starts_with('.'))
}
impl Graph {
    pub(super) fn eligible(&self, id: &str, scope: &str) -> bool {
        let n = &self.data.nodes[id];
        let valid = |key: &str| {
            let p = &self.data.nodes[key];
            !p.hierarchies.is_empty()
                && p.confidence >= 0.3
                && p.strength() >= 0.24
                && self.index[key].paths.iter().all(|h| descendant(h, scope))
        };
        valid(id)
            && (n.node_type == "AXIOM" || !n.lineage.is_empty())
            && n.lineage.len() <= 5
            && n.lineage.iter().all(|i| valid(i))
    }
    pub fn search(&self, q: &str, scope: &str, limit: usize, mode: Mode) -> Result<Vec<Hit>> {
        let scope = path_key(scope)?;
        ensure!(
            (1..=100).contains(&limit) && q.len() <= 65536 && !q.trim().is_empty(),
            "invalid_query"
        );
        let words = terms(q);
        let v = encode(q, "");
        let mut rows = vec![];
        if words.is_empty() {
            return Ok(rows);
        }
        for (id, f) in &self.index {
            if !self.eligible(id, &scope) {
                continue;
            }
            let n = &self.data.nodes[id];
            let cosine = dot(&v, &f.v).clamp(-1., 1.);
            let overlap = words.intersection(&f.terms).count() as f64 / words.len() as f64;
            let depth = f
                .paths
                .iter()
                .map(|p| p.matches('.').count())
                .min()
                .unwrap_or_default()
                - scope.matches('.').count();
            let quality = n.confidence * n.gray() * n.strength();
            let semantic = 0.70 * overlap + 0.30 * cosine.max(0.);
            let score = match mode {
                Mode::Holographic => cosine,
                Mode::Hierarchical => semantic / (1. + 0.1 * depth as f64),
                Mode::Multisignal => semantic * quality,
                Mode::Combined | Mode::Diffusion => semantic * (0.75 + 0.25 * quality),
            };
            rows.push(Hit {
                id: id.clone(),
                score,
                overlap,
                cosine,
                strength: n.strength(),
            });
        }
        if matches!(mode, Mode::Combined | Mode::Diffusion)
            && rows.iter().any(|r| !self.neighbors[&r.id].is_empty())
        {
            let positions: BTreeMap<&str, usize> = rows
                .iter()
                .enumerate()
                .map(|(i, h)| (h.id.as_str(), i))
                .collect();
            let mut mass: Vec<_> = rows.iter().map(|r| r.score).collect();
            for _ in 0..3 {
                let mut new: Vec<_> = rows.iter().map(|r| 0.8 * r.score).collect();
                for (i, h) in rows.iter().enumerate() {
                    let adj: Vec<_> = self.neighbors[&h.id]
                        .iter()
                        .filter_map(|a| positions.get(a.as_str()))
                        .collect();
                    if adj.is_empty() {
                        new[i] += 0.2 * mass[i];
                    } else {
                        let share = 0.2 * mass[i] / adj.len() as f64;
                        for &j in adj {
                            new[j] += share;
                        }
                    }
                }
                mass = new;
            }
            for (h, m) in rows.iter_mut().zip(mass) {
                h.score = if mode == Mode::Diffusion {
                    m
                } else {
                    0.8 * h.score + 0.2 * m
                };
            }
        }
        rows.retain(|h| {
            h.score > 0. && (mode == Mode::Holographic || mode == Mode::Diffusion || h.overlap > 0.)
        });
        let cmp = |a: &Hit, b: &Hit| b.score.total_cmp(&a.score).then_with(|| a.id.cmp(&b.id));
        if rows.len() > limit {
            rows.select_nth_unstable_by(limit, cmp);
            rows.truncate(limit);
        }
        rows.sort_by(cmp);
        Ok(rows)
    }
    pub fn context(&self, q: &str, domain: &str, branch: &str) -> Result<ContextBlock> {
        ensure!(!path_key(domain)?.contains('.'), "invalid_domain");
        let scope = format!("{domain}.{}", path_key(branch)?);
        let mut ctx = ContextBlock::default();
        for hit in self.search(q, &scope, 8, Mode::Combined)? {
            let line = serde_json::to_string(
                &serde_json::json!({"id":hit.id,"data":self.data.nodes[&hit.id].content}),
            )?;
            if line.len() > 2048 || ctx.text.len() + line.len() + 1 > 4096 {
                continue;
            }
            ctx.ids.push(hit.id);
            ctx.text.push_str(&line);
            ctx.text.push('\n');
            if ctx.ids.len() == 3 {
                break;
            }
        }
        Ok(ctx)
    }
    pub fn suggest(&self, prefix: &str, scope: &str, limit: usize) -> Result<Vec<(String, usize)>> {
        let scope = path_key(scope)?;
        ensure!(
            (1..=100).contains(&limit) && prefix.len() <= 128,
            "invalid_limit"
        );
        let p = prefix.to_lowercase();
        let mut counts = BTreeMap::new();
        for (id, f) in &self.index {
            if self.eligible(id, &scope) {
                for t in f.terms.iter().filter(|t| t.starts_with(&p)) {
                    *counts.entry(t.clone()).or_insert(0) += 1;
                }
            }
        }
        let mut list: Vec<_> = counts.into_iter().collect();
        list.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        list.truncate(limit);
        Ok(list)
    }
}
