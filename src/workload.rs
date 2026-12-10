//! The three workload languages: operators, leaves, arity and cost models.
//!
//! Costs are per distinct node. A shared subexpression is paid for once,
//! which is what makes optimal extraction hard (see docs/SPEC.md §5).

pub type Shape = (u64, u64);

/// Scalars use this placeholder shape so the cost code stays uniform.
pub const SCALAR: Shape = (1, 1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Workload {
    Arith,
    Circuit,
    Tensor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    Var,
    Const(i64),
    Tensor(Shape),
}

impl Workload {
    pub const ALL: [Workload; 3] = [Workload::Arith, Workload::Circuit, Workload::Tensor];

    pub fn parse(s: &str) -> Option<Workload> {
        match s {
            "arith" => Some(Workload::Arith),
            "circuit" => Some(Workload::Circuit),
            "tensor" => Some(Workload::Tensor),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Workload::Arith => "arith",
            Workload::Circuit => "circuit",
            Workload::Tensor => "tensor",
        }
    }

    pub fn rules_file(self) -> &'static str {
        match self {
            Workload::Arith => "rules/arith.rules",
            Workload::Circuit => "rules/circuit.rules",
            Workload::Tensor => "rules/tensor.rules",
        }
    }

    /// Arity of an operator, or `None` if `op` is not an operator here.
    pub fn arity(self, op: &str) -> Option<usize> {
        match (self, op) {
            (Workload::Arith, "+" | "*" | "-" | "shl") => Some(2),
            (Workload::Arith, "neg") => Some(1),
            (Workload::Circuit, "and" | "or" | "xor") => Some(2),
            (Workload::Circuit, "not") => Some(1),
            (Workload::Circuit, "mux") => Some(3),
            (Workload::Tensor, "mm" | "add") => Some(2),
            (Workload::Tensor, "tr") => Some(1),
            _ => None,
        }
    }

    /// Classify a leaf token, or `None` if it is not a valid leaf.
    pub fn leaf(self, op: &str) -> Option<Leaf> {
        if let Some(num) = op.strip_prefix('#') {
            let v: i64 = num.parse().ok()?;
            return match self {
                Workload::Arith => Some(Leaf::Const(v)),
                Workload::Circuit if v == 0 || v == 1 => Some(Leaf::Const(v)),
                _ => None,
            };
        }
        match self {
            Workload::Tensor => {
                let (name, dims) = op.split_once('@')?;
                if !valid_name(name) {
                    return None;
                }
                let (m, n) = dims.split_once('x')?;
                let m: u64 = m.parse().ok()?;
                let n: u64 = n.parse().ok()?;
                if m == 0 || n == 0 {
                    return None;
                }
                Some(Leaf::Tensor((m, n)))
            }
            _ => {
                if valid_name(op) && self.arity(op).is_none() {
                    Some(Leaf::Var)
                } else {
                    None
                }
            }
        }
    }

    pub fn check(self, op: &str, nkids: usize) -> Result<(), String> {
        if nkids == 0 {
            if self.leaf(op).is_some() {
                return Ok(());
            }
            return Err(format!("{}: `{}` is not a valid leaf", self.name(), op));
        }
        match self.arity(op) {
            Some(a) if a == nkids => Ok(()),
            Some(a) => Err(format!("{}: `{}` takes {} operands, got {}", self.name(), op, a, nkids)),
            None => Err(format!("{}: unknown operator `{}`", self.name(), op)),
        }
    }

    /// Cost of one node and the shape it produces, given its children's
    /// shapes. Errors on shape mismatch (tensor) or bad arity.
    pub fn node_cost(self, op: &str, kids: &[Shape]) -> Result<(u64, Shape), String> {
        self.check(op, kids.len())?;
        if kids.is_empty() {
            return Ok(match self.leaf(op) {
                Some(Leaf::Tensor(s)) => (0, s),
                _ => (0, SCALAR),
            });
        }
        match self {
            Workload::Arith => {
                let c = match op {
                    "*" => 4,
                    _ => 1,
                };
                Ok((c, SCALAR))
            }
            Workload::Circuit => {
                let c = match op {
                    "not" => 1,
                    "and" | "or" => 2,
                    "xor" => 3,
                    "mux" => 4,
                    _ => unreachable!(),
                };
                Ok((c, SCALAR))
            }
            Workload::Tensor => match op {
                "mm" => {
                    let ((m, k1), (k2, n)) = (kids[0], kids[1]);
                    if k1 != k2 {
                        return Err(format!("mm shape mismatch {}x{} * {}x{}", m, k1, k2, n));
                    }
                    Ok((m * k1 * n, (m, n)))
                }
                "add" => {
                    if kids[0] != kids[1] {
                        return Err(format!("add shape mismatch {:?} + {:?}", kids[0], kids[1]));
                    }
                    Ok((kids[0].0 * kids[0].1, kids[0]))
                }
                "tr" => {
                    let (m, n) = kids[0];
                    Ok((m * n, (n, m)))
                }
                _ => unreachable!(),
            },
        }
    }
}

fn valid_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves() {
        assert_eq!(Workload::Arith.leaf("x1"), Some(Leaf::Var));
        assert_eq!(Workload::Arith.leaf("#-3"), Some(Leaf::Const(-3)));
        assert_eq!(Workload::Arith.leaf("neg"), None);
        assert_eq!(Workload::Circuit.leaf("#2"), None);
        assert_eq!(Workload::Tensor.leaf("A3@4x8"), Some(Leaf::Tensor((4, 8))));
        assert_eq!(Workload::Tensor.leaf("A3"), None);
    }

    #[test]
    fn tensor_costs() {
        let w = Workload::Tensor;
        assert_eq!(w.node_cost("mm", &[(2, 3), (3, 5)]), Ok((30, (2, 5))));
        assert!(w.node_cost("mm", &[(2, 3), (4, 5)]).is_err());
        assert_eq!(w.node_cost("tr", &[(2, 3)]), Ok((6, (3, 2))));
    }
}
