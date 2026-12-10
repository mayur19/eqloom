//! eqloom-gen: seeded workload generator.
//!
//!   eqloom-gen dag --workload arith --nodes 5000000 --seed 1 --out a.eqd [--planted p.eqd]
//!   eqloom-gen small-suite [--per-workload 600] [--seed 0] [--max-states 20000] [--out PATH]

use eqloom::cli::Args;
use eqloom::gen::{generate, GenParams};
use eqloom::suite::{build_small, write_small, SMALL_SUITE_PATH};
use eqloom::Workload;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("eqloom-gen: {}", e);
            ExitCode::from(2)
        }
    }
}

fn write_dag(d: &eqloom::dag::Dag, path: &str) -> Result<(), String> {
    let f = File::create(path).map_err(|e| format!("{}: {}", path, e))?;
    let mut w = BufWriter::with_capacity(1 << 20, f);
    d.write_to(&mut w).and_then(|_| w.flush()).map_err(|e| format!("{}: {}", path, e))
}

fn run() -> Result<(), String> {
    let args = Args::parse(std::env::args().skip(1), &[])?;
    match args.positional.first().map(String::as_str) {
        Some("dag") => {
            let w = Workload::parse(args.get_or("workload", "arith")).ok_or("unknown --workload")?;
            let nodes: usize = args.num("nodes", 100_000)?;
            let seed: u64 = args.num("seed", 1)?;
            let t = Instant::now();
            let case = generate(w, &GenParams::new(nodes, seed));
            let gen_ms = t.elapsed().as_millis();
            match args.get("out") {
                Some(p) => write_dag(&case.input, p)?,
                None => {
                    let stdout = std::io::stdout();
                    let mut lock = BufWriter::new(stdout.lock());
                    case.input.write_to(&mut lock).and_then(|_| lock.flush()).map_err(|e| e.to_string())?;
                }
            }
            if let Some(p) = args.get("planted") {
                write_dag(&case.planted, p)?;
            }
            eprintln!(
                "{} nodes={} input_cost={} planted_cost={} generated_in={}ms",
                w.name(),
                case.input.len(),
                case.input_cost,
                case.planted_cost,
                gen_ms
            );
            Ok(())
        }
        Some("small-suite") => {
            let per: usize = args.num("per-workload", 600)?;
            let seed: u64 = args.num("seed", 0)?;
            let max_states: usize = args.num("max-states", 20_000)?;
            let out = args.get_or("out", SMALL_SUITE_PATH);
            let t = Instant::now();
            let cases = build_small(per, seed, max_states, &mut |m| eprintln!("{}", m))?;
            std::fs::write(out, write_small(&cases)).map_err(|e| format!("{}: {}", out, e))?;
            eprintln!("wrote {} cases to {} in {:.1}s", cases.len(), out, t.elapsed().as_secs_f64());
            Ok(())
        }
        _ => Err("usage: eqloom-gen dag|small-suite [options]  (see docs/TESTING.md)".into()),
    }
}
