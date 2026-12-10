//! The end-to-end path every runner uses: DAG in, cheapest DAG out.

use crate::dag::Dag;
use crate::egraph::EGraph;
use crate::extract::{extract, Extraction, Strategy};
use crate::notimpl::NotImplemented;
use crate::rules::RuleSet;
use crate::saturate::{saturate, SatConfig, SatReport};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct RunConfig {
    pub sat: SatConfig,
    pub strategy: Strategy,
    pub extract_budget_ms: u64,
}

impl Default for RunConfig {
    fn default() -> Self {
        RunConfig { sat: SatConfig::default(), strategy: Strategy::Mixed, extract_budget_ms: 30_000 }
    }
}

#[derive(Clone, Debug)]
pub struct RunOutput {
    pub extraction: Extraction,
    pub report: SatReport,
    pub load_time: Duration,
    pub sat_time: Duration,
    pub extract_time: Duration,
    pub classes: usize,
    pub nodes: usize,
}

pub fn run(input: &Dag, rules: &RuleSet, cfg: &RunConfig) -> Result<RunOutput, NotImplemented> {
    let t0 = Instant::now();
    let (mut g, root) = EGraph::from_dag(input);
    let load_time = t0.elapsed();
    let t1 = Instant::now();
    let report = saturate(&mut g, rules, &cfg.sat)?;
    g.rebuild()?;
    let sat_time = t1.elapsed();
    let t2 = Instant::now();
    let extraction = extract(&g, root, cfg.strategy, cfg.extract_budget_ms)?;
    Ok(RunOutput {
        extraction,
        report,
        load_time,
        sat_time,
        extract_time: t2.elapsed(),
        classes: g.class_count(),
        nodes: g.node_count(),
    })
}
