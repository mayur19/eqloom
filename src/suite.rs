//! Test suites.
//!
//! - small: a few thousand tiny terms with exact optima from the reference
//!   search, stored in `tests/suites/small/cases.tsv`.
//! - large: generated on the fly from (workload, size, seed), judged
//!   against the planted bound. Only the `full` profile counts toward the
//!   bars; anything smaller is printed as NOT ELIGIBLE.

use crate::gen::{generate, GenParams};
use crate::reference::{optimum, RefConfig};
use crate::rules::RuleSet;
use crate::tree::Tree;
use crate::workload::Workload;
use std::fmt::Write as _;

pub const SMALL_SUITE_PATH: &str = "tests/suites/small/cases.tsv";

#[derive(Clone, Debug)]
pub struct SmallCase {
    pub id: String,
    pub workload: Workload,
    pub max_size: usize,
    pub ref_cost: u64,
    pub ref_states: usize,
    pub planted_cost: u64,
    pub input: Tree,
}

/// Generate the small suite: `per_workload` cases each, keeping only
/// cases whose reference search completed.
pub fn build_small(per_workload: usize, seed: u64, max_states: usize, log: &mut dyn FnMut(&str)) -> Result<Vec<SmallCase>, String> {
    let mut out = Vec::new();
    for w in Workload::ALL {
        let rules = RuleSet::load(w, w.rules_file())?;
        let mut s = seed;
        let mut kept = 0;
        let mut dropped = 0;
        let mut seen = std::collections::HashSet::new();
        while kept < per_workload {
            s += 1;
            let nodes = 4 + (s % 4) as usize;
            let case = generate(w, &GenParams::small(nodes, s));
            let Ok(input) = case.input.to_tree(24) else {
                dropped += 1;
                continue;
            };
            if !seen.insert(input.to_string()) {
                continue; // same term from a different seed
            }
            let max_size = input.size() + 2;
            let r = optimum(&input, &rules.rules, w, RefConfig { max_size, max_states })?;
            if !r.complete {
                dropped += 1;
                continue;
            }
            out.push(SmallCase {
                id: format!("{}-{:06}", w.name(), s),
                workload: w,
                max_size,
                ref_cost: r.cost,
                ref_states: r.states,
                planted_cost: case.planted_cost,
                input,
            });
            kept += 1;
        }
        log(&format!("{}: kept {}, dropped {} (search did not finish)", w.name(), kept, dropped));
    }
    Ok(out)
}

pub fn write_small(cases: &[SmallCase]) -> String {
    let mut s = String::new();
    s.push_str("# eqloom small suite v1\n");
    s.push_str("# id\tworkload\tmax_size\tref_cost\tref_states\tplanted_cost\tinput\n");
    for c in cases {
        let _ = writeln!(
            s,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            c.id,
            c.workload.name(),
            c.max_size,
            c.ref_cost,
            c.ref_states,
            c.planted_cost,
            c.input
        );
    }
    s
}

pub fn parse_small(src: &str) -> Result<Vec<SmallCase>, String> {
    let mut out = Vec::new();
    for (i, line) in src.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 7 {
            return Err(format!("line {}: expected 7 fields, got {}", i + 1, f.len()));
        }
        let num = |s: &str| s.parse::<u64>().map_err(|_| format!("line {}: bad number `{}`", i + 1, s));
        let workload = Workload::parse(f[1]).ok_or(format!("line {}: bad workload", i + 1))?;
        let input = Tree::parse(f[6]).map_err(|e| format!("line {}: {}", i + 1, e))?;
        input.validate(workload).map_err(|e| format!("line {}: {}", i + 1, e))?;
        out.push(SmallCase {
            id: f[0].to_string(),
            workload,
            max_size: num(f[2])? as usize,
            ref_cost: num(f[3])?,
            ref_states: num(f[4])? as usize,
            planted_cost: num(f[5])?,
            input,
        });
    }
    Ok(out)
}

pub fn load_small(path: &str) -> Result<Vec<SmallCase>, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
    parse_small(&src)
}

#[derive(Clone, Debug)]
pub struct LargeSpec {
    pub workload: Workload,
    pub nodes: usize,
    pub seed: u64,
    /// Allowed excess over the planted bound, in percent.
    pub tolerance_pct: f64,
}

impl LargeSpec {
    pub fn id(&self) -> String {
        format!("{}-{}-s{}", self.workload.name(), self.nodes, self.seed)
    }

    pub fn params(&self) -> GenParams {
        GenParams::new(self.nodes, self.seed)
    }
}

#[derive(Clone, Debug)]
pub struct Profile {
    pub name: &'static str,
    pub eligible: bool,
    pub cases: Vec<LargeSpec>,
}

pub const FULL_NODES: [(Workload, usize, f64); 3] = [
    (Workload::Arith, 5_000_000, 2.0),
    (Workload::Circuit, 2_000_000, 3.0),
    (Workload::Tensor, 1_000_000, 5.0),
];

pub fn profile(name: &str) -> Option<Profile> {
    let (div, seeds, eligible): (usize, u64, bool) = match name {
        "full" => (1, 4, true),
        "mid" => (25, 2, false),
        "smoke" => (500, 1, false),
        _ => return None,
    };
    let mut cases = Vec::new();
    for (w, nodes, tol) in FULL_NODES {
        for seed in 1..=seeds {
            cases.push(LargeSpec { workload: w, nodes: nodes / div, seed, tolerance_pct: tol });
        }
    }
    let name = match name {
        "full" => "full",
        "mid" => "mid",
        _ => "smoke",
    };
    Some(Profile { name, eligible, cases })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_suite_text_round_trip() {
        let src = "# header\nx-1\tarith\t9\t5\t12\t5\t(+ (* x y) (* x z))\n";
        let cases = parse_small(src).unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(write_small(&cases).lines().nth(2).unwrap(), src.lines().nth(1).unwrap());
    }

    #[test]
    fn profiles() {
        let full = profile("full").unwrap();
        assert!(full.eligible);
        assert_eq!(full.cases.len(), 12);
        assert!(!profile("smoke").unwrap().eligible);
        assert!(profile("nope").is_none());
    }
}
