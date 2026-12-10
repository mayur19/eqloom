//! Semantic evaluation, used to confirm an extracted term still means the
//! same thing as the input.
//!
//! - arith: 64-bit wrapping integers, variables get fixed pseudo-random
//!   values per trial.
//! - circuit: 64 random input vectors at once, one per bit.
//! - tensor: small integer matrices with wrapping arithmetic. Shapes over
//!   [`TENSOR_EVAL_LIMIT`] elements are not evaluated; for those the check
//!   falls back to shape agreement only (EQ-905 tracks a sampled check).
//!
//! Agreement on a few trials is evidence, not proof. Proof certificates
//! are EQ-1001.

use crate::dag::Dag;
use crate::rng::hash_str;
use crate::tree::Tree;
use crate::workload::{Leaf, Workload};

pub const TENSOR_EVAL_LIMIT: u64 = 64 * 64;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    Word(u64),
    Matrix { rows: u64, cols: u64, data: Vec<u64> },
    /// Too large to evaluate; only the shape is known.
    Shape(u64, u64),
}

fn leaf_value(w: Workload, op: &str, trial: u64) -> Value {
    match w.leaf(op) {
        Some(Leaf::Const(c)) => match w {
            Workload::Circuit => Value::Word(if c == 0 { 0 } else { u64::MAX }),
            _ => Value::Word(c as u64),
        },
        Some(Leaf::Tensor((m, n))) => {
            if m * n > TENSOR_EVAL_LIMIT {
                return Value::Shape(m, n);
            }
            let data = (0..m * n).map(|i| hash_str(op, trial * 1_000_003 + i) % 97).collect();
            Value::Matrix { rows: m, cols: n, data }
        }
        _ => Value::Word(hash_str(op, trial)),
    }
}

fn apply(w: Workload, op: &str, kids: &[Value]) -> Result<Value, String> {
    use Value::*;
    let word = |i: usize| match kids[i] {
        Word(v) => Ok(v),
        _ => Err(format!("`{}` expects scalar operands", op)),
    };
    match w {
        Workload::Arith => Ok(Word(match op {
            "+" => word(0)?.wrapping_add(word(1)?),
            "-" => word(0)?.wrapping_sub(word(1)?),
            "*" => word(0)?.wrapping_mul(word(1)?),
            "neg" => word(0)?.wrapping_neg(),
            "shl" => word(0)?.wrapping_shl((word(1)? & 63) as u32),
            _ => return Err(format!("unknown arith op `{}`", op)),
        })),
        Workload::Circuit => Ok(Word(match op {
            "and" => word(0)? & word(1)?,
            "or" => word(0)? | word(1)?,
            "xor" => word(0)? ^ word(1)?,
            "not" => !word(0)?,
            "mux" => {
                let s = word(0)?;
                (s & word(1)?) | (!s & word(2)?)
            }
            _ => return Err(format!("unknown circuit op `{}`", op)),
        })),
        Workload::Tensor => tensor_op(op, kids),
    }
}

fn shape_of(v: &Value) -> (u64, u64) {
    match v {
        Value::Matrix { rows, cols, .. } => (*rows, *cols),
        Value::Shape(r, c) => (*r, *c),
        Value::Word(_) => (1, 1),
    }
}

fn tensor_op(op: &str, kids: &[Value]) -> Result<Value, String> {
    let shapes: Vec<_> = kids.iter().map(shape_of).collect();
    let (_, out) = Workload::Tensor.node_cost(op, &shapes)?;
    let all_dense = kids.iter().all(|k| matches!(k, Value::Matrix { .. }));
    if !all_dense || out.0 * out.1 > TENSOR_EVAL_LIMIT {
        return Ok(Value::Shape(out.0, out.1));
    }
    let get = |v: &Value, r: u64, c: u64| match v {
        Value::Matrix { cols, data, .. } => data[(r * cols + c) as usize],
        _ => unreachable!(),
    };
    let (m, n) = out;
    let mut data = vec![0u64; (m * n) as usize];
    for r in 0..m {
        for c in 0..n {
            data[(r * n + c) as usize] = match op {
                "add" => get(&kids[0], r, c).wrapping_add(get(&kids[1], r, c)),
                "tr" => get(&kids[0], c, r),
                "mm" => (0..shapes[0].1).fold(0u64, |acc, k| {
                    acc.wrapping_add(get(&kids[0], r, k).wrapping_mul(get(&kids[1], k, c)))
                }),
                _ => return Err(format!("unknown tensor op `{}`", op)),
            };
        }
    }
    Ok(Value::Matrix { rows: m, cols: n, data })
}

pub fn eval_tree(w: Workload, t: &Tree, trial: u64) -> Result<Value, String> {
    if t.kids.is_empty() {
        w.check(&t.op, 0)?;
        return Ok(leaf_value(w, &t.op, trial));
    }
    let kids = t
        .kids
        .iter()
        .map(|k| eval_tree(w, k, trial))
        .collect::<Result<Vec<_>, _>>()?;
    apply(w, &t.op, &kids)
}

/// Evaluate a DAG bottom-up; each node is computed once.
pub fn eval_dag(d: &Dag, trial: u64) -> Result<Value, String> {
    let live = d.reachable();
    let mut vals: Vec<Option<Value>> = vec![None; d.len()];
    for (id, n) in d.nodes.iter().enumerate() {
        if !live[id] {
            continue;
        }
        let op = &d.symbols[n.op as usize];
        let v = if n.kids.is_empty() {
            leaf_value(d.workload, op, trial)
        } else {
            let kids: Vec<Value> = n
                .kids
                .iter()
                .map(|&k| vals[k as usize].clone().expect("child evaluated"))
                .collect();
            apply(d.workload, op, &kids)?
        };
        vals[id] = Some(v);
    }
    Ok(vals[d.root as usize].take().expect("root evaluated"))
}

/// True when both DAGs agree on `trials` evaluations.
pub fn agree(a: &Dag, b: &Dag, trials: u64) -> Result<bool, String> {
    for t in 0..trials {
        if eval_dag(a, t)? != eval_dag(b, t)? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(w: Workload, a: &str, b: &str) -> bool {
        let (a, b) = (Tree::parse(a).unwrap(), Tree::parse(b).unwrap());
        (0..4).all(|t| eval_tree(w, &a, t).unwrap() == eval_tree(w, &b, t).unwrap())
    }

    #[test]
    fn arith_identities() {
        assert!(same(Workload::Arith, "(* x (+ y z))", "(+ (* x y) (* x z))"));
        assert!(same(Workload::Arith, "(* x #2)", "(shl x #1)"));
        assert!(!same(Workload::Arith, "(+ x y)", "(* x y)"));
    }

    #[test]
    fn circuit_identities() {
        assert!(same(Workload::Circuit, "(not (and a b))", "(or (not a) (not b))"));
        assert!(same(Workload::Circuit, "(mux s a b)", "(or (and s a) (and (not s) b))"));
        assert!(!same(Workload::Circuit, "(and a b)", "(or a b)"));
    }

    #[test]
    fn tensor_identities() {
        let w = Workload::Tensor;
        assert!(same(w, "(mm A@2x3 (mm B@3x4 C@4x2))", "(mm (mm A@2x3 B@3x4) C@4x2)"));
        assert!(same(w, "(tr (mm A@2x3 B@3x4))", "(mm (tr B@3x4) (tr A@2x3))"));
        assert!(eval_tree(w, &Tree::parse("(mm A@2x3 B@2x3)").unwrap(), 0).is_err());
    }
}
