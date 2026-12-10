# Eqloom

Eqloom is a rewrite engine that finds the cheapest form of an expression.

You give it an expression (millions of nodes is the normal case), a file
of rewrite rules such as `(* ?a (+ ?b ?c)) <=> (+ (* ?a ?b) (* ?a ?c))`,
and a cost model. It loads the expression into an e-graph, a structure
that holds many equivalent expressions at once and shares their common
parts. It applies the rules until nothing new turns up or a limit is
hit, then picks the cheapest expression the e-graph now contains.

The picking step is the interesting part. Costs count shared subterms
once, because that is what a compiler or a chip actually pays for. With
shared costs, choosing the cheapest node in every class on its own is
only a heuristic, and finding the true optimum is NP-hard. Eqloom's plan
is a fast greedy pass for a first answer, a lower bound from a relaxation
solved by our own simplex code, and our own branch-and-bound solver to
close the gap where it can. There are no solver libraries anywhere in the
stack.

This repository is an early starter. The formats, rules, generators,
reference search and test harness work. The engine itself mostly does
not yet: matching, rebuilding, the saturation loop and every extractor
are stubs that say which task replaces them.

## Workloads

| Workload | What it is | Full-scale size |
|----------|------------|-----------------|
| arith | integer expressions over 64-bit wrapping arithmetic | 5,000,000 nodes |
| circuit | gate networks (`and`, `or`, `xor`, `not`, `mux`) | 2,000,000 gates |
| tensor | sums of matrix product chains with transposes | 1,000,000 operations |

Each generator is seeded. It builds a compact "planted" expression and an
obfuscated input from it side by side, so we always know a cost the engine
has to reach. Every obfuscation step can be undone by a shipped rule.

## Stack

- **Rust** (2021 edition, stable toolchain, standard library only, no
  crates). The engine, generators, runners and bench harness.
- **TypeScript**, compiled with `tsc` only, for the e-graph viewer in
  `web/`. No frameworks, no bundler.
- Plain text formats everywhere (`.eqd` DAGs, `.rules` files, a TSV
  suite, JSON budgets), so everything can be inspected and diffed.

Builds and runs offline. `cargo build --release` needs nothing from the
network because there are no dependencies.

## Quick start

```
cargo build --release
cargo test --release

./target/release/eqloom reference --workload arith "(+ (* x y) (* x z))"
./target/release/eqloom-gen dag --workload circuit --nodes 2000000 --seed 1 --out c.eqd
./target/release/eqloom stats c.eqd

./target/release/eqloom-check small
./target/release/eqloom-check large --profile full
./target/release/eqloom-check determinism
./target/release/eqloom-bench
```

## The bars

These are the checks the project is measured by. All of them run
automatically and print pass/total.

1. **Exact optimum on small cases.** 1,500 small terms (500 per workload)
   whose true optimum was found by a slow breadth-first search over every
   reachable term within a size bound (`src/reference.rs`, deliberately
   independent of the engine). The engine must match or beat it, and its
   output must evaluate equal to the input.
2. **Within tolerance of the planted bound at millions of nodes.** 12
   generated cases at full scale (4 seeds per workload). Output must
   evaluate equal to the input and cost no more than the planted cost plus
   2% (arith), 3% (circuit) or 5% (tensor).
3. **Determinism.** Three runs (4 threads, 4 threads, 1 thread) must give
   byte-identical output.
4. **Budgets.** Time and memory limits in `bench/budgets.json` on a
   4-core, 16 GB machine. Smaller runs are printed as NOT ELIGIBLE and
   never count.

### Current scores

| Bar | Score |
|-----|-------|
| Small suite, exact optimum | 0 / 1,500 |
| Large suite, full profile | 0 / 12 |
| Determinism | 0 / 53 |
| Budgets met at full scale | 0 / 12 |
| Reference self-check (suite integrity, not the engine) | 100 / 100 |

Every failing case currently stops at `EQ-201` (pattern compiler). Of the
12 budgets, eight cannot run yet because they need saturation, extraction
or rebuild. The four that can run all miss on a development laptop: e-graph
load 1,969 ms against 1,500, `.eqd` write and read 1,685 ms against 1,000,
arith generator 4,757 ms against 2,500, and tensor generator 894 ms against
500.

## Done vs pending

| Area | Done | Pending |
|------|------|---------|
| Formats | s-expressions, `.eqd` text DAGs, rule files | binary format, streaming reader, packed layout |
| Rules | parser, both directions, validity checks | conditional rules, includes, rule groups |
| E-graph | union-find, hash-consed add, union, DAG loading, JSON dump | rebuild (congruence closure), analyses, parent index, compact arena |
| Matching | nothing | pattern compiler, matching machine, relational matching, incremental matching |
| Saturation | config and report types | the loop, schedulers, limits, memory bounds, checkpoints |
| Extraction | interfaces | greedy, shared-cost greedy, own simplex, branch and bound, mixed strategy |
| Verification | evaluation-based equivalence, exhaustive reference search | proof certificates and an independent checker |
| Generators | three workloads with planted bounds, small-suite builder | adversarial modes, mixed workloads, larger stretch profiles |
| Harness | check runners, budgets file, bench harness | per-phase timing, history, memory isolation |
| Parallelism | nothing | parallel search, apply and rebuild with deterministic output |
| Viewer | load a dump, draw classes by depth, inspect a class | layered layout, clustering for large graphs, saturation timeline |

`docs/TASKS.md` has 194 tasks. 13 are done, and most of the rest are M, L
or XL.

## What won't work within the desktop limits

- **Memory is the real limit.** A 5M-node arith input already takes about
  1.2 GB just to generate and load. A saturated e-graph is commonly 10 to
  50 times larger than its input. Fitting full-scale saturation into 16 GB
  depends on the compact arena (EQ-111), cost-guided pruning (EQ-307) and
  memory-bounded saturation (EQ-308). Without them the full profile will
  run out of memory, not just time.
- **No GPU.** Some recent extraction work uses GPUs to relax the problem.
  That route is closed here, so the exact solver and its relaxation must
  be fast on 4 CPU cores.
- **Exact optima only exist for the small suite.** At millions of nodes,
  nobody can compute the true optimum, so the large bar uses the planted
  bound instead.
- **Evaluation is evidence, not proof.** Checking equivalence by random
  evaluation can in principle miss a wrong answer. Proof certificates are
  planned (EQ-1001).

## Layout

```
src/            engine library and binaries
  bin/          eqloom, eqloom-gen, eqloom-check, eqloom-bench
  gen/          seeded workload generators
rules/          rule files per workload
bench/          budgets.json
tests/suites/   the small suite (generated, committed)
web/            TypeScript viewer
docs/           SPEC, TESTING, TASKS
```

## About this project

Eqloom is an independent side project, built on personal time with personal
equipment. It was not made for, paid for by, or on behalf of any employer,
client or team, and it uses no employer's code, data or confidential
information. Every dataset in the repository is generated by the code here.
Third-party names and package licences are listed in
[docs/THIRD_PARTY.md](docs/THIRD_PARTY.md).

## License

MIT. See `LICENSE`.
