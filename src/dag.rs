//! Hash-consed term DAGs and the `.eqd` text format.
//!
//! ```text
//! eqloom-dag 1 arith
//! 0 x
//! 1 #2
//! 2 * 0 1
//! root 2
//! ```
//!
//! Node IDs are dense and every child ID is smaller than its parent's, so
//! the file is in topological order and can be streamed.
//!
//! The in-memory layout (one `Vec` per node) is simple, not compact; the
//! packed layout is EQ-012.

use crate::tree::Tree;
use crate::workload::{Shape, Workload};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DagNode {
    pub op: u32,
    pub kids: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Dag {
    pub workload: Workload,
    pub symbols: Vec<String>,
    pub nodes: Vec<DagNode>,
    pub root: u32,
}

impl Dag {
    pub fn op(&self, id: u32) -> &str {
        &self.symbols[self.nodes[id as usize].op as usize]
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Nodes reachable from the root, as a bitmap.
    pub fn reachable(&self) -> Vec<bool> {
        let mut live = vec![false; self.nodes.len()];
        if self.nodes.is_empty() {
            return live;
        }
        live[self.root as usize] = true;
        for id in (0..self.nodes.len()).rev() {
            if live[id] {
                for &k in &self.nodes[id].kids {
                    live[k as usize] = true;
                }
            }
        }
        live
    }

    /// Cost with sharing, over nodes reachable from the root.
    pub fn cost(&self) -> Result<u64, String> {
        let live = self.reachable();
        let mut shapes: Vec<Shape> = vec![(0, 0); self.nodes.len()];
        let mut total = 0u64;
        let mut kid_shapes = Vec::new();
        for (id, n) in self.nodes.iter().enumerate() {
            if !live[id] {
                continue;
            }
            kid_shapes.clear();
            kid_shapes.extend(n.kids.iter().map(|&k| shapes[k as usize]));
            let (c, s) = self
                .workload
                .node_cost(&self.symbols[n.op as usize], &kid_shapes)
                .map_err(|e| format!("node {}: {}", id, e))?;
            shapes[id] = s;
            total = total.saturating_add(c);
        }
        Ok(total)
    }

    /// Expand to a tree. Refuses when the tree would exceed `limit` nodes,
    /// since sharing can make the tree exponentially larger.
    pub fn to_tree(&self, limit: usize) -> Result<Tree, String> {
        let mut sizes = vec![0usize; self.nodes.len()];
        for (id, n) in self.nodes.iter().enumerate() {
            let s = 1 + n.kids.iter().map(|&k| sizes[k as usize]).sum::<usize>();
            sizes[id] = s.min(limit + 1);
        }
        if sizes[self.root as usize] > limit {
            return Err(format!("tree form exceeds {} nodes", limit));
        }
        fn build(d: &Dag, id: u32) -> Tree {
            let n = &d.nodes[id as usize];
            Tree {
                op: d.symbols[n.op as usize].clone(),
                kids: n.kids.iter().map(|&k| build(d, k)).collect(),
            }
        }
        Ok(build(self, self.root))
    }

    pub fn from_tree(w: Workload, t: &Tree) -> Dag {
        let mut b = DagBuilder::new(w);
        fn go(b: &mut DagBuilder, t: &Tree) -> u32 {
            let kids: Vec<u32> = t.kids.iter().map(|k| go(b, k)).collect();
            b.add(&t.op, &kids)
        }
        let root = go(&mut b, t);
        b.finish(root)
    }

    pub fn write_to<W: Write>(&self, out: &mut W) -> io::Result<()> {
        writeln!(out, "eqloom-dag 1 {}", self.workload.name())?;
        for (id, n) in self.nodes.iter().enumerate() {
            write!(out, "{} {}", id, self.symbols[n.op as usize])?;
            for k in &n.kids {
                write!(out, " {}", k)?;
            }
            writeln!(out)?;
        }
        writeln!(out, "root {}", self.root)
    }

    pub fn read_from<R: BufRead>(input: R) -> Result<Dag, String> {
        let mut lines = input.lines();
        let header = lines
            .next()
            .ok_or("empty input")?
            .map_err(|e| e.to_string())?;
        let mut parts = header.split_whitespace();
        if parts.next() != Some("eqloom-dag") || parts.next() != Some("1") {
            return Err("missing `eqloom-dag 1` header".into());
        }
        let w = parts
            .next()
            .and_then(Workload::parse)
            .ok_or("header names no known workload")?;
        let mut b = DagBuilder::new(w);
        b.dedup = false; // keep IDs exactly as written
        let mut root = None;
        for (lineno, line) in lines.enumerate() {
            let line = line.map_err(|e| e.to_string())?;
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let at = lineno + 2;
            let mut f = line.split_whitespace();
            let first = f.next().unwrap();
            if first == "root" {
                let r: u32 = f
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or(format!("line {}: bad root", at))?;
                root = Some(r);
                continue;
            }
            let id: usize = first.parse().map_err(|_| format!("line {}: bad node id", at))?;
            if id != b.nodes.len() {
                return Err(format!("line {}: expected node id {}, got {}", at, b.nodes.len(), id));
            }
            let op = f.next().ok_or(format!("line {}: missing operator", at))?;
            let mut kids = Vec::new();
            for k in f {
                let k: u32 = k.parse().map_err(|_| format!("line {}: bad child id", at))?;
                if k as usize >= id {
                    return Err(format!("line {}: child {} is not before node {}", at, k, id));
                }
                kids.push(k);
            }
            w.check(op, kids.len()).map_err(|e| format!("line {}: {}", at, e))?;
            b.add(op, &kids);
        }
        let root = root.ok_or("missing root line")?;
        if root as usize >= b.nodes.len() {
            return Err("root out of range".into());
        }
        Ok(b.finish(root))
    }
}

/// Builds a DAG, sharing structurally equal nodes.
pub struct DagBuilder {
    workload: Workload,
    symbols: Vec<String>,
    sym_ids: HashMap<String, u32>,
    nodes: Vec<DagNode>,
    memo: HashMap<DagNode, u32>,
    dedup: bool,
}

impl DagBuilder {
    pub fn new(workload: Workload) -> Self {
        DagBuilder {
            workload,
            symbols: Vec::new(),
            sym_ids: HashMap::new(),
            nodes: Vec::new(),
            memo: HashMap::new(),
            dedup: true,
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn symbol(&mut self, op: &str) -> u32 {
        if let Some(&s) = self.sym_ids.get(op) {
            return s;
        }
        let s = self.symbols.len() as u32;
        self.symbols.push(op.to_string());
        self.sym_ids.insert(op.to_string(), s);
        s
    }

    pub fn add(&mut self, op: &str, kids: &[u32]) -> u32 {
        let node = DagNode { op: self.symbol(op), kids: kids.to_vec() };
        if self.dedup {
            if let Some(&id) = self.memo.get(&node) {
                return id;
            }
        }
        let id = self.nodes.len() as u32;
        if self.dedup {
            self.memo.insert(node.clone(), id);
        }
        self.nodes.push(node);
        id
    }

    pub fn finish(self, root: u32) -> Dag {
        Dag { workload: self.workload, symbols: self.symbols, nodes: self.nodes, root }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trip() {
        let t = Tree::parse("(+ (* a b) (* a b))").unwrap();
        let d = Dag::from_tree(Workload::Arith, &t);
        assert_eq!(d.len(), 4);
        let mut buf = Vec::new();
        d.write_to(&mut buf).unwrap();
        let d2 = Dag::read_from(&buf[..]).unwrap();
        assert_eq!(d2.to_tree(100).unwrap(), t);
        assert_eq!(d2.cost().unwrap(), 5);
    }

    #[test]
    fn rejects_forward_references() {
        let src = "eqloom-dag 1 arith\n0 + 1 1\n1 x\nroot 0\n";
        assert!(Dag::read_from(src.as_bytes()).is_err());
    }
}
