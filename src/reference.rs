//! The slow reference: plain breadth-first search over terms.
//!
//! Starting from the input tree, apply every rule at every position and
//! keep every new term up to `max_size` nodes. When the search runs out of
//! new terms before hitting `max_states`, the cheapest term seen is the
//! true optimum among all terms reachable without ever exceeding
//! `max_size`. That is the definition of "optimum" used by the small suite
//! (docs/SPEC.md §6.1).
//!
//! It is deliberately simple and makes no use of the e-graph code, so a
//! bug in the engine cannot hide behind the same bug here.

use crate::rules::Rule;
use crate::tree::Tree;
use crate::workload::Workload;
use std::collections::{HashSet, VecDeque};

#[derive(Clone, Copy, Debug)]
pub struct RefConfig {
    pub max_size: usize,
    pub max_states: usize,
}

#[derive(Clone, Debug)]
pub struct RefResult {
    pub best: Tree,
    pub cost: u64,
    pub states: usize,
    /// True when the search space was exhausted, so `cost` is exact.
    pub complete: bool,
}

/// Every tree one rewrite away from `t`.
pub fn neighbours(t: &Tree, rules: &[Rule]) -> Vec<Tree> {
    let mut out = Vec::new();
    for r in rules {
        if let Some(n) = r.apply_at_root(t) {
            out.push(n);
        }
    }
    for (i, k) in t.kids.iter().enumerate() {
        for nk in neighbours(k, rules) {
            let mut copy = t.clone();
            copy.kids[i] = nk;
            out.push(copy);
        }
    }
    out
}

pub fn optimum(start: &Tree, rules: &[Rule], w: Workload, cfg: RefConfig) -> Result<RefResult, String> {
    let start_cost = start.dag_cost(w)?;
    let mut best = (start_cost, start.clone());
    let mut seen: HashSet<Tree> = HashSet::new();
    let mut queue = VecDeque::new();
    seen.insert(start.clone());
    queue.push_back(start.clone());
    while let Some(t) = queue.pop_front() {
        for n in neighbours(&t, rules) {
            if n.size() > cfg.max_size || seen.contains(&n) {
                continue;
            }
            // Ill-shaped terms (tensor) are not valid states.
            let Ok(c) = n.dag_cost(w) else { continue };
            if c < best.0 || (c == best.0 && n < best.1) {
                best = (c, n.clone());
            }
            if seen.len() >= cfg.max_states {
                return Ok(RefResult { best: best.1, cost: best.0, states: seen.len(), complete: false });
            }
            seen.insert(n.clone());
            queue.push_back(n);
        }
    }
    Ok(RefResult { best: best.1, cost: best.0, states: seen.len(), complete: true })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RuleSet;

    #[test]
    fn finds_factored_form() {
        let set = RuleSet::parse(
            Workload::Arith,
            "distribute: (* ?a (+ ?b ?c)) <=> (+ (* ?a ?b) (* ?a ?c))",
        )
        .unwrap();
        let t = Tree::parse("(+ (* x y) (* x z))").unwrap();
        let r = optimum(&t, &set.rules, Workload::Arith, RefConfig { max_size: 9, max_states: 1000 }).unwrap();
        assert!(r.complete);
        assert_eq!(r.best.to_string(), "(* x (+ y z))");
        assert_eq!(r.cost, 5);
    }

    #[test]
    fn reports_incomplete_search() {
        let set = RuleSet::parse(Workload::Arith, "c: (+ ?a ?b) => (+ ?b ?a)\na: (+ ?a (+ ?b ?c)) <=> (+ (+ ?a ?b) ?c)").unwrap();
        let t = Tree::parse("(+ a (+ b (+ c (+ d e))))").unwrap();
        let r = optimum(&t, &set.rules, Workload::Arith, RefConfig { max_size: 9, max_states: 10 }).unwrap();
        assert!(!r.complete);
    }
}
