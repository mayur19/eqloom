# Testing

All commands run from the repository root after `cargo build --release`.

## Unit tests

```
cargo test --release
```

Covers the formats, rule parser, workloads, evaluation, generators,
reference search and the parts of the e-graph that exist.

## Runners (pass/total)

| Command | What it checks | Today |
|---------|----------------|-------|
| `eqloom-check small` | exact optimum on 1,500 small cases | 0/1,500 |
| `eqloom-check large --profile full` | within tolerance of planted bound, 12 cases at millions of nodes | 0/12 |
| `eqloom-check determinism` | byte-identical output across runs and thread counts | 0/53 |
| `eqloom-check reference --sample 100` | stored optima re-derive exactly | 100/100 |

Every failure line names the task that will fix it, for example:

```
small (exact optimum): 0/1500 pass
     1500  not implemented: pattern compiler for e-matching (EQ-201)
```

Write results to a file with `--json results.json`.

The `reference` mode checks the suite itself, not the engine. It is there
so nobody has to take the stored optima on trust.

## Budgets

```
eqloom-bench                       # full scale, counts toward the bars
eqloom-bench --scale smoke         # harness check only, NOT ELIGIBLE
eqloom-bench --only B05,B09
```

Output columns: id, title, metric, limit, measured value, status, task.
Status is `MET`, `MISSED` or `FAIL (reason)`.

Full-scale runs need about 2 GB for generation alone, and far more once
saturation works. Run them on the reference machine (4 cores, 16 GB).

## Regenerating the small suite

```
eqloom-gen small-suite --per-workload 500 --seed 0 --max-states 20000
```

About 10 minutes (single-threaded). Output is deterministic, so a regenerated file
must be byte-identical to the committed one. If you change the generator or
the rule files, regenerate and commit the new suite in the same change.

## Generating large inputs by hand

```
eqloom-gen dag --workload arith --nodes 5000000 --seed 1 --out arith-5m.eqd --planted arith-5m.planted.eqd
eqloom stats arith-5m.eqd
```

The generator prints input and planted cost. The planted DAG is the target
the engine has to reach (or beat) within tolerance.

## Viewer

```
cd web && npm run build
eqloom dump small.eqd > web/graph.json
```

Open `web/index.html` through any static file server and load
`graph.json`. A browser test is EQ-712.
