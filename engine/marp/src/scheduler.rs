use super::*;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Wrapper,
    Native,
    Hybrid,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shard {
    pub name: String,
    pub domains: Vec<String>,
    pub mode: Mode,
    pub enabled: bool,
    pub cost_mib: Option<u64>,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub capabilities: BTreeSet<String>,
}
#[derive(Default, Debug, Serialize)]
pub struct Stats {
    pub admitted: u64,
    pub rejected: u64,
    pub evicted: u64,
}
#[derive(Debug)]
pub struct Scheduler {
    budget: u64,
    shards: BTreeMap<String, Shard>,
    active: Vec<String>,
    stats: Stats,
    last: Option<String>,
    pairs: BTreeMap<(String, String), u64>,
}
impl Scheduler {
    pub fn new(budget: u64) -> Self {
        Self {
            budget,
            shards: BTreeMap::new(),
            active: vec![],
            last: None,
            pairs: BTreeMap::new(),
            stats: Stats::default(),
        }
    }
    pub fn register(&mut self, s: Shard) -> Result<()> {
        ensure!(
            !s.name.trim().is_empty()
                && !self.shards.contains_key(&s.name)
                && !s.domains.is_empty(),
            "invalid_shard"
        );
        self.shards.insert(s.name.clone(), s);
        Ok(())
    }
    pub fn active(&self) -> &[String] {
        &self.active
    }
    pub fn stats(&self) -> &Stats {
        &self.stats
    }
    pub fn activate(&mut self, names: &[String]) -> Result<u64> {
        let mut next = Vec::new();
        let mut used = 0u64;
        for name in names {
            if next.contains(name) {
                continue;
            }
            let Some(shard) = self.shards.get(name).filter(|s| s.enabled) else {
                self.stats.rejected += 1;
                anyhow::bail!("unavailable_shard")
            };
            let Some(total) = shard
                .cost_mib
                .filter(|&c| c > 0)
                .and_then(|c| used.checked_add(c))
                .filter(|&c| c <= self.budget)
            else {
                self.stats.rejected += 1;
                anyhow::bail!("budget_or_cost")
            };
            used = total;
            next.push(name.clone());
        }
        self.stats.evicted += self.active.iter().filter(|n| !next.contains(n)).count() as u64;
        self.active = next;
        self.stats.admitted += 1;
        Ok(used)
    }
    pub fn assign(
        &mut self,
        t: &mut Ticket,
        required: &BTreeSet<String>,
        adaptive: bool,
    ) -> Result<()> {
        let domain = t.domain.as_ref().ok_or_else(|| anyhow::anyhow!("review"))?;
        let select = |domain: &str| {
            self.shards
                .values()
                .filter(|s| {
                    s.enabled
                        && s.domains.iter().any(|d| d == domain || d == "*")
                        && s.cost_mib.is_some_and(|v| v > 0 && v <= self.budget)
                        && s.capabilities.is_superset(required)
                })
                .max_by_key(|s| (s.priority, std::cmp::Reverse(s.cost_mib)))
                .map(|s| s.name.clone())
        };
        let Some(first) = select(domain) else {
            self.stats.rejected += 1;
            anyhow::bail!("no_feasible_shard")
        };
        let mut names = vec![first];
        if adaptive
            && let Some(((_, next), _)) = self
                .pairs
                .iter()
                .filter(|((from, _), _)| from == domain)
                .max_by_key(|(_, n)| *n)
            && let Some(other) = select(next)
            && other != names[0]
            && self.shards[&other].cost_mib.unwrap()
                <= self.budget - self.shards[&names[0]].cost_mib.unwrap()
        {
            names.push(other);
        }
        t.estimated_mib = self.activate(&names)?;
        t.active_shards = names;
        if let Some(last) = self.last.replace(domain.clone()) {
            *self.pairs.entry((last, domain.clone())).or_default() += 1;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn setup() -> Scheduler {
        let mut s = Scheduler::new(100);
        for (name, cost) in [
            ("ok", Some(100)),
            ("over", Some(101)),
            ("missing", None),
            ("off", Some(1)),
            ("zero", Some(0)),
        ] {
            s.register(Shard {
                name: name.into(),
                cost_mib: cost,
                enabled: name != "off",
                domains: vec!["math".into()],
                mode: Mode::Wrapper,
                priority: 0,
                capabilities: BTreeSet::new(),
            })
            .unwrap();
        }
        s
    }
    #[test]
    fn atomic() {
        let mut s = setup();
        assert_eq!(s.activate(&["ok".into(), "ok".into()]).unwrap(), 100);
        for n in ["over", "missing", "off", "zero", "unknown"] {
            assert!(s.activate(&["ok".into(), n.into()]).is_err());
            assert_eq!(s.active(), ["ok"]);
        }
        assert_eq!(s.stats().rejected, 5);
    }
    #[test]
    fn allocation() {
        let mut t = route("integral", None, &BTreeMap::new()).unwrap();
        let mut s = setup();
        s.assign(&mut t, &BTreeSet::new(), true).unwrap();
        assert_eq!(t.estimated_mib, 100);
        assert_eq!(t.active_shards, ["ok"]);
    }
}
