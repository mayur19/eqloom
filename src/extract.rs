//! Picking the cheapest term out of a saturated e-graph.
//!
//! Costs count shared nodes once (docs/SPEC.md §5), so a bottom-up pass
//! that picks the cheapest node per class is only a heuristic: it can pay
//! twice for a subterm that a better choice elsewhere would have shared.
//! Exact extraction under shared costs is NP-hard; the plan is a fast
//! heuristic for an upper bound, a lower bound from a relaxation, and an
//! own branch-and-bound solver that closes the gap when it can.

use crate::dag::Dag;
use crate::egraph::{ClassId, EGraph};
use crate::notimpl::NotImplemented;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strategy {
    /// Cheapest node per class, bottom-up. Fast, not optimal.
    Greedy,
    /// Branch and bound to proven optimum, within a time budget.
    Exact,
    /// Greedy start, local improvement, exact solve on small regions.
    Mixed,
}

impl Strategy {
    pub fn parse(s: &str) -> Option<Strategy> {
        match s {
            "greedy" => Some(Strategy::Greedy),
            "exact" => Some(Strategy::Exact),
            "mixed" => Some(Strategy::Mixed),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Extraction {
    pub dag: Dag,
    pub cost: u64,
    /// Proven lower bound on the optimum, when the strategy has one.
    pub lower_bound: Option<u64>,
}

pub fn extract(
    _g: &EGraph,
    _root: ClassId,
    strategy: Strategy,
    _budget_ms: u64,
) -> Result<Extraction, NotImplemented> {
    match strategy {
        Strategy::Greedy => Err(NotImplemented::new("EQ-401", "greedy bottom-up extraction")),
        Strategy::Exact => Err(NotImplemented::new("EQ-501", "exact branch-and-bound extraction")),
        Strategy::Mixed => Err(NotImplemented::new("EQ-601", "mixed heuristic and exact extraction")),
    }
}
