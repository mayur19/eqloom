# Eqloom specification

## 1. Scope

Eqloom takes an expression (as a DAG), a set of rewrite rules and a cost
model, and returns the cheapest equivalent expression it can find. It does
this by equality saturation: the e-graph keeps every form it has seen at
once, so rewriting never loses an option, and the choice of the best form
is deferred to a separate extraction step.

Three workloads ship with the engine. Each is a small language with exact
semantics so that results can be checked by evaluation:

| Workload | Operators | Leaves | Semantics |
|----------|-----------|--------|-----------|
| arith | `+ - * shl` (2), `neg` (1) | `x0`, `#5` | 64-bit wrapping integers |
| circuit | `and or xor` (2), `not` (1), `mux` (3) | `i0`, `#0`, `#1` | bitwise on 64 parallel inputs |
| tensor | `mm add` (2), `tr` (1) | `A1@64x128` | integer matrices, wrapping |

## 2. Term formats

### 2.1 s-expressions

`(op child child ...)` or a bare leaf. Used for small terms, rule patterns
and the small suite.

### 2.2 `.eqd` DAG text

```
eqloom-dag 1 <workload>
<id> <op> [child ids...]
...
root <id>
```

- IDs start at 0 and increase by one per line.
- Every child ID is smaller than its parent's ID.
- Exactly one `root` line.
- Readers reject anything else with a line number.

A binary form is planned (EQ-008).

## 3. Rules

```
name: lhs => rhs
name: lhs <=> rhs      ; both directions
```

Variables are `?name`. A pattern variable that appears twice must bind
equal classes. A direction is unusable when its left side is a bare
variable or its right side uses an unbound variable; `=>` rules with that
problem are errors, while `<=>` rules drop the bad direction with a note.

Every shipped rule must be an identity under the workload's semantics.
EQ-1006 enforces this by random evaluation.

## 4. E-graph

- `add(op, children) -> class`: hash-consed on canonical children.
- `union(a, b)`: merges two classes; congruence is restored by
  `rebuild()`.
- After `rebuild()`, no two nodes with the same operator and the same
  canonical children are in different classes, and the memo table holds
  only canonical nodes.

Saturation repeats: match all rules, apply right sides, union, rebuild.
It stops when an iteration adds nothing (saturated) or a limit is hit
(iterations, nodes, time).

## 5. Cost

The cost of a term is the sum of per-node costs over its **distinct**
nodes. A subterm used twice is paid for once. This matches what a
compiler or circuit actually pays, and it is why extraction is hard: the
cheapest node per class, chosen independently, can be far from optimal
when sharing is possible.

Per-node costs:

| Workload | Costs |
|----------|-------|
| arith | `*` 4; `+ - neg shl` 1; leaves 0 |
| circuit | `not` 1; `and or` 2; `xor` 3; `mux` 4; leaves 0 |
| tensor | `mm` m·k·n; `add` m·n; `tr` m·n; leaves 0 |

## 6. Correctness bars

### 6.1 Small suite: exact optimum

`tests/suites/small/cases.tsv` holds 1,500 small terms (500 per workload).
For each, the reference search (`src/reference.rs`) explored every term
reachable by rule applications without exceeding `max_size` nodes and
recorded the cheapest cost. The search finished for every stored case, so
`ref_cost` is the exact optimum within that size bound.

A case passes when the engine's output:

1. evaluates equal to the input on 5 trials, and
2. costs at most `ref_cost`.

The engine may find a cheaper term by going through larger intermediate
terms; that still passes.

### 6.2 Large suite: planted bound

Each large case is generated from (workload, nodes, seed). The generator
builds a compact planted term and an obfuscated input from it at the same
time, using only obfuscations that rules can undo. The planted cost is
therefore an upper bound on the optimum.

| Workload | Full-scale nodes | Seeds | Tolerance over planted |
|----------|------------------|-------|------------------------|
| arith | 5,000,000 | 4 | 2% |
| circuit | 2,000,000 | 4 | 3% |
| tensor | 1,000,000 | 4 | 5% |

A case passes when the output evaluates equal to the input (3 trials) and
costs at most planted × (1 + tolerance). Only the `full` profile counts.
`mid` and `smoke` print NOT ELIGIBLE.

### 6.3 Determinism

For the first 50 small cases and the smoke large cases, the engine runs
three times (4 threads, 4 threads, 1 thread). The serialized output must
be byte-identical across the three runs.

### 6.4 Budgets

`bench/budgets.json`, measured by `eqloom-bench` on the reference machine
(4 cores, 16 GB, no GPU). Budgets only count at full scale.

## 7. Extraction strategies

| Strategy | Description | Optimal? |
|----------|-------------|----------|
| greedy | cheapest node per class, bottom-up, unshared costs | no |
| exact | own branch and bound with a relaxation lower bound (own simplex) | yes, within budget |
| mixed | greedy start, local search, exact solve on selected regions | no, but bounded gap |

No external solver libraries. The exact solver, the simplex and the
local search are part of this project.

## 8. Viewer dump format

`eqloom dump FILE.eqd` prints:

```json
{"workload":"arith","root":12,"classCount":40,"nodeCount":52,
 "classes":[{"id":0,"nodes":[{"op":"x","children":[]}]}, ...]}
```

`classes` is capped by `--limit`; `classCount` is always the true total.

## 9. Command-line tools

| Command | Purpose |
|---------|---------|
| `eqloom stats/run/dump/cost/reference` | main tool |
| `eqloom-gen dag/small-suite` | seeded generators |
| `eqloom-check small/large/determinism/reference` | pass/total runners |
| `eqloom-bench` | budget harness |
