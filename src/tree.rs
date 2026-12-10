//! Owned expression trees and the s-expression text form.
//!
//! Trees are only for small terms (the reference search and the small
//! suite). Large inputs use [`crate::dag::Dag`].

use crate::workload::{Shape, Workload};
use std::collections::HashMap;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tree {
    pub op: String,
    pub kids: Vec<Tree>,
}

impl Tree {
    pub fn leaf(op: &str) -> Tree {
        Tree { op: op.to_string(), kids: Vec::new() }
    }

    pub fn node(op: &str, kids: Vec<Tree>) -> Tree {
        Tree { op: op.to_string(), kids }
    }

    pub fn size(&self) -> usize {
        1 + self.kids.iter().map(Tree::size).sum::<usize>()
    }

    pub fn parse(src: &str) -> Result<Tree, String> {
        let toks = tokenize(src);
        let mut pos = 0;
        let t = parse_at(&toks, &mut pos)?;
        if pos != toks.len() {
            return Err(format!("trailing input after term at token {}", pos));
        }
        Ok(t)
    }

    pub fn validate(&self, w: Workload) -> Result<(), String> {
        w.check(&self.op, self.kids.len())?;
        self.kids.iter().try_for_each(|k| k.validate(w))
    }

    /// Cost with sharing: structurally equal subtrees are paid for once.
    /// Errors when shapes do not line up.
    pub fn dag_cost(&self, w: Workload) -> Result<u64, String> {
        let mut seen: HashMap<&Tree, Shape> = HashMap::new();
        let mut total = 0u64;
        self.cost_walk(w, &mut seen, &mut total)?;
        Ok(total)
    }

    fn cost_walk<'a>(
        &'a self,
        w: Workload,
        seen: &mut HashMap<&'a Tree, Shape>,
        total: &mut u64,
    ) -> Result<Shape, String> {
        if let Some(s) = seen.get(self) {
            return Ok(*s);
        }
        let mut shapes = Vec::with_capacity(self.kids.len());
        for k in &self.kids {
            shapes.push(k.cost_walk(w, seen, total)?);
        }
        let (c, s) = w.node_cost(&self.op, &shapes)?;
        *total = total.saturating_add(c);
        seen.insert(self, s);
        Ok(s)
    }

    /// Cost without sharing, kept for comparison in reports.
    pub fn tree_cost(&self, w: Workload) -> Result<u64, String> {
        fn go(t: &Tree, w: Workload) -> Result<(u64, Shape), String> {
            let mut shapes = Vec::new();
            let mut sum = 0u64;
            for k in &t.kids {
                let (c, s) = go(k, w)?;
                sum = sum.saturating_add(c);
                shapes.push(s);
            }
            let (c, s) = w.node_cost(&t.op, &shapes)?;
            Ok((sum.saturating_add(c), s))
        }
        go(self, w).map(|(c, _)| c)
    }
}

impl fmt::Display for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.kids.is_empty() {
            return write!(f, "{}", self.op);
        }
        write!(f, "({}", self.op)?;
        for k in &self.kids {
            write!(f, " {}", k)?;
        }
        write!(f, ")")
    }
}

pub(crate) fn tokenize(src: &str) -> Vec<String> {
    let mut toks = Vec::new();
    let mut cur = String::new();
    for c in src.chars() {
        match c {
            '(' | ')' => {
                if !cur.is_empty() {
                    toks.push(std::mem::take(&mut cur));
                }
                toks.push(c.to_string());
            }
            c if c.is_whitespace() => {
                if !cur.is_empty() {
                    toks.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        toks.push(cur);
    }
    toks
}

fn parse_at(toks: &[String], pos: &mut usize) -> Result<Tree, String> {
    let tok = toks.get(*pos).ok_or("unexpected end of input")?;
    *pos += 1;
    match tok.as_str() {
        "(" => {
            let op = toks.get(*pos).ok_or("missing operator after `(`")?;
            if op == "(" || op == ")" {
                return Err(format!("expected operator at token {}", *pos));
            }
            *pos += 1;
            let op = op.clone();
            let mut kids = Vec::new();
            loop {
                match toks.get(*pos).map(String::as_str) {
                    Some(")") => {
                        *pos += 1;
                        break;
                    }
                    Some(_) => kids.push(parse_at(toks, pos)?),
                    None => return Err("unclosed `(`".into()),
                }
            }
            if kids.is_empty() {
                return Err(format!("operator `{}` with no operands", op));
            }
            Ok(Tree { op, kids })
        }
        ")" => Err(format!("unexpected `)` at token {}", *pos - 1)),
        atom => Ok(Tree::leaf(atom)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let src = "(+ (* x #2) (neg y))";
        let t = Tree::parse(src).unwrap();
        assert_eq!(t.to_string(), src);
        assert_eq!(t.size(), 6);
    }

    #[test]
    fn sharing_is_paid_once() {
        let t = Tree::parse("(+ (* a b) (* a b))").unwrap();
        assert_eq!(t.tree_cost(Workload::Arith).unwrap(), 9);
        assert_eq!(t.dag_cost(Workload::Arith).unwrap(), 5);
    }

    #[test]
    fn errors() {
        assert!(Tree::parse("(+ a").is_err());
        assert!(Tree::parse("a b").is_err());
        assert!(Tree::parse("()").is_err());
        assert!(Tree::parse("(+)").is_err());
    }
}
