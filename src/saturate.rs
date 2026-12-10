//! Equality saturation: match every rule against the e-graph, add the
//! right-hand sides, union, rebuild, repeat.
//!
//! Everything here is pending. The intended order of work is in
//! docs/TASKS.md milestones M2 (matching) and M3 (the loop).

use crate::egraph::EGraph;
use crate::notimpl::NotImplemented;
use crate::rules::RuleSet;

#[derive(Clone, Debug)]
pub struct SatConfig {
    pub iter_limit: usize,
    pub node_limit: usize,
    pub time_limit_ms: u64,
    pub scheduler: Scheduler,
    pub threads: usize,
}

impl Default for SatConfig {
    fn default() -> Self {
        SatConfig {
            iter_limit: 30,
            node_limit: 20_000_000,
            time_limit_ms: 60_000,
            scheduler: Scheduler::Backoff,
            threads: 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheduler {
    /// Apply every rule every iteration.
    Simple,
    /// Temporarily ban rules that produce too many matches (EQ-305).
    Backoff,
}

#[derive(Clone, Debug, Default)]
pub struct SatReport {
    pub iterations: usize,
    pub matches: u64,
    pub unions: u64,
    pub stop: StopReason,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StopReason {
    #[default]
    Saturated,
    IterLimit,
    NodeLimit,
    TimeLimit,
}

/// Compiled form of a rule's left side for e-matching.
pub struct Program;

pub fn compile(_rules: &RuleSet) -> Result<Vec<Program>, NotImplemented> {
    Err(NotImplemented::new("EQ-201", "pattern compiler for e-matching"))
}

pub fn saturate(_g: &mut EGraph, rules: &RuleSet, _cfg: &SatConfig) -> Result<SatReport, NotImplemented> {
    let _programs = compile(rules)?;
    Err(NotImplemented::new("EQ-301", "saturation loop"))
}
