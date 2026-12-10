//! eqloom-bench: checks bench/budgets.json.
//!
//!   eqloom-bench [--budgets bench/budgets.json] [--scale full|mid|smoke] [--only B01,B04]
//!
//! Every budget is defined at full scale on the reference machine (4
//! cores, 16 GB). With --scale below full, node counts are divided and
//! every line is marked NOT ELIGIBLE: useful for smoke-testing the
//! harness, never for claiming a budget is met.

use eqloom::cli::{peak_rss_mib, Args};
use eqloom::dag::Dag;
use eqloom::egraph::EGraph;
use eqloom::extract::Strategy;
use eqloom::gen::{generate, GenParams};
use eqloom::json::Json;
use eqloom::pipeline::{run, RunConfig};
use eqloom::rng::Rng;
use eqloom::rules::RuleSet;
use eqloom::saturate::compile;
use eqloom::suite::{load_small, SMALL_SUITE_PATH};
use eqloom::Workload;
use std::process::ExitCode;
use std::time::Instant;

struct Budget {
    id: String,
    title: String,
    kind: String,
    workload: Workload,
    nodes: usize,
    seed: u64,
    metric: String,
    max: Option<f64>,
    min: Option<f64>,
    task: String,
}

enum Outcome {
    Measured(f64),
    Failed(String),
}

fn main() -> ExitCode {
    match real_main() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("eqloom-bench: {}", e);
            ExitCode::from(2)
        }
    }
}

fn parse_budgets(src: &str) -> Result<Vec<Budget>, String> {
    let j = Json::parse(src)?;
    let list = j.get("budgets").and_then(Json::as_array).ok_or("budgets.json: missing `budgets` array")?;
    let mut out = Vec::new();
    for b in list {
        let s = |k: &str| b.get(k).and_then(Json::as_str).map(str::to_string);
        let n = |k: &str| b.get(k).and_then(Json::as_f64);
        let id = s("id").ok_or("budget without id")?;
        out.push(Budget {
            title: s("title").unwrap_or_default(),
            kind: s("kind").ok_or(format!("{}: missing kind", id))?,
            workload: Workload::parse(&s("workload").unwrap_or_else(|| "arith".into()))
                .ok_or(format!("{}: bad workload", id))?,
            nodes: n("nodes").unwrap_or(0.0) as usize,
            seed: n("seed").unwrap_or(1.0) as u64,
            metric: s("metric").ok_or(format!("{}: missing metric", id))?,
            max: n("max"),
            min: n("min"),
            task: s("task").unwrap_or_default(),
            id,
        });
        let last = out.last().unwrap();
        if last.max.is_none() == last.min.is_none() {
            return Err(format!("{}: exactly one of max/min is required", last.id));
        }
    }
    Ok(out)
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn measure(b: &Budget, nodes: usize) -> Result<Outcome, String> {
    let rules = || RuleSet::load(b.workload, b.workload.rules_file());
    let input = || generate(b.workload, &GenParams::new(nodes, b.seed)).input;
    Ok(match b.kind.as_str() {
        "generate" => {
            let t = Instant::now();
            let c = generate(b.workload, &GenParams::new(nodes, b.seed));
            let v = ms(t);
            std::hint::black_box(c.input_cost);
            Outcome::Measured(v)
        }
        "io" => {
            let d = input();
            let t = Instant::now();
            let mut buf = Vec::new();
            d.write_to(&mut buf).map_err(|e| e.to_string())?;
            let back = Dag::read_from(&buf[..])?;
            let v = ms(t);
            if back.len() != d.len() {
                return Ok(Outcome::Failed("round trip changed the node count".into()));
            }
            Outcome::Measured(v)
        }
        "load" => {
            let d = input();
            let t = Instant::now();
            let (g, _) = EGraph::from_dag(&d);
            let v = ms(t);
            std::hint::black_box(g.class_count());
            Outcome::Measured(v)
        }
        "rebuild" => {
            let d = input();
            let (mut g, _) = EGraph::from_dag(&d);
            let mut rng = Rng::new(b.seed);
            let n = d.len() as u64;
            let t = Instant::now();
            for _ in 0..(nodes / 5) {
                let (x, y) = (rng.below(n) as u32, rng.below(n) as u32);
                g.union(x, y);
            }
            match g.rebuild() {
                Ok(_) => Outcome::Measured(ms(t)),
                Err(e) => Outcome::Failed(e.to_string()),
            }
        }
        "match_rate" => match compile(&rules()?) {
            Ok(_) => Outcome::Failed("match-rate probe not wired up (EQ-1106)".into()),
            Err(e) => Outcome::Failed(e.to_string()),
        },
        "pipeline" | "pipeline_rss" => {
            let d = input();
            let r = rules()?;
            let t = Instant::now();
            match run(&d, &r, &RunConfig::default()) {
                Ok(_) if b.kind == "pipeline" => Outcome::Measured(ms(t)),
                Ok(_) => match peak_rss_mib() {
                    Some(m) => Outcome::Measured(m),
                    None => Outcome::Failed("peak memory not available on this platform".into()),
                },
                Err(e) => Outcome::Failed(e.to_string()),
            }
        }
        "extract_small" => {
            let cases = load_small(SMALL_SUITE_PATH)?;
            let cfg = RunConfig { strategy: Strategy::Exact, ..RunConfig::default() };
            let t = Instant::now();
            for c in &cases {
                let r = RuleSet::load(c.workload, c.workload.rules_file())?;
                if let Err(e) = run(&Dag::from_tree(c.workload, &c.input), &r, &cfg) {
                    return Ok(Outcome::Failed(e.to_string()));
                }
            }
            Outcome::Measured(ms(t))
        }
        other => return Err(format!("{}: unknown kind `{}`", b.id, other)),
    })
}

fn real_main() -> Result<bool, String> {
    let args = Args::parse(std::env::args().skip(1), &[])?;
    let path = args.get_or("budgets", "bench/budgets.json");
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
    let budgets = parse_budgets(&src)?;
    let scale = args.get_or("scale", "full");
    let div: usize = match scale {
        "full" => 1,
        "mid" => 25,
        "smoke" => 500,
        _ => return Err("--scale must be full, mid or smoke".into()),
    };
    let eligible = div == 1;
    let only: Vec<&str> = args.get("only").map(|s| s.split(',').collect()).unwrap_or_default();
    let mut met = 0;
    let mut total = 0;
    for b in &budgets {
        if !only.is_empty() && !only.contains(&b.id.as_str()) {
            continue;
        }
        total += 1;
        let nodes = (b.nodes / div).max(1);
        let limit = match (b.max, b.min) {
            (Some(m), _) => format!("<= {}", m),
            (_, Some(m)) => format!(">= {}", m),
            _ => unreachable!(),
        };
        let outcome = measure(b, nodes)?;
        let (status, value) = match &outcome {
            Outcome::Measured(v) => {
                let ok = b.max.map_or(true, |m| *v <= m) && b.min.map_or(true, |m| *v >= m);
                if ok && eligible {
                    met += 1;
                }
                (if ok { "MET" } else { "MISSED" }.to_string(), format!("{:.1}", v))
            }
            Outcome::Failed(e) => (format!("FAIL ({})", e), "-".into()),
        };
        let tag = if eligible { "" } else { "  [NOT ELIGIBLE]" };
        println!(
            "{:<4} {:<52} {:<11} {:>12} measured {:>10}  {}  [{}]{}",
            b.id, b.title, b.metric, limit, value, status, b.task, tag
        );
    }
    if eligible {
        println!("budgets met: {}/{}", met, total);
    } else {
        println!("budgets met: NOT ELIGIBLE (scale={}, node counts divided by {})", scale, div);
    }
    Ok(eligible && met == total)
}
