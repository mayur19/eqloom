//! Tensor workload: sums of matrix product chains.
//!
//! The planted term multiplies each chain in its cheapest order (found by
//! the standard interval dynamic program). The input uses a random order,
//! pushes products through sums, and wraps pieces in transposes. Leaf
//! matrices are sometimes reused across chains, so sharing matters.

use super::GenParams;
use crate::dag::{Dag, DagBuilder};
use crate::rng::Rng;
use crate::workload::Workload;

#[derive(Clone)]
enum Elem {
    Leaf(String),
    Sum(String, String),
}

struct Gen {
    rng: Rng,
    p: DagBuilder,
    o: DagBuilder,
    by_shape: std::collections::HashMap<(u64, u64), Vec<String>>,
    counter: usize,
    small: bool,
}

impl Gen {
    fn leaf_name(&mut self, m: u64, n: u64) -> String {
        let pool_len = self.by_shape.get(&(m, n)).map_or(0, Vec::len);
        if pool_len > 0 && self.rng.chance(1, 4) {
            let i = self.rng.index(pool_len);
            return self.by_shape[&(m, n)][i].clone();
        }
        let name = format!("M{}@{}x{}", self.counter, m, n);
        self.counter += 1;
        self.by_shape.entry((m, n)).or_default().push(name.clone());
        name
    }

    fn elem_node(b: &mut DagBuilder, e: &Elem) -> u32 {
        match e {
            Elem::Leaf(n) => b.add(n, &[]),
            Elem::Sum(x, y) => {
                let (x, y) = (b.add(x, &[]), b.add(y, &[]));
                b.add("add", &[x, y])
            }
        }
    }

    fn planted(&mut self, elems: &[Elem], split: &[Vec<usize>], i: usize, j: usize) -> u32 {
        if i == j {
            return Self::elem_node(&mut self.p, &elems[i]);
        }
        let s = split[i][j];
        let l = self.planted(elems, split, i, s);
        let r = self.planted(elems, split, s + 1, j);
        self.p.add("mm", &[l, r])
    }

    fn obfuscated(&mut self, elems: &[Elem], i: usize, j: usize) -> u32 {
        if i == j {
            let n = Self::elem_node(&mut self.o, &elems[i]);
            if self.rng.chance(1, 8) {
                let t = self.o.add("tr", &[n]);
                return self.o.add("tr", &[t]);
            }
            return n;
        }
        let s = i + self.rng.index(j - i);
        let l = self.obfuscated(elems, i, s);
        if j == s + 1 {
            if let Elem::Sum(x, y) = &elems[j] {
                if self.rng.chance(1, 2) {
                    let (x, y) = (self.o.add(x, &[]), self.o.add(y, &[]));
                    let lx = self.o.add("mm", &[l, x]);
                    let ly = self.o.add("mm", &[l, y]);
                    return self.o.add("add", &[lx, ly]);
                }
            }
        }
        let r = self.obfuscated(elems, s + 1, j);
        if self.rng.chance(1, 6) {
            let (tr_r, tr_l) = (self.o.add("tr", &[r]), self.o.add("tr", &[l]));
            let m = self.o.add("mm", &[tr_r, tr_l]);
            return self.o.add("tr", &[m]);
        }
        self.o.add("mm", &[l, r])
    }

    fn dims(&mut self) -> u64 {
        let choices: &[u64] = if self.small { &[2, 3, 4] } else { &[8, 16, 24, 32, 64, 96, 128, 256] };
        *self.rng.pick(choices)
    }
}

/// Cheapest multiplication order for a chain with dimensions `d`
/// (matrix i is d[i] x d[i+1]). Returns the split table.
pub fn chain_order(d: &[u64]) -> Vec<Vec<usize>> {
    let k = d.len() - 1;
    let mut cost = vec![vec![0u64; k]; k];
    let mut split = vec![vec![0usize; k]; k];
    for len in 1..k {
        for i in 0..k - len {
            let j = i + len;
            cost[i][j] = u64::MAX;
            for s in i..j {
                let c = cost[i][s] + cost[s + 1][j] + d[i] * d[s + 1] * d[j + 1];
                if c < cost[i][j] {
                    cost[i][j] = c;
                    split[i][j] = s;
                }
            }
        }
    }
    split
}

pub fn generate(p: &GenParams) -> (Dag, Dag) {
    let mut g = Gen {
        rng: Rng::new(p.seed),
        p: DagBuilder::new(Workload::Tensor),
        o: DagBuilder::new(Workload::Tensor),
        by_shape: Default::default(),
        counter: 0,
        small: p.small,
    };
    let rows = g.dims();
    let cols = g.dims();
    let mut roots: Vec<(u32, u32)> = Vec::new();
    while g.o.len() < p.nodes || roots.is_empty() {
        let k = if p.small { 2 + g.rng.index(2) } else { 3 + g.rng.index(8) };
        let mut d = vec![rows];
        for _ in 1..k {
            let x = g.dims();
            d.push(x);
        }
        d.push(cols);
        let mut elems = Vec::with_capacity(k);
        for i in 0..k {
            let (m, n) = (d[i], d[i + 1]);
            if g.rng.chance(1, 6) {
                let (a, b) = (g.leaf_name(m, n), g.leaf_name(m, n));
                elems.push(Elem::Sum(a, b));
            } else {
                let a = g.leaf_name(m, n);
                elems.push(Elem::Leaf(a));
            }
        }
        let split = chain_order(&d);
        let pr = g.planted(&elems, &split, 0, k - 1);
        let or = g.obfuscated(&elems, 0, k - 1);
        roots.push((pr, or));
    }
    let mut acc = roots[0];
    for &(pr, or) in &roots[1..] {
        acc = (g.p.add("add", &[acc.0, pr]), g.o.add("add", &[acc.1, or]));
    }
    (g.o.finish(acc.1), g.p.finish(acc.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_order_textbook_case() {
        // 10x30, 30x5, 5x60: (AB)C costs 4500, A(BC) costs 27000.
        let s = chain_order(&[10, 30, 5, 60]);
        assert_eq!(s[0][2], 1);
    }
}
