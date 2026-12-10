# Tasks

Sizes: **S** small, **M** medium, **L** large, **XL** very large. Status is
`done` or blank (pending). Task IDs are referenced from code through
`NotImplemented` stubs and comments; every ID used in the code appears here.

A task is done when its acceptance note holds and the relevant runner or
budget line in `docs/TESTING.md` moves. "Passes" always means at full scale
when the task touches a budget.

## M0: Formats and plumbing

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-001 | S | done | s-expression term parser and printer | round trip on every small-suite input |
| EQ-002 | M | done | `.eqd` DAG text format, reader and writer | rejects forward references and bad arity, line numbers in errors |
| EQ-003 | M | done | rule language parser with `=>` and `<=>` | unusable directions reported, duplicate names rejected |
| EQ-004 | M | done | workload definitions: arity, leaves, cost per node | shapes checked for tensor; unit tests per workload |
| EQ-005 | S | done | seeded generator (platform-independent) | same sequence on every target |
| EQ-006 | S | done | minimal JSON reader for budgets and results | rejects trailing data, unterminated strings |
| EQ-007 | S | done | shared argument parser and peak-memory probe | works on Linux via /proc and on other unix via rusage |
| EQ-008 | M |  | binary `.eqb` DAG format with varint children and a symbol table | 5M-node arith file under 40 MB; reader 5x faster than text |
| EQ-009 | M |  | streaming `.eqd` reader that never holds the whole file | 5M-node file read with under 300 MB extra memory |
| EQ-010 | M |  | `.eqd` validator command with precise diagnostics | `eqloom check-file` reports every error, not just the first |
| EQ-011 | M |  | conditional-rule syntax in the rule language (`if` clauses on analyses) | parser, printer and validation; see EQ-108 for evaluation |
| EQ-012 | L |  | packed DAG layout (flat child array + offsets) | 5M-node DAG under 120 MB in memory |
| EQ-013 | M |  | fast `.eqd` writer and reader (no per-line allocation) | budget B09 met |
| EQ-014 | M |  | rule-file includes and named rule groups | `@include` and `[group]` blocks; groups selectable on the command line |
| EQ-015 | S |  | error type for user-facing failures with exit codes | all binaries map errors to documented codes |
| EQ-016 | M |  | term pretty-printer with line breaking for large outputs | 80-column output, stable across runs |

## M1: E-graph core

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-101 | S | done | union-find with path halving | unit tests |
| EQ-102 | M | done | hash-consed `add` with canonical children | duplicates share a class |
| EQ-103 | M | done | `union` that merges node lists and marks classes dirty | smaller list moves into larger |
| EQ-104 | XL |  | rebuild: restore congruence closure after unions | budget B06 met; property test: after rebuild no two congruent nodes live in different classes |
| EQ-105 | L |  | parent index per class for upward repair and matching | rebuild touches only affected parents |
| EQ-106 | M |  | memo table cleanup during rebuild (remove stale keys) | memo size equals live node count after rebuild |
| EQ-107 | M |  | dedupe node lists inside a class after rebuild | no duplicate canonical nodes in a class |
| EQ-108 | L |  | evaluate conditional rules against class analyses | conditions see analysis values; false conditions block the rewrite |
| EQ-109 | L |  | generic class analysis framework (make, merge, modify hooks) | constant folding and shape analysis built on it |
| EQ-110 | L |  | built-in analyses: constant value, tensor shape, circuit constant | analysis values agree with evaluation on all small cases |
| EQ-111 | XL |  | compact node arena (no per-node `Vec`), interned child slices | budget B05 met; memory per node under 40 bytes |
| EQ-112 | M |  | class iteration in deterministic order | output independent of hash seed |
| EQ-113 | M |  | e-graph snapshot and restore (for backtracking schedulers) | restore returns identical structure |
| EQ-114 | L |  | incremental e-graph checker for debug builds | detects broken invariants within one rebuild |
| EQ-115 | M |  | node and class limits with clean stop | node_limit respected within 1% |
| EQ-116 | M |  | garbage collection of classes unreachable from the root | optional pass; extraction result unchanged |
| EQ-117 | L |  | explanation log: record why each union happened | input for proofs in M10 |
| EQ-118 | M |  | class-size and growth statistics for reports | printed per iteration with `--stats` |

## M2: E-matching

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-201 | XL |  | pattern compiler: left sides to matching programs | every rule compiles; programs printed with `--dump-programs` |
| EQ-202 | L |  | matching virtual machine over the e-graph | matches equal the naive matcher on all small cases |
| EQ-203 | M |  | naive top-down matcher kept as a test oracle | used only in tests |
| EQ-204 | L |  | operator index: classes containing each operator | matching starts from the index, not a full scan |
| EQ-205 | L |  | nonlinear patterns (repeated variables) | `(- ?a ?a)` matches only when classes are equal |
| EQ-206 | L |  | constant leaves and literal checks inside patterns | `#0` patterns match constant classes via analysis |
| EQ-207 | XL |  | relational matching: compile patterns to joins over node tables | faster than the VM on circuit rules; same matches |
| EQ-208 | L |  | variable ordering for relational matching | ordering chosen per pattern from table sizes |
| EQ-209 | L |  | incremental matching: only search near classes changed since last iteration | match count per iteration equals full search |
| EQ-210 | M |  | match deduplication across iterations | no rewrite applied twice for the same substitution |
| EQ-211 | M |  | multi-pattern rules (several left sides sharing variables) | parser and matcher; one example rule set |
| EQ-212 | L |  | matching over the compact arena (EQ-111) | no allocation per match in the hot loop |
| EQ-213 | M |  | match-count limits per rule per iteration | explosive rules capped, cap reported |
| EQ-214 | L |  | SIMD-friendly operator tables for the hot matching loop | budget B07 within 2x |
| EQ-215 | M |  | matcher fuzzing against the naive oracle | 1M random patterns and graphs, no mismatch |
| EQ-216 | M |  | per-rule match timing in reports | slowest rules listed |

## M3: Saturation loop and scheduling

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-301 | L |  | saturation loop: search, apply, rebuild, repeat | stops on saturation or limits; report filled in |
| EQ-302 | M |  | apply phase: instantiate right sides and union | right sides with shared variables built once |
| EQ-303 | M |  | iteration, node and time limits | each limit stops within one iteration |
| EQ-304 | M |  | simple scheduler (all rules every iteration) | baseline for comparisons |
| EQ-305 | L |  | back-off scheduler: ban rules that explode for a growing number of iterations | arith 5M stays under node limit |
| EQ-306 | L |  | rule priorities and phases (simplify first, expand later) | configurable per rule group |
| EQ-307 | L |  | cost-guided pruning: drop classes that cannot beat the current best | extraction result unchanged on small suite |
| EQ-308 | XL |  | memory-bounded saturation: spill or prune under a memory cap | budget B04 met |
| EQ-309 | M |  | stop reason and progress output | one line per iteration with classes, nodes, matches |
| EQ-310 | L |  | saturation checkpoints to disk and resume | resumed run gives identical output |
| EQ-311 | L |  | rule-set analysis: detect rules that always grow the graph | warnings printed at load time |
| EQ-312 | M |  | per-workload default schedules | defaults documented in SPEC |
| EQ-313 | L |  | time-sliced saturation interleaved with extraction | best-so-far available at any time |
| EQ-314 | M |  | regression test: saturation stops on every small case | no case hits the iteration limit |

## M4: Greedy extraction and cost models

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-401 | L |  | greedy bottom-up extraction (cheapest node per class, unshared costs) | valid term for every class; fixed point reached |
| EQ-402 | M |  | cycle handling in greedy extraction | classes only reachable through cycles get no choice; root always gets one |
| EQ-403 | L |  | shared-cost evaluation of an extraction choice | equals `Dag::cost` of the built DAG |
| EQ-404 | M |  | build the output DAG from a choice map | output passes `eqloom check-file` |
| EQ-405 | L |  | greedy with sharing awareness (cost of a node given already-chosen classes) | beats plain greedy on 80% of circuit cases |
| EQ-406 | M |  | pluggable cost model trait for user workloads | tensor cost reads shape analysis |
| EQ-407 | M |  | depth cost model for circuits (critical path) | not additive; separate extraction path |
| EQ-408 | L |  | area plus depth combined objective | weighted sum, documented |
| EQ-409 | M |  | tie-breaking that is deterministic and documented | same output on every run |
| EQ-410 | L |  | greedy extraction over 5M classes in budget | budget part of B01 |
| EQ-411 | M |  | extraction report: chosen cost, unshared cost, sharing saved | printed by `eqloom run` |
| EQ-412 | M |  | extraction from a sub-root (any class) | used by mixed strategy |

## M5: Exact extraction solver

The solver must be our own. No external solver libraries.

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-501 | XL |  | branch-and-bound exact extraction with shared costs | optimal on every small case; matches reference cost |
| EQ-502 | L |  | lower bound from a linear relaxation solved with our own simplex | bound never exceeds the optimum on small cases |
| EQ-503 | XL |  | own dense/sparse simplex implementation with exact rational fallback | solves the relaxation of 100k-class instances |
| EQ-504 | L |  | cycle constraints for exact extraction (no cyclic choices) | lazily added; no cyclic output ever |
| EQ-505 | L |  | branching rules: most fractional, cost-weighted, strong branching | measured on small and mid suites |
| EQ-506 | M |  | node limits and time limits in the solver | returns best-so-far plus bound |
| EQ-507 | L |  | presolve: remove dominated nodes and forced choices | instance size reduced by half on circuit cases |
| EQ-508 | L |  | class-to-class dependency decomposition into independent parts | parts solved separately and combined |
| EQ-509 | M |  | solver certificate: chosen cost plus proven bound | `lower_bound` filled in |
| EQ-510 | L |  | warm start from greedy solution | fewer nodes explored on 90% of cases |
| EQ-511 | L |  | cutting planes for shared-node constraints | gap closed faster on mid suite |
| EQ-512 | M |  | solver unit tests on hand-built instances | 30 instances with known optima |
| EQ-513 | L |  | exact solver on small suite within budget | budget B08 met |
| EQ-514 | M |  | solver statistics (nodes, cuts, gap over time) | printed with `--stats` |
| EQ-515 | L |  | parallel branch and bound with deterministic result | same output at 1 and 4 threads |
| EQ-516 | M |  | infeasible and unbounded detection in simplex | tested |
| EQ-517 | L |  | numerically safe pivoting and bound tightening | no wrong answers on 10k random LPs vs exact rational solve |
| EQ-518 | M |  | exhaustive enumeration solver for very small instances (test oracle) | agrees with branch and bound |

## M6: Mixed extraction

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-601 | XL |  | mixed strategy: greedy start, local search, exact solve on regions | large suite within tolerance of planted bound |
| EQ-602 | L |  | region selection: pick sub-graphs where greedy and bound disagree most | regions chosen within 1s on 5M classes |
| EQ-603 | L |  | local search moves: swap a class choice and repair sharing | monotone improvement |
| EQ-604 | L |  | simulated-cooling style acceptance with seeded randomness | deterministic for a seed |
| EQ-605 | M |  | time budget split between phases | configurable; defaults documented |
| EQ-606 | L |  | gap reporting: best found vs best lower bound | in check output for large suite |
| EQ-607 | M |  | fallback to greedy when exact phase times out | never worse than greedy |
| EQ-608 | L |  | region-level parallelism | 3x faster on 4 cores |
| EQ-609 | M |  | mixed strategy on small suite equals exact | 100% of small cases |
| EQ-610 | L |  | large-suite tuning per workload | all 12 full cases pass |
| EQ-611 | M |  | anytime output: write current best on SIGINT | file valid when interrupted |
| EQ-612 | M |  | extraction strategy comparison report | table per workload in docs |

## M7: Viewer

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-701 | S | done | load `eqloom dump` JSON and draw classes by depth | works for a few hundred classes |
| EQ-702 | L |  | layered layout with crossing reduction | readable at 2,000 classes |
| EQ-703 | M |  | pan and zoom on the canvas | smooth at 2,000 classes |
| EQ-704 | XL |  | cluster large graphs into expandable groups | 1M-class dump browsable |
| EQ-705 | L |  | streaming dump format for large graphs (chunks on demand) | server serves chunks; viewer requests by region |
| EQ-706 | M |  | highlight the extracted term in the graph | chosen nodes outlined |
| EQ-707 | L |  | step through saturation iterations | timeline slider |
| EQ-708 | M |  | search classes by operator or id | jump to result |
| EQ-709 | L |  | local viewer server command (`eqloom serve`) on loopback only | serves viewer and dumps |
| EQ-710 | M |  | explanation view: why are these two classes equal | uses EQ-117 log |
| EQ-711 | M |  | keyboard navigation and accessible labels | usable without a mouse |
| EQ-712 | M |  | viewer browser test with a headless browser | load, click, detail panel verified |

## M8: Arithmetic workload depth

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-801 | L |  | constant folding through analysis | `(* #2 #3)` class contains `#6` |
| EQ-802 | M |  | shift rules beyond doubling (`* #2^k` to `shl #k`) | conditional rule using constant analysis |
| EQ-803 | L |  | polynomial normal form as an analysis for equivalence hints | detects equal classes rules missed |
| EQ-804 | M |  | arith cost model variants (latency, throughput) | selectable by flag |
| EQ-805 | L |  | common-subexpression-heavy generator mode | sharing-sensitive cases in large suite |
| EQ-806 | M |  | arith-specific rule set lint (no non-ring identities) | evaluation fuzz confirms every rule |
| EQ-807 | L |  | factoring across shared subterms | planted bound reached on arith mid profile |
| EQ-808 | M |  | negative constant handling and `neg` canonicalisation | `#-3` and `(neg #3)` merged |

## M9: Circuit and tensor depth

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-901 | L |  | circuit constant propagation analysis | classes with constant value collapse |
| EQ-902 | L |  | circuit rules for majority and multiplexer trees | added rule groups with evaluation proof |
| EQ-903 | XL |  | technology mapping style cost: gate library file with areas | extraction against a user library |
| EQ-904 | L |  | tensor shape analysis feeding cost | cost model reads analysis, not leaf names |
| EQ-905 | M |  | sampled numeric check for large tensors (random projections) | large tensor cases checked beyond shape |
| EQ-906 | L |  | tensor rules for scaling and element-wise ops | new operators with arity and cost |
| EQ-907 | L |  | broadcast and batched matrix shapes | shapes with batch dimension |
| EQ-908 | M |  | circuit exhaustive truth-table check for up to 16 inputs | exact equivalence for small cases |
| EQ-909 | L |  | tensor memory-traffic cost model | alternative to multiply-add count |
| EQ-910 | M |  | circuit depth-aware generator mode | depth-sensitive cases |
| EQ-911 | L |  | user-defined workload loaded from a description file | operators, arity, costs and evaluator hooks |
| EQ-912 | M |  | workload description documentation and example | example workload passes its own small suite |

## M10: Proofs and verification

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-1001 | XL |  | proof certificates: rewrite sequence from input to output | every small-case output has a certificate |
| EQ-1002 | L |  | independent certificate checker (tree rewriting only) | rejects tampered certificates |
| EQ-1003 | L |  | shortest-explanation search over the union log | certificates under 2x minimal length on small suite |
| EQ-1004 | M |  | certificate file format | documented in SPEC |
| EQ-1005 | L |  | certificates for large outputs (streamed, per class) | 5M arith certificate checked within 5 minutes |
| EQ-1006 | M |  | rule soundness check by random evaluation | every shipped rule passes 10k trials |
| EQ-1007 | L |  | differential testing: engine vs reference on random small terms | 1M random terms, zero cost disagreements |
| EQ-1008 | M |  | regression corpus of past failures | runs in the default test target |
| EQ-1009 | L |  | equivalence check that does not rely on evaluation for circuits | truth-table or canonical form comparison |
| EQ-1010 | M |  | reference search speed-up (canonical ordering of commutative children) | small suite regenerated 3x faster, same optima |

## M11: Performance and budgets

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-1101 | XL |  | arith full-scale pipeline in budget | B01 met |
| EQ-1102 | XL |  | circuit full-scale pipeline in budget | B02 met |
| EQ-1103 | L |  | tensor full-scale pipeline in budget | B03 met |
| EQ-1104 | XL |  | peak memory at full scale | B04 and B12 met |
| EQ-1105 | L |  | exact extraction speed on small suite | B08 met |
| EQ-1106 | L |  | e-matching rate probe and budget | B07 measured and met |
| EQ-1107 | M |  | per-phase timing in bench output | load, saturate, rebuild, extract columns |
| EQ-1108 | L |  | allocation profiling build and report | top allocation sites listed |
| EQ-1109 | L |  | cache-friendly class ordering after rebuild | measurable gain on B01 |
| EQ-1110 | M |  | bench run history file and regression alert | 10% regression fails the run |
| EQ-1111 | M |  | isolate pipeline memory from generator memory in B04 | generator runs in a separate process |
| EQ-1112 | L |  | hash table tuned for e-node keys | faster than std map in B05 |
| EQ-1113 | M |  | release profile tuning and target-cpu notes | documented gains |
| EQ-1114 | L |  | mid-scale CI-style smoke budgets derived from full ones | clearly marked NOT ELIGIBLE |

## M12: Generators and suites

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-1201 | M | done | arith, circuit and tensor generators with planted bounds | planted term equivalent and not worse |
| EQ-1202 | M | done | small suite built from the exhaustive reference | 1,500 cases, all searches complete |
| EQ-1203 | M |  | generator speed at full scale | B10 and B11 met |
| EQ-1204 | L |  | harder small cases: larger size caps with the faster reference (EQ-1010) | 3,000 cases with size up to 18 |
| EQ-1205 | L |  | adversarial generator mode: rules that explode without scheduling | catches naive schedulers |
| EQ-1206 | M |  | planted-bound tightness study | report how often planted equals true optimum on mid cases |
| EQ-1207 | L |  | 20M-node stretch profile (not a bar, a stress test) | runs within 16 GB or fails clearly |
| EQ-1208 | M |  | suite manifest with checksums | runner refuses a modified suite |
| EQ-1209 | M |  | generator parameter documentation and examples | in TESTING |
| EQ-1210 | L |  | mixed-workload cases (circuits computing arithmetic) | new workload combining both |

## M13: Parallelism and determinism

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-1301 | L |  | parallel search phase across rules | 3x on 4 cores for B07 |
| EQ-1302 | XL |  | parallel apply with deterministic union order | output identical at 1 and 4 threads |
| EQ-1303 | XL |  | parallel rebuild | B06 met with 4 threads |
| EQ-1304 | M |  | thread pool owned by the engine (no global state) | two engines in one process |
| EQ-1305 | L |  | determinism runner passes on all cases | `eqloom-check determinism` 100% |
| EQ-1306 | M |  | fixed-point output canonical form | byte-identical across platforms |
| EQ-1307 | M |  | seeded randomness everywhere (no time-based seeds) | grep-enforced in tests |
| EQ-1308 | L |  | lock-free read path for matching during apply | measured gain |
| EQ-1309 | M |  | thread-count sweep in bench | 1, 2, 4 threads reported |
| EQ-1310 | M |  | cross-platform determinism check in docs | instructions and expected digests |

## M14: Library API, tooling and docs

| ID | Size | Status | Task | Acceptance |
|----|------|--------|------|------------|
| EQ-1401 | L |  | stable library API for embedding (builder, run, extract) | documented example compiles |
| EQ-1402 | M |  | rule sets as library values (not only files) | API and tests |
| EQ-1403 | L |  | C-compatible interface for other languages | header and example |
| EQ-1404 | M |  | `eqloom diff` between two DAGs (structural and cost) | used in reports |
| EQ-1405 | M |  | `eqloom simplify` one-shot command on a single term | prints best term and cost |
| EQ-1406 | M |  | man-style help for every command | `--help` everywhere |
| EQ-1407 | L |  | tutorial: writing a rule set for a new workload | follows EQ-911 |
| EQ-1408 | M |  | design notes on extraction hardness and the chosen approach | in docs |
| EQ-1409 | M |  | changelog and versioned file formats | format version checks |
| EQ-1410 | M |  | example gallery of before/after terms | generated from small suite |
| EQ-1411 | L |  | interactive REPL for exploring an e-graph | add, union, match, extract commands |
| EQ-1412 | M |  | shell completion files | bash and zsh |
