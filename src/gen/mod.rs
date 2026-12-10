//! Seeded workload generators with a planted answer.
//!
//! Every generator builds two DAGs together: a compact "planted" term and
//! an obfuscated "input" term. The input is the planted term with some
//! rules run backwards (distributing, adding identities, expanding muxes,
//! bad product orders and so on). Every obfuscation step can be undone by
//! a rule in `rules/<workload>.rules`, so the planted cost is an upper
//! bound on the true optimum. The large suite checks the engine against
//! that bound (docs/SPEC.md §6.2).
//!
//! Same seed, same parameters: byte-identical output on every platform.

pub mod arith;
pub mod circuit;
pub mod tensor;

use crate::dag::{Dag, DagBuilder};
use crate::rng::Rng;
use crate::workload::Workload;

#[derive(Clone, Debug)]
pub struct GenParams {
    /// Target node count for the input DAG; the result may exceed it
    /// slightly.
    pub nodes: usize,
    pub seed: u64,
    /// Number of distinct input variables (or leaf matrices).
    pub vars: usize,
    /// Small cases use tiny dimensions and constants so the reference
    /// search can finish.
    pub small: bool,
}

impl GenParams {
    pub fn new(nodes: usize, seed: u64) -> Self {
        let vars = (nodes / 50).clamp(4, 100_000);
        GenParams { nodes, seed, vars, small: false }
    }

    pub fn small(nodes: usize, seed: u64) -> Self {
        GenParams { nodes, seed, vars: 3, small: true }
    }
}

pub struct GenCase {
    pub input: Dag,
    pub planted: Dag,
    pub input_cost: u64,
    pub planted_cost: u64,
}

pub fn generate(w: Workload, p: &GenParams) -> GenCase {
    let (input, planted) = match w {
        Workload::Arith => arith::generate(p),
        Workload::Circuit => circuit::generate(p),
        Workload::Tensor => tensor::generate(p),
    };
    let input_cost = input.cost().expect("generator produced an ill-formed input");
    let planted_cost = planted.cost().expect("generator produced an ill-formed planted term");
    GenCase { input, planted, input_cost, planted_cost }
}

/// A node in the planted DAG paired with its obfuscated counterpart.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pair {
    pub p: u32,
    pub o: u32,
}

/// Shared machinery for the scalar generators.
pub(crate) struct PairGen {
    pub rng: Rng,
    pub planted: DagBuilder,
    pub input: DagBuilder,
    pub pool: Vec<Pair>,
    used: Vec<bool>,
}

impl PairGen {
    pub fn new(w: Workload, seed: u64) -> Self {
        PairGen {
            rng: Rng::new(seed),
            planted: DagBuilder::new(w),
            input: DagBuilder::new(w),
            pool: Vec::new(),
            used: Vec::new(),
        }
    }

    /// Add a leaf to the pool. Leaves count as used from the start, so an
    /// untouched variable is simply absent rather than folded into the root.
    pub fn leaf(&mut self, op: &str) -> Pair {
        let pair = Pair { p: self.planted.add(op, &[]), o: self.input.add(op, &[]) };
        self.push(pair);
        *self.used.last_mut().unwrap() = true;
        pair
    }

    pub fn push(&mut self, pair: Pair) {
        self.pool.push(pair);
        self.used.push(false);
    }

    /// Pick an existing pair, favouring recent ones so terms grow deep.
    pub fn pick(&mut self) -> Pair {
        let n = self.pool.len();
        let i = if n > 64 && self.rng.chance(3, 4) { n - 1 - self.rng.index(64) } else { self.rng.index(n) };
        self.used[i] = true;
        self.pool[i]
    }

    pub fn p(&mut self, op: &str, kids: &[u32]) -> u32 {
        self.planted.add(op, kids)
    }

    pub fn o(&mut self, op: &str, kids: &[u32]) -> u32 {
        self.input.add(op, kids)
    }

    /// Fold every pair nobody used into one root with `op`, so the whole
    /// input is reachable.
    pub fn finish(mut self, op: &str) -> (Dag, Dag) {
        let unused: Vec<Pair> = self
            .pool
            .iter()
            .zip(&self.used)
            .filter(|(_, u)| !**u)
            .map(|(p, _)| *p)
            .collect();
        let mut acc = unused[0];
        for next in &unused[1..] {
            acc = Pair { p: self.p(op, &[acc.p, next.p]), o: self.o(op, &[acc.o, next.o]) };
        }
        (self.input.finish(acc.o), self.planted.finish(acc.p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::agree;

    #[test]
    fn planted_is_equivalent_and_not_worse() {
        for w in Workload::ALL {
            for seed in 0..5 {
                let c = generate(w, &GenParams::new(2_000, seed));
                assert!(c.input.len() >= 2_000, "{} too small", w.name());
                assert!(c.planted_cost <= c.input_cost, "{} seed {}", w.name(), seed);
                assert!(agree(&c.input, &c.planted, 3).unwrap(), "{} seed {}", w.name(), seed);
            }
        }
    }

    #[test]
    fn deterministic() {
        for w in Workload::ALL {
            let a = generate(w, &GenParams::new(1_000, 9));
            let b = generate(w, &GenParams::new(1_000, 9));
            let (mut x, mut y) = (Vec::new(), Vec::new());
            a.input.write_to(&mut x).unwrap();
            b.input.write_to(&mut y).unwrap();
            assert_eq!(x, y);
        }
    }

    #[test]
    fn small_cases_are_small() {
        for w in Workload::ALL {
            let c = generate(w, &GenParams::small(7, 3));
            assert!(c.input.to_tree(64).is_ok(), "{}", w.name());
        }
    }
}
