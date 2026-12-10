//! eqloom: the main command.
//!
//!   eqloom stats FILE.eqd
//!   eqloom run FILE.eqd [--rules PATH] [--strategy mixed] [--out OUT.eqd]
//!   eqloom dump FILE.eqd [--limit 2000]          e-graph JSON for the viewer
//!   eqloom cost --workload arith "(+ x x)"
//!   eqloom reference --workload arith "(+ (* x y) (* x z))" [--max-size N] [--max-states N]

use eqloom::cli::Args;
use eqloom::dag::Dag;
use eqloom::egraph::EGraph;
use eqloom::extract::Strategy;
use eqloom::pipeline::{run, RunConfig};
use eqloom::reference::{optimum, RefConfig};
use eqloom::rules::RuleSet;
use eqloom::tree::Tree;
use eqloom::Workload;
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    match real_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("eqloom: {}", e);
            ExitCode::from(2)
        }
    }
}

fn load(path: &str) -> Result<Dag, String> {
    let f = File::open(path).map_err(|e| format!("{}: {}", path, e))?;
    Dag::read_from(BufReader::with_capacity(1 << 20, f)).map_err(|e| format!("{}: {}", path, e))
}

fn workload(args: &Args) -> Result<Workload, String> {
    Workload::parse(args.get_or("workload", "arith")).ok_or_else(|| "unknown --workload".to_string())
}

fn term(args: &Args, w: Workload) -> Result<Tree, String> {
    let src = args.positional.get(1).ok_or("missing term")?;
    let t = Tree::parse(src)?;
    t.validate(w)?;
    Ok(t)
}

fn real_main() -> Result<(), String> {
    let args = Args::parse(std::env::args().skip(1), &[])?;
    let file = || args.positional.get(1).map(String::as_str).ok_or("missing FILE".to_string());
    match args.positional.first().map(String::as_str) {
        Some("stats") => {
            let d = load(file()?)?;
            let live = d.reachable().iter().filter(|x| **x).count();
            let (g, _) = EGraph::from_dag(&d);
            println!("workload   {}", d.workload.name());
            println!("nodes      {}", d.len());
            println!("reachable  {}", live);
            println!("cost       {}", d.cost()?);
            println!("classes    {}", g.class_count());
            Ok(())
        }
        Some("run") => {
            let d = load(file()?)?;
            let rules_path = args.get_or("rules", d.workload.rules_file());
            let rules = RuleSet::load(d.workload, rules_path)?;
            let strategy = Strategy::parse(args.get_or("strategy", "mixed")).ok_or("unknown --strategy")?;
            let cfg = RunConfig { strategy, ..RunConfig::default() };
            let out = run(&d, &rules, &cfg).map_err(|e| e.to_string())?;
            eprintln!(
                "cost {} -> {} (lower bound {:?}), {} classes, {} iterations",
                d.cost()?,
                out.extraction.cost,
                out.extraction.lower_bound,
                out.classes,
                out.report.iterations
            );
            if let Some(p) = args.get("out") {
                let f = File::create(p).map_err(|e| format!("{}: {}", p, e))?;
                let mut w = BufWriter::new(f);
                out.extraction.dag.write_to(&mut w).and_then(|_| w.flush()).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        Some("dump") => {
            let d = load(file()?)?;
            let limit: usize = args.num("limit", 2_000)?;
            let (g, root) = EGraph::from_dag(&d);
            println!("{}", g.to_json(root, limit));
            Ok(())
        }
        Some("cost") => {
            let w = workload(&args)?;
            let t = term(&args, w)?;
            println!("shared {}  unshared {}", t.dag_cost(w)?, t.tree_cost(w)?);
            Ok(())
        }
        Some("reference") => {
            let w = workload(&args)?;
            let t = term(&args, w)?;
            let rules = RuleSet::load(w, args.get_or("rules", w.rules_file()))?;
            let cfg = RefConfig {
                max_size: args.num("max-size", t.size() + 2)?,
                max_states: args.num("max-states", 200_000)?,
            };
            let r = optimum(&t, &rules.rules, w, cfg)?;
            println!("best      {}", r.best);
            println!("cost      {} (input {})", r.cost, t.dag_cost(w)?);
            println!("states    {}", r.states);
            println!("complete  {}", r.complete);
            Ok(())
        }
        _ => Err("usage: eqloom stats|run|dump|cost|reference ...  (see README)".into()),
    }
}
