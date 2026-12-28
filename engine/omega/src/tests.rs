use super::*;
fn lab() -> Graph {
    Graph::parse(include_bytes!("../../fixtures/lab.json")).unwrap()
}
#[test]
fn scope() {
    let g = lab();
    assert_eq!(
        g.context("energy", "PHYSICS", "LAB").unwrap().ids,
        ["energy"]
    );
    assert!(g.context("energy", "PHYSICS", "LA").unwrap().ids.is_empty());
    for s in [".", "..", "A..B", "/X", "X/", "X Y"] {
        assert!(path_key(s).is_err());
    }
}
#[test]
fn mixed() {
    let mut s = lab().snapshot().clone();
    s.nodes
        .get_mut("energy")
        .unwrap()
        .hierarchies
        .push("PHYSICS.LAB2".into());
    assert!(
        Graph::new(s)
            .unwrap()
            .context("energy", "PHYSICS", "LAB")
            .unwrap()
            .ids
            .is_empty()
    );
}
#[test]
fn duplicates() {
    for j in [
        r#"{"nodes":{},"nodes":{},"axiom_ids":[]}"#,
        r#"{"nodes":{},"axiom_ids":[],"extra":{"a":1,"a":2}}"#,
    ] {
        assert!(Graph::parse(j.as_bytes()).is_err());
    }
}
#[test]
fn aliases() {
    let s = "same ".repeat(40);
    assert_ne!(
        vector::encode(&(s.clone() + "one"), "A"),
        vector::encode(&(s + "two"), "A")
    );
}
#[test]
fn binding() {
    use vector::*;
    let v = encode("calibration reference marker", "LAB");
    let a = bind(&v, "slot", false).unwrap();
    let b = bind(&a, "slot", true).unwrap();
    assert_ne!(a, v);
    assert!((dot(&b, &v) - 1.).abs() < 1e-12);
    assert!(v.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12));
    assert!(bind(&v, "", true).is_err());
    assert_eq!(bind(&[0.; DIM], "x", false).unwrap(), [0.; DIM]);
    assert!(bind(&[f64::NAN; DIM], "x", false).is_err());
}
#[test]
fn colors() {
    assert!(vector::mix_hues(&[(0., 1.), (180., 1.)]).is_none());
    assert!((vector::mix_hues(&[(350., 1.), (30., 1.)]).unwrap() - 10.).abs() < 1e-9);
}
#[test]
fn validation() {
    let mut s = lab().snapshot().clone();
    s.nodes.get_mut("water").unwrap().confidence = 1.01;
    assert!(Graph::new(s).is_err());
    let mut s = lab().snapshot().clone();
    s.nodes
        .get_mut("water")
        .unwrap()
        .associations
        .push("bad".into());
    assert!(Graph::new(s).is_err());
}
fn chain() -> Snapshot {
    let mut s = Snapshot::default();
    let mut line = Vec::new();
    for i in 0..6 {
        let id = format!("n{i}");
        let mut n = Node::axiom(&id, "D.LAB", "shared");
        if i > 0 {
            n.node_type = "CONCEPT".into();
        }
        line.push(id);
        n.lineage = line.clone();
        s.insert(n).unwrap();
    }
    s
}
#[test]
fn depth() {
    let mut s = chain();
    s.nodes.get_mut("n4").unwrap().saturation = Some(0.24);
    let g = Graph::new(s.clone()).unwrap();
    assert_eq!(
        g.search("shared", "D.LAB", 6, Mode::Combined)
            .unwrap()
            .len(),
        5
    );
    s.nodes.get_mut("n1").unwrap().saturation = Some(0.2399);
    assert_eq!(
        Graph::new(s)
            .unwrap()
            .search("shared", "D.LAB", 6, Mode::Combined)
            .unwrap()
            .len(),
        1
    );
}
#[test]
fn origin() {
    let mut s = chain();
    s.nodes.get_mut("n0").unwrap().hierarchies = vec!["D.OTHER".into()];
    assert!(
        Graph::new(s.clone())
            .unwrap()
            .context("shared", "D", "LAB")
            .unwrap()
            .ids
            .is_empty()
    );
    s.nodes.get_mut("n2").unwrap().lineage.remove(1);
    assert!(Graph::new(s).is_err());
}
#[test]
fn cycles() {
    let mut s = chain();
    for (a, b) in [("n1", "n2"), ("n2", "n1")] {
        s.edges.push(Edge {
            source: a.into(),
            target: b.into(),
            edge_type: "ASSOCIATION".into(),
            extra: Default::default(),
        });
    }
    assert!(Graph::new(s.clone()).is_ok());
    for e in &mut s.edges {
        e.edge_type = "HIERARCHICAL".into();
    }
    assert!(Graph::new(s).is_err());
}
#[test]
fn reload() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("graph");
    let g = lab();
    g.save_new(&path).unwrap();
    let before = std::fs::read(&path).unwrap();
    assert!(g.save_new(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    for _ in 0..2 {
        assert_eq!(Graph::open(&path).unwrap().stats(), g.stats());
    }
}
#[test]
fn modes() {
    let g = lab();
    for mode in [
        Mode::Combined,
        Mode::Multisignal,
        Mode::Hierarchical,
        Mode::Diffusion,
        Mode::Holographic,
    ] {
        assert_eq!(
            g.search("energy", "PHYSICS.LAB", 3, mode).unwrap()[0].id,
            "energy"
        );
    }
    assert_eq!(g.suggest("ene", "PHYSICS.LAB", 2).unwrap().len(), 2);
}
#[test]
fn budget() {
    let mut s = chain();
    s.nodes.get_mut("n0").unwrap().content = "shared ".repeat(500);
    let g = Graph::new(s).unwrap();
    let c = g.context("shared", "D", "LAB").unwrap();
    assert!(!c.ids.contains(&"n0".into()));
    assert!(c.text.len() <= 4096 && c.ids.len() <= 3);
}

#[test]
fn legacy_gray() {
    let mut n = Node::axiom("a", "D.LAB", "hey");
    n.gray_scale = Some(BTreeMap::from([("factuality".into(), 100.)]));
    assert!((n.gray() - 0.675).abs() < 1e-12);
}
#[test]
fn quarantine() {
    let mut s = chain();
    s.nodes.get_mut("n0").unwrap().hierarchies = vec!["D..LAB".into()];
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("legacy");
    std::fs::write(&f, serde_json::to_vec(&s).unwrap()).unwrap();
    assert!(Graph::open(&f).is_err());
    let g = Graph::import(&f, true).unwrap();
    let out = dir.path().join("v4");
    g.save_new(&out).unwrap();
    let v = Graph::open(&out).unwrap();
    assert_eq!(v.stats()["quarantined"], 1);
    assert!(v.context("shared", "D", "LAB").unwrap().ids.is_empty());
}
