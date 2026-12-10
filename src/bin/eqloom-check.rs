//! eqloom-check: pass/total runners.
//!
//!   eqloom-check small [--path tests/suites/small/cases.tsv] [--limit N]
//!   eqloom-check large --profile full|mid|smoke
//!   eqloom-check determinism [--cases 50]
//!   eqloom-check reference [--sample 100]     re-derive stored optima
//!
//! Common: --strategy greedy|exact|mixed, --json results.json
//! Exit status is 0 only when every case passes.

use eqloom::cli::Args;
use eqloom::dag::Dag;
use eqloom::eval::agree;
use eqloom::extract::Strategy;
use eqloom::gen::generate;
use eqloom::json::escape;
use eqloom::pipeline::{run, RunConfig};
use eqloom::reference::{optimum, RefConfig};
use eqloom::rules::RuleSet;
use eqloom::suite::{load_small, profile, SMALL_SUITE_PATH};
use eqloom::Workload;
use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::Instant;

struct Tally {
    name: String,
    pass: usize,
    total: usize,
    reasons: BTreeMap<String, usize>,
    rows: Vec<String>,
}

impl Tally {
    fn new(name: &str) -> Self {
        Tally { name: name.into(), pass: 0, total: 0, reasons: BTreeMap::new(), rows: Vec::new() }
    }

    fn record(&mut self, id: &str, ok: bool, reason: &str) {
        self.total += 1;
        if ok {
            self.pass += 1;
        } else {
            *self.reasons.entry(reason.to_string()).or_default() += 1;
        }
        self.rows.push(format!(
            "{{\"id\":\"{}\",\"pass\":{},\"reason\":\"{}\"}}",
            escape(id),
            ok,
            escape(reason)
        ));
    }

    fn print(&self, eligible: bool) {
        let tag = if eligible { "" } else { "  [NOT ELIGIBLE: below full scale]" };
        println!("{}: {}/{} pass{}", self.name, self.pass, self.total, tag);
        for (r, n) in &self.reasons {
            println!("  {:>7}  {}", n, r);
        }
    }

    fn json(&self, eligible: bool) -> String {
        format!(
            "{{\"suite\":\"{}\",\"eligible\":{},\"pass\":{},\"total\":{},\"cases\":[{}]}}",
            escape(&self.name),
            eligible,
            self.pass,
            self.total,
            self.rows.join(",")
        )
    }
}

fn main() -> ExitCode {
    match real_main() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("eqloom-check: {}", e);
            ExitCode::from(2)
        }
    }
}

fn rules_for(cache: &mut BTreeMap<&'static str, RuleSet>, w: Workload) -> Result<RuleSet, String> {
    if let Some(r) = cache.get(w.name()) {
        return Ok(r.clone());
    }
    let r = RuleSet::load(w, w.rules_file())?;
    cache.insert(w.name(), r.clone());
    Ok(r)
}

fn serialize(d: &Dag) -> Vec<u8> {
    let mut v = Vec::new();
    d.write_to(&mut v).expect("write to Vec");
    v
}

fn real_main() -> Result<bool, String> {
    let args = Args::parse(std::env::args().skip(1), &[])?;
    let mode = args.positional.first().map(String::as_str).unwrap_or("small");
    let strategy = Strategy::parse(args.get_or("strategy", "mixed")).ok_or("unknown --strategy")?;
    let cfg = RunConfig { strategy, ..RunConfig::default() };
    let mut rules_cache = BTreeMap::new();
    let started = Instant::now();
    let (tally, eligible) = match mode {
        "small" => {
            let cases = load_small(args.get_or("path", SMALL_SUITE_PATH))?;
            let limit: usize = args.num("limit", cases.len())?;
            let mut t = Tally::new("small (exact optimum)");
            for c in cases.iter().take(limit) {
                let rules = rules_for(&mut rules_cache, c.workload)?;
                let input = Dag::from_tree(c.workload, &c.input);
                match run(&input, &rules, &cfg) {
                    Err(e) => t.record(&c.id, false, &e.to_string()),
                    Ok(out) => {
                        let got = out.extraction.cost;
                        if !agree(&input, &out.extraction.dag, 5)? {
                            t.record(&c.id, false, "extracted term is not equivalent to the input");
                        } else if got > c.ref_cost {
                            t.record(&c.id, false, "cost above the reference optimum");
                        } else {
                            t.record(&c.id, true, "");
                        }
                    }
                }
            }
            (t, true)
        }
        "large" => {
            let pname = args.get_or("profile", "full");
            let prof = profile(pname).ok_or("unknown --profile (full, mid, smoke)")?;
            let mut t = Tally::new(&format!("large/{} (within tolerance of planted bound)", prof.name));
            for spec in &prof.cases {
                let rules = rules_for(&mut rules_cache, spec.workload)?;
                let case = generate(spec.workload, &spec.params());
                let bound = case.planted_cost as f64 * (1.0 + spec.tolerance_pct / 100.0);
                match run(&case.input, &rules, &cfg) {
                    Err(e) => t.record(&spec.id(), false, &e.to_string()),
                    Ok(out) => {
                        if !agree(&case.input, &out.extraction.dag, 3)? {
                            t.record(&spec.id(), false, "extracted term is not equivalent to the input");
                        } else if out.extraction.cost as f64 > bound {
                            t.record(&spec.id(), false, "cost above planted bound plus tolerance");
                        } else {
                            t.record(&spec.id(), true, "");
                        }
                    }
                }
            }
            (t, prof.eligible)
        }
        "determinism" => {
            let cases = load_small(args.get_or("path", SMALL_SUITE_PATH))?;
            let n: usize = args.num("cases", 50)?;
            let mut t = Tally::new("determinism (byte-identical output across runs and thread counts)");
            let mut specs: Vec<(String, Dag)> = cases
                .iter()
                .take(n)
                .map(|c| (c.id.clone(), Dag::from_tree(c.workload, &c.input)))
                .collect();
            for spec in profile("smoke").unwrap().cases {
                specs.push((spec.id(), generate(spec.workload, &spec.params()).input));
            }
            for (id, input) in &specs {
                let rules = rules_for(&mut rules_cache, input.workload)?;
                let mut outs = Vec::new();
                let mut err = None;
                for threads in [4usize, 4, 1] {
                    let mut c = cfg.clone();
                    c.sat.threads = threads;
                    match run(input, &rules, &c) {
                        Ok(o) => outs.push(serialize(&o.extraction.dag)),
                        Err(e) => {
                            err = Some(e.to_string());
                            break;
                        }
                    }
                }
                match err {
                    Some(e) => t.record(id, false, &e),
                    None if outs.windows(2).all(|w| w[0] == w[1]) => t.record(id, true, ""),
                    None => t.record(id, false, "output differs between runs"),
                }
            }
            (t, true)
        }
        "reference" => {
            let cases = load_small(args.get_or("path", SMALL_SUITE_PATH))?;
            let sample: usize = args.num("sample", 100)?;
            let max_states: usize = args.num("max-states", 20_000)?;
            let step = (cases.len() / sample.max(1)).max(1);
            let mut t = Tally::new("reference (stored optimum re-derived)");
            for c in cases.iter().step_by(step).take(sample) {
                let rules = rules_for(&mut rules_cache, c.workload)?;
                let r = optimum(&c.input, &rules.rules, c.workload, RefConfig { max_size: c.max_size, max_states })?;
                let ok = r.complete && r.cost == c.ref_cost && r.states == c.ref_states;
                t.record(&c.id, ok, if ok { "" } else { "stored optimum does not reproduce" });
            }
            (t, true)
        }
        other => return Err(format!("unknown mode `{}`", other)),
    };
    tally.print(eligible);
    println!("elapsed: {:.1}s", started.elapsed().as_secs_f64());
    if let Some(path) = args.get("json") {
        std::fs::write(path, tally.json(eligible)).map_err(|e| format!("{}: {}", path, e))?;
    }
    Ok(tally.pass == tally.total && eligible)
}
