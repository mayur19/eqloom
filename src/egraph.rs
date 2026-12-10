//! The e-graph: equivalence classes of expression nodes.
//!
//! Each e-node is an operator applied to e-classes (not to other nodes),
//! so one e-graph of size N can stand for exponentially many terms.
//!
//! Done: symbol interning, union-find, hash-consed `add`, `union` that
//! merges node lists, loading from a DAG, and a JSON dump for the viewer.
//!
//! Pending: restoring congruence after unions (`rebuild`, EQ-104), class
//! analyses such as shapes and constants (EQ-110), parent indexes for
//! matching (EQ-105), and the compact node arena (EQ-111).

use crate::dag::Dag;
use crate::notimpl::NotImplemented;
use crate::workload::Workload;
use std::collections::HashMap;
use std::fmt::Write as _;

pub type ClassId = u32;
pub type Sym = u32;

#[derive(Clone, Debug, Default)]
pub struct UnionFind {
    parent: Vec<u32>,
}

impl UnionFind {
    pub fn make(&mut self) -> u32 {
        let id = self.parent.len() as u32;
        self.parent.push(id);
        id
    }

    pub fn len(&self) -> usize {
        self.parent.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parent.is_empty()
    }

    /// Find with path halving.
    pub fn find(&mut self, mut x: u32) -> u32 {
        while self.parent[x as usize] != x {
            let gp = self.parent[self.parent[x as usize] as usize];
            self.parent[x as usize] = gp;
            x = gp;
        }
        x
    }

    /// Find without mutation, for read-only callers.
    pub fn find_const(&self, mut x: u32) -> u32 {
        while self.parent[x as usize] != x {
            x = self.parent[x as usize];
        }
        x
    }

    /// Make `root` the representative of `other`'s set. Both must be roots.
    pub fn link(&mut self, root: u32, other: u32) {
        self.parent[other as usize] = root;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ENode {
    pub op: Sym,
    pub children: Vec<ClassId>,
}

#[derive(Clone, Debug, Default)]
pub struct EClass {
    pub nodes: Vec<ENode>,
}

pub struct EGraph {
    pub workload: Workload,
    symbols: Vec<String>,
    sym_ids: HashMap<String, Sym>,
    uf: UnionFind,
    memo: HashMap<ENode, ClassId>,
    classes: Vec<Option<EClass>>,
    pending: Vec<ClassId>,
    node_count: usize,
}

impl EGraph {
    pub fn new(workload: Workload) -> Self {
        EGraph {
            workload,
            symbols: Vec::new(),
            sym_ids: HashMap::new(),
            uf: UnionFind::default(),
            memo: HashMap::new(),
            classes: Vec::new(),
            pending: Vec::new(),
            node_count: 0,
        }
    }

    pub fn intern(&mut self, op: &str) -> Sym {
        if let Some(&s) = self.sym_ids.get(op) {
            return s;
        }
        let s = self.symbols.len() as Sym;
        self.symbols.push(op.to_string());
        self.sym_ids.insert(op.to_string(), s);
        s
    }

    pub fn symbol(&self, s: Sym) -> &str {
        &self.symbols[s as usize]
    }

    pub fn find(&mut self, id: ClassId) -> ClassId {
        self.uf.find(id)
    }

    fn canonical(&mut self, mut n: ENode) -> ENode {
        for c in n.children.iter_mut() {
            *c = self.uf.find(*c);
        }
        n
    }

    pub fn lookup(&mut self, op: &str, children: &[ClassId]) -> Option<ClassId> {
        let s = *self.sym_ids.get(op)?;
        let n = self.canonical(ENode { op: s, children: children.to_vec() });
        let id = *self.memo.get(&n)?;
        Some(self.uf.find(id))
    }

    /// Add a node, returning the class that holds it.
    pub fn add(&mut self, op: &str, children: &[ClassId]) -> ClassId {
        let s = self.intern(op);
        let n = self.canonical(ENode { op: s, children: children.to_vec() });
        if let Some(&id) = self.memo.get(&n) {
            return self.uf.find(id);
        }
        let id = self.uf.make();
        self.classes.push(Some(EClass { nodes: vec![n.clone()] }));
        self.memo.insert(n, id);
        self.node_count += 1;
        id
    }

    /// Record that two classes are equal. Returns false if they already
    /// were. Congruence is not restored until [`EGraph::rebuild`].
    pub fn union(&mut self, a: ClassId, b: ClassId) -> bool {
        let (a, b) = (self.uf.find(a), self.uf.find(b));
        if a == b {
            return false;
        }
        let size = |g: &Self, c: ClassId| g.classes[c as usize].as_ref().map_or(0, |k| k.nodes.len());
        let (root, other) = if size(self, a) >= size(self, b) { (a, b) } else { (b, a) };
        self.uf.link(root, other);
        let moved = self.classes[other as usize].take().unwrap_or_default();
        self.classes[root as usize]
            .as_mut()
            .expect("root class exists")
            .nodes
            .extend(moved.nodes);
        self.pending.push(root);
        true
    }

    pub fn is_clean(&self) -> bool {
        self.pending.is_empty()
    }

    /// Restore the invariant that congruent nodes share a class and the
    /// memo table holds only canonical nodes.
    pub fn rebuild(&mut self) -> Result<usize, NotImplemented> {
        if self.pending.is_empty() {
            return Ok(0);
        }
        Err(NotImplemented::new("EQ-104", "congruence closure in rebuild"))
    }

    pub fn class_count(&self) -> usize {
        self.classes.iter().filter(|c| c.is_some()).count()
    }

    pub fn node_count(&self) -> usize {
        self.node_count
    }

    pub fn classes(&self) -> impl Iterator<Item = (ClassId, &EClass)> {
        self.classes
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.as_ref().map(|c| (i as ClassId, c)))
    }

    /// Load a DAG. Returns the class of the DAG's root.
    pub fn from_dag(d: &Dag) -> (EGraph, ClassId) {
        let mut g = EGraph::new(d.workload);
        let mut map = Vec::with_capacity(d.len());
        for n in &d.nodes {
            let kids: Vec<ClassId> = n.kids.iter().map(|&k| map[k as usize]).collect();
            let id = g.add(&d.symbols[n.op as usize], &kids);
            map.push(id);
        }
        let root = map[d.root as usize];
        (g, root)
    }

    /// JSON for the web viewer (docs/SPEC.md §8). Capped at `limit`
    /// classes so the browser is not handed millions of boxes.
    pub fn to_json(&self, root: ClassId, limit: usize) -> String {
        let mut s = String::new();
        let _ = write!(
            s,
            "{{\"workload\":\"{}\",\"root\":{},\"classCount\":{},\"nodeCount\":{},\"classes\":[",
            self.workload.name(),
            self.uf.find_const(root),
            self.class_count(),
            self.node_count
        );
        for (i, (id, c)) in self.classes().take(limit).enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "{{\"id\":{},\"nodes\":[", id);
            for (j, n) in c.nodes.iter().enumerate() {
                if j > 0 {
                    s.push(',');
                }
                let _ = write!(s, "{{\"op\":\"{}\",\"children\":[", crate::json::escape(self.symbol(n.op)));
                for (k, ch) in n.children.iter().enumerate() {
                    if k > 0 {
                        s.push(',');
                    }
                    let _ = write!(s, "{}", self.uf.find_const(*ch));
                }
                s.push_str("]}");
            }
            s.push_str("]}");
        }
        s.push_str("]}");
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Tree;

    #[test]
    fn add_is_hash_consed() {
        let mut g = EGraph::new(Workload::Arith);
        let x = g.add("x", &[]);
        let y = g.add("y", &[]);
        let a = g.add("+", &[x, y]);
        let b = g.add("+", &[x, y]);
        assert_eq!(a, b);
        assert_eq!(g.class_count(), 3);
    }

    #[test]
    fn union_merges_and_marks_dirty() {
        let mut g = EGraph::new(Workload::Arith);
        let x = g.add("x", &[]);
        let y = g.add("y", &[]);
        assert!(g.union(x, y));
        assert!(!g.union(x, y));
        assert_eq!(g.find(x), g.find(y));
        assert_eq!(g.class_count(), 1);
        assert!(!g.is_clean());
        assert_eq!(g.rebuild().unwrap_err().task, "EQ-104");
    }

    #[test]
    fn loads_dag_with_sharing() {
        let t = Tree::parse("(+ (* a b) (* a b))").unwrap();
        let d = Dag::from_tree(Workload::Arith, &t);
        let (g, _) = EGraph::from_dag(&d);
        assert_eq!(g.class_count(), 4);
    }
}
