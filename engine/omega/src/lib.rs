//! Immutable Omega-Cube graph. Construct a validated generation before publishing it.
#![forbid(unsafe_code)]
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::File,
    io::{Read, Write},
    path::Path,
};
mod analysis;
mod json;
mod search;
pub mod vector;
pub use analysis::*;
pub use search::*;
#[cfg(test)]
mod tests;
const LIMIT: usize = 16 * 1024 * 1024;
type Extra = BTreeMap<String, Value>;
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Node {
    pub node_id: String,
    pub node_type: String,
    pub content: String,
    pub hierarchies: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quarantined_paths: Vec<String>,
    pub confidence: f64,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub associations: Vec<String>,
    #[serde(default)]
    pub lineage: Vec<String>,
    pub hue_origin: Option<String>,
    pub hue: Option<f64>,
    pub saturation: Option<f64>,
    #[serde(default)]
    pub tensor_position: Vec<f64>,
    pub gray_scale: Option<BTreeMap<String, f64>>,
    #[serde(flatten)]
    pub extra: Extra,
}
impl Node {
    pub fn axiom(id: &str, path: &str, text: &str) -> Self {
        Self {
            node_id: id.into(),
            node_type: "AXIOM".into(),
            content: text.into(),
            hierarchies: vec![path.into()],
            confidence: 1.,
            ..Default::default()
        }
    }
    pub fn gray(&self) -> f64 {
        let Some(g) = &self.gray_scale else {
            return self.confidence;
        };
        [
            ("factuality", 0.35),
            ("relevance", 0.25),
            ("recency", 0.10),
            ("coherence", 0.15),
            ("provenance", 0.10),
            ("specificity", 0.05),
        ]
        .iter()
        .map(|(k, w)| g.get(*k).copied().unwrap_or(50.) / 100. * w)
        .sum()
    }
    pub fn strength(&self) -> f64 {
        let depth = self.lineage.len().saturating_sub(1);
        self.saturation
            .unwrap_or(1.)
            .min(0.7_f64.powi(depth as i32))
    }
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Edge {
    pub source: String,
    pub target: String,
    pub edge_type: String,
    #[serde(flatten)]
    pub extra: Extra,
}
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Snapshot {
    #[serde(default)]
    pub version: u32,
    pub nodes: BTreeMap<String, Node>,
    pub axiom_ids: Vec<String>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    #[serde(flatten)]
    pub extra: Extra,
}
impl Snapshot {
    pub fn insert(&mut self, n: Node) -> Result<()> {
        ensure!(!self.nodes.contains_key(&n.node_id), "duplicate_node");
        if n.node_type == "AXIOM" {
            self.axiom_ids.push(n.node_id.clone());
        }
        self.nodes.insert(n.node_id.clone(), n);
        Ok(())
    }
}
pub fn path_key(s: &str) -> Result<String> {
    ensure!(
        !s.is_empty()
            && s.len() <= 384
            && s.split(['.', '/']).count() <= 32
            && s.split(['.', '/']).all(|p| !p.is_empty()
                && p.chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '-')),
        "invalid_path"
    );
    Ok(s.replace('/', ".").to_uppercase())
}
fn unit(x: f64) -> bool {
    (0.0..=1.).contains(&x)
}
fn validate(s: &Snapshot) -> Result<()> {
    ensure!(
        matches!(s.version, 0 | 2 | 3 | 4) && s.nodes.len() <= 50000 && s.edges.len() <= 200000,
        "invalid_snapshot"
    );
    let roots: BTreeSet<_> = s.axiom_ids.iter().collect();
    ensure!(
        roots.len() == s.axiom_ids.len() && roots.iter().all(|r| s.nodes.contains_key(*r)),
        "invalid_roots"
    );
    let mut links: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
    let mut incoming: BTreeMap<_, usize> = s.nodes.keys().map(|id| (id, 0)).collect();
    for (id, n) in &s.nodes {
        ensure!(
            id == &n.node_id
                && !id.is_empty()
                && id.len() <= 128
                && id.chars().all(|c| c.is_alphanumeric() || "_.-".contains(c)),
            "invalid_id"
        );
        ensure!(
            matches!(
                n.node_type.as_str(),
                "AXIOM" | "CONCEPT" | "INSTANCE" | "SUMMARY" | "SESSION"
            ) && roots.contains(id) == (n.node_type == "AXIOM"),
            "invalid_type"
        );
        ensure!(
            !n.content.trim().is_empty()
                && n.content.len() <= 65536
                && unit(n.confidence)
                && n.hue.is_none_or(|v| (0.0..=360.).contains(&v))
                && n.saturation.is_none_or(unit)
                && n.gray_scale
                    .as_ref()
                    .is_none_or(|g| g.values().all(|v| (0.0..=100.).contains(v)))
                && n.tensor_position.len() <= 32
                && n.tensor_position.iter().copied().all(unit),
            "invalid_value"
        );
        ensure!(
            ((1..=32).contains(&n.hierarchies.len()) && n.quarantined_paths.is_empty()
                || n.hierarchies.is_empty()
                    && (1..=32).contains(&n.quarantined_paths.len())
                    && n.quarantined_paths.iter().any(|h| path_key(h).is_err()))
                && n.tags.len() <= 256
                && n.associations.len() <= 4096
                && n.associations
                    .iter()
                    .all(|a| a != id && s.nodes.contains_key(a)),
            "invalid_links"
        );
        for h in &n.hierarchies {
            path_key(h)?;
        }
        let line = &n.lineage;
        ensure!(
            line.len() <= 64
                && line.iter().collect::<BTreeSet<_>>().len() == line.len()
                && line.iter().all(|i| s.nodes.contains_key(i)),
            "invalid_lineage"
        );
        if !line.is_empty() {
            ensure!(
                line.last() == Some(id)
                    && roots.contains(&line[0])
                    && n.hue_origin.as_ref().is_none_or(|h| h == &line[0])
                    && (!roots.contains(id) || line.len() == 1),
                "invalid_origin"
            );
            let hybrid = n.hue_origin.is_none()
                && line.len() >= 3
                && line[..line.len() - 1].iter().all(|p| roots.contains(p));
            if hybrid {
                ensure!(
                    n.saturation.is_some() && n.node_type != "AXIOM",
                    "invalid_hybrid"
                );
                continue;
            }
            for (i, parent) in line.iter().enumerate().take(line.len() - 1) {
                let p = &s.nodes[parent];
                ensure!(
                    (i == 0 && p.lineage.is_empty()) || p.lineage == line[..=i],
                    "broken_lineage"
                );
            }
        } else {
            ensure!(
                n.hue_origin
                    .as_ref()
                    .is_none_or(|h| h == id && roots.contains(id)),
                "unverified_origin"
            );
        }
    }
    for e in &s.edges {
        let a = s.nodes.get(&e.source).context("unknown_source")?;
        let b = s.nodes.get(&e.target).context("unknown_target")?;
        let legal = matches!(
            (
                a.node_type.as_str(),
                e.edge_type.as_str(),
                b.node_type.as_str()
            ),
            ("AXIOM" | "CONCEPT", "HIERARCHICAL", "CONCEPT" | "INSTANCE")
                | ("CONCEPT", "ASSOCIATION", "AXIOM" | "INSTANCE" | "CONCEPT")
                | ("CONCEPT", "CAUSAL", "CONCEPT" | "INSTANCE")
                | ("CONCEPT", "SUMMARY_OF", "SUMMARY")
                | ("SUMMARY", "SUMMARY_OF", "CONCEPT" | "INSTANCE")
                | ("INSTANCE", "ASSOCIATION", "CONCEPT" | "INSTANCE")
                | ("SESSION", "TEMPORAL", "CONCEPT" | "INSTANCE")
        );
        ensure!(e.source != e.target && legal, "invalid_edge");
        if e.edge_type == "HIERARCHICAL" {
            links.entry(&e.source).or_default().push(&e.target);
            *incoming.get_mut(&e.target).unwrap() += 1;
        }
    }
    let mut ready: VecDeque<_> = incoming
        .iter()
        .filter(|(_, n)| **n == 0)
        .map(|(id, _)| *id)
        .collect();
    let mut count = 0;
    while let Some(id) = ready.pop_front() {
        count += 1;
        for child in links.get(id).into_iter().flatten() {
            let deg = incoming.get_mut(*child).unwrap();
            *deg -= 1;
            if *deg == 0 {
                ready.push_back(child);
            }
        }
    }
    ensure!(count == s.nodes.len(), "hierarchy_cycle");
    Ok(())
}
pub struct Graph {
    data: Snapshot,
    index: BTreeMap<String, Features>,
    neighbors: BTreeMap<String, BTreeSet<String>>,
}
impl Graph {
    pub fn new(mut data: Snapshot) -> Result<Self> {
        validate(&data)?;
        data.version = 4;
        let index = data
            .nodes
            .iter()
            .map(|(id, n)| Ok((id.clone(), Features::new(n)?)))
            .collect::<Result<_>>()?;
        let mut neighbors: BTreeMap<_, BTreeSet<_>> = data
            .nodes
            .iter()
            .map(|(k, n)| (k.clone(), n.associations.iter().cloned().collect()))
            .collect();
        for e in &data.edges {
            neighbors
                .get_mut(&e.source)
                .unwrap()
                .insert(e.target.clone());
        }
        Ok(Self {
            data,
            index,
            neighbors,
        })
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= LIMIT, "file_too_large");
        let json: json::Unique = serde_json::from_slice(bytes)?;
        Self::new(serde_json::from_value(json.0)?)
    }
    pub fn open(path: &Path) -> Result<Self> {
        Self::import(path, false)
    }
    pub fn import(path: &Path, quarantine: bool) -> Result<Self> {
        let f = File::open(path)?;
        ensure!(f.metadata()?.is_file(), "regular_file_required");
        let mut b = vec![];
        f.take(LIMIT as u64 + 1).read_to_end(&mut b)?;
        if !quarantine {
            return Self::parse(&b);
        }
        ensure!(b.len() <= LIMIT, "file_too_large");
        let json: json::Unique = serde_json::from_slice(&b)?;
        let mut s: Snapshot = serde_json::from_value(json.0)?;
        ensure!(s.version < 4, "legacy_only");
        for n in s.nodes.values_mut() {
            if n.hierarchies.iter().any(|h| path_key(h).is_err()) {
                ensure!(n.quarantined_paths.is_empty(), "invalid_quarantine");
                n.quarantined_paths = std::mem::take(&mut n.hierarchies);
            }
        }
        Self::new(s)
    }
    pub fn snapshot(&self) -> &Snapshot {
        &self.data
    }
    pub fn save_new(&self, path: &Path) -> Result<()> {
        let dest = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let bytes = serde_json::to_vec(&self.data)?;
        ensure!(bytes.len() <= LIMIT, "file_too_large");
        Self::parse(&bytes)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dest)?;
        tmp.write_all(&bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(path)?;
        Ok(())
    }
    pub fn stats(&self) -> Value {
        let mut counts = BTreeMap::new();
        for n in self.data.nodes.values() {
            *counts.entry(&n.node_type).or_insert(0usize) += 1;
        }
        serde_json::json!({"version":4,"quarantined":self.data.nodes.values().filter(|n|!n.quarantined_paths.is_empty()).count(),"nodes":self.data.nodes.len(),"types":counts,"edges":self.data.edges.len(),"associations":self.data.nodes.values().map(|n|n.associations.len()).sum::<usize>()})
    }
}
