//! Explicit graph operations, separate from the default provider path.
use super::*;
use serde_json::json;
use sha2::{Digest, Sha256};

#[derive(Debug, Serialize)]
pub struct Assembly {
    pub primary: Vec<String>,
    pub expanded: Vec<String>,
    pub verdict: &'static str,
    pub gray_min: f64,
    pub gray_mean: f64,
}
impl Graph {
    pub fn gate(&self, ids: &[String], scope: &str) -> Result<&'static str> {
        let path = path_key(scope)?;
        let count = ids
            .iter()
            .filter(|id| self.data.nodes.contains_key(*id) && self.eligible(id, &path))
            .count();
        Ok(if count == 0 {
            "VETOED"
        } else if count == ids.len() {
            "APPROVED"
        } else {
            "FLAGGED"
        })
    }
    /// A bounded, single-hop expansion. Associations outside the selected path are invisible.
    pub fn cube_move(
        &self,
        q: &str,
        scope: &str,
        k: usize,
        tau: f64,
        expand: bool,
        hue: Option<(f64, f64)>,
    ) -> Result<Assembly> {
        let path = path_key(scope)?;
        ensure!(
            unit(tau) && (1..=100).contains(&k) && !q.trim().is_empty() && q.len() <= 65536,
            "invalid_assembly"
        );
        if let Some((deg, tolerance)) = hue {
            ensure!(
                deg.is_finite() && (0.0..=180.).contains(&tolerance),
                "invalid_hue"
            );
        }
        let valid = |id: &str| {
            self.eligible(id, &path)
                && hue.is_none_or(|(h, t)| {
                    self.data.nodes[id]
                        .hue
                        .is_some_and(|v| ((h - v + 180.).rem_euclid(360.) - 180.).abs() <= t)
                })
        };
        let query = vector::encode(q, "");
        let mut ranks: Vec<_> = self
            .index
            .iter()
            .filter(|(id, _)| valid(id))
            .map(|(id, f)| (id, vector::dot(&query, &f.v)))
            .filter(|(_, v)| *v > 0. && *v >= tau)
            .collect();
        ranks.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        let primary: Vec<_> = ranks
            .into_iter()
            .take(k)
            .map(|(id, _)| id.clone())
            .collect();
        let mut expanded = vec![];
        let mut ids = primary.clone();
        if expand {
            for key in &primary {
                for id in &self.neighbors[key] {
                    if ids.len() == k {
                        break;
                    }
                    if valid(id) && !ids.contains(id) {
                        expanded.push(id.clone());
                        ids.push(id.clone());
                    }
                }
            }
        }
        let gray: Vec<_> = ids.iter().map(|id| self.data.nodes[id].gray()).collect();
        Ok(Assembly {
            primary,
            expanded,
            verdict: self.gate(&ids, &path)?,
            gray_min: gray.iter().copied().reduce(f64::min).unwrap_or_default(),
            gray_mean: gray.iter().sum::<f64>() / gray.len().max(1) as f64,
        })
    }
    /// An ID-only JSON-LD projection. Excludes content, tags and arbitrary extension fields.
    pub fn provenance(&self, scope: &str) -> Result<Value> {
        let path = path_key(scope)?;
        let mut entries = Vec::new();
        for (id, n) in &self.data.nodes {
            if !self.eligible(id, &path) {
                continue;
            }
            let parents: Vec<_> = n
                .lineage
                .iter()
                .filter(|p| *p != id)
                .map(|p| json!({"@id":format!("urn:omega:{p}")}))
                .collect();
            entries.push(json!({"@id":format!("urn:omega:{id}"),"@type":"prov:Entity","prov:wasDerivedFrom":parents,"omega:strength":n.strength()}));
        }
        Ok(
            json!({"@context":{"prov":"http://www.w3.org/ns/prov#","omega":"urn:omega:"},"@graph":entries}),
        )
    }
    pub fn multi_topic(&self, topics: &[String], scope: &str, limit: usize) -> Result<Vec<String>> {
        ensure!(!topics.is_empty() && topics.len() <= 32, "topic_count");
        let lists: Vec<_> = topics
            .iter()
            .map(|t| self.search(t, scope, limit, Mode::Combined))
            .collect::<Result<_>>()?;
        let mut out = vec![];
        for i in 0..limit {
            for hits in &lists {
                if let Some(h) = hits.get(i)
                    && !out.contains(&h.id)
                {
                    out.push(h.id.clone());
                    if out.len() == limit {
                        return Ok(out);
                    }
                }
            }
        }
        Ok(out)
    }
}
impl Snapshot {
    pub fn associate(&mut self, a: &str, b: &str) -> Result<()> {
        ensure!(
            a != b && self.nodes.contains_key(a) && self.nodes.contains_key(b),
            "invalid_association"
        );
        for (from, to) in [(a, b), (b, a)] {
            let links = &mut self.nodes.get_mut(from).unwrap().associations;
            if !links.iter().any(|id| id == to) {
                links.push(to.into());
            }
        }
        Ok(())
    }
    /// Import paragraphs as unverified sessions. They never become axioms automatically.
    pub fn ingest(&mut self, scope: &str, text: &str) -> Result<usize> {
        let path = path_key(scope)?;
        ensure!(text.len() <= 1048576, "input_limit");
        let normalized = text.replace("\r\n", "\n");
        let mut pending = BTreeMap::new();
        for item in normalized
            .split("\n\n")
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            ensure!(item.len() <= 65536, "paragraph_limit");
            let id = format!(
                "session-{:x}",
                Sha256::digest(format!("{path}\n{item}").as_bytes())
            );
            if let Some(n) = self.nodes.get(&id) {
                ensure!(
                    n.content == item
                        && n.hierarchies == [path.as_str()]
                        && n.node_type == "SESSION",
                    "id_collision"
                );
                continue;
            }
            let mut n = Node::axiom(&id, &path, item);
            n.node_type = "SESSION".into();
            n.confidence = 0.;
            pending.insert(id, n);
        }
        ensure!(self.nodes.len() + pending.len() <= 50000, "node_limit");
        let count = pending.len();
        self.nodes.append(&mut pending);
        Ok(count)
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Belief {
    pub mean: f64,
    pub variance: f64,
    pub immutable: bool,
    pub observations: u64,
}
impl Belief {
    pub fn observe(&mut self, value: f64, variance: f64) -> Result<f64> {
        ensure!(
            unit(self.mean)
                && unit(value)
                && self.variance.is_finite()
                && self.variance >= 0.
                && variance.is_finite()
                && variance > 0.,
            "invalid_evidence"
        );
        if self.immutable || self.variance == 0. {
            return Ok(0.);
        }
        let count = self.observations.checked_add(1).context("count_overflow")?;
        let scale = self.variance.max(variance);
        let a = self.variance / scale;
        let b = variance / scale;
        let gain = a / (a + b);
        let before = self.mean;
        let post = self.variance.min(variance) / (a + b);
        ensure!(post > 0., "variance_underflow");
        self.mean = (self.mean + gain * (value - self.mean)).clamp(0., 1.);
        self.variance = post;
        self.observations = count;
        Ok((self.mean - before).abs())
    }
}
/// Flag an explicit negation of the same normalized proposition for human review.
pub fn contradicts(a: &str, b: &str) -> bool {
    fn signature(s: &str) -> (bool, Vec<String>) {
        let mut negative = false;
        let mut terms = vec![];
        for w in s
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
            .map(str::to_lowercase)
        {
            if matches!(w.as_str(), "no" | "not" | "never" | "nunca") {
                negative = !negative;
            } else {
                terms.push(w);
            }
        }
        (negative, terms)
    }
    let (p, x) = signature(a);
    let (q, y) = signature(b);
    p != q && x == y && x.len() >= 2
}
/// Experimental deterministic annealing. All candidate scores are supplied by an offline caller.
pub fn anneal<T: Clone>(
    initial: T,
    steps: usize,
    mut seed: u64,
    score: impl Fn(&T) -> f64,
    neighbor: impl Fn(&T, u64) -> T,
) -> Result<(T, f64)> {
    ensure!(steps <= 100000 && seed != 0, "invalid_schedule");
    let mut state = initial;
    let mut energy = score(&state);
    ensure!(energy.is_finite(), "invalid_energy");
    let mut best = (state.clone(), energy);
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut temperature = 1.0_f64;
    for _ in 0..steps {
        let proposed = neighbor(&state, next());
        let e = score(&proposed);
        ensure!(e.is_finite(), "invalid_energy");
        if e < energy
            || (next() >> 11) as f64 / 9007199254740992.0 < ((energy - e) / temperature).exp()
        {
            state = proposed;
            energy = e;
        }
        if energy < best.1 {
            best = (state.clone(), energy);
        }
        temperature = (temperature * 0.985).max(1e-8);
    }
    Ok(best)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn lab() -> Graph {
        Graph::parse(include_bytes!("../../fixtures/lab.json")).unwrap()
    }
    #[test]
    fn gate() {
        let g = lab();
        for (ids, expected) in [
            (vec![], "VETOED"),
            (vec!["excluded"], "VETOED"),
            (vec!["energy", "excluded"], "FLAGGED"),
            (vec!["energy"], "APPROVED"),
        ] {
            assert_eq!(
                g.gate(
                    &ids.into_iter().map(str::to_owned).collect::<Vec<_>>(),
                    "PHYSICS.LAB"
                )
                .unwrap(),
                expected
            );
        }
    }
    #[test]
    fn expansion() {
        let mut s = lab().snapshot().clone();
        s.associate("energy", "excluded").unwrap();
        s.insert(Node::axiom("neighbor", "PHYSICS.LAB", "separate fact"))
            .unwrap();
        s.associate("neighbor", "energy").unwrap();
        let g = Graph::new(s).unwrap();
        let a = g
            .cube_move("energy", "PHYSICS.LAB", 3, 0.1, true, None)
            .unwrap();
        assert_eq!(a.primary, ["energy"]);
        assert_eq!(a.expanded, ["neighbor"]);
        assert_eq!(a.verdict, "APPROVED");
        assert!(
            !g.provenance("PHYSICS.LAB")
                .unwrap()
                .to_string()
                .contains("excluded")
        );
    }
    #[test]
    fn hybrid() {
        let mut s = lab().snapshot().clone();
        let mut n = Node::axiom("h", "PHYSICS.LAB", "energy");
        n.node_type = "CONCEPT".into();
        n.lineage = vec!["energy".into(), "excluded".into(), "h".into()];
        n.saturation = Some(0.9);
        s.insert(n).unwrap();
        assert_eq!(
            Graph::new(s)
                .unwrap()
                .gate(&["h".into()], "PHYSICS.LAB")
                .unwrap(),
            "VETOED"
        );
    }
    #[test]
    fn sessions() {
        let mut s = Snapshot::default();
        assert_eq!(s.ingest("D.K", "abc\n\ndef").unwrap(), 2);
        assert_eq!(s.ingest("D.K", "abc\r\n\r\ndef").unwrap(), 0);
        assert!(
            Graph::new(s)
                .unwrap()
                .context("abc", "D", "K")
                .unwrap()
                .ids
                .is_empty()
        );
    }
    #[test]
    fn observation() {
        let mut b = Belief {
            mean: 0.2,
            variance: 0.5,
            immutable: false,
            observations: 0,
        };
        b.observe(0.8, 0.5).unwrap();
        assert_eq!(b.mean, 0.5);
        assert_eq!(b.variance, 0.25);
        b.immutable = true;
        assert_eq!(b.observe(0., 1.).unwrap(), 0.);
        assert!(b.observe(0., 0.).is_err());
        assert_eq!(b.observations, 1);
    }
    #[test]
    fn conflict() {
        assert!(contradicts("El metal conduce", "El metal no conduce"));
        assert!(!contradicts("water is liquid", "ice is not liquid"));
    }
    #[test]
    fn search() {
        let r = anneal(10i32, 100, 42, |v| v.abs() as f64, |s, _| s - 1).unwrap();
        assert_eq!(r.1, 0.);
        assert!(anneal(1, 10, 0, |_| 1., |_, _| 1).is_err());
    }
}
