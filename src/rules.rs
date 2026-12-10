//! Rewrite rule language.
//!
//! ```text
//! ; comment
//! comm-add:  (+ ?a ?b) => (+ ?b ?a)
//! assoc-add: (+ ?a (+ ?b ?c)) <=> (+ (+ ?a ?b) ?c)
//! ```
//!
//! `<=>` adds both directions. A direction is dropped when its left side
//! is a bare variable (it would match everything) or its right side uses a
//! variable the left side does not bind. Dropped directions are reported
//! by [`RuleSet::skipped`] so rule authors can see them.
//!
//! Conditional rules (`if` clauses) are EQ-108.

use crate::tree::{tokenize, Tree};
use crate::workload::Workload;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Pattern {
    Var(String),
    Node(String, Vec<Pattern>),
}

impl Pattern {
    pub fn parse(src: &str) -> Result<Pattern, String> {
        let toks = tokenize(src);
        let mut pos = 0;
        let p = parse_at(&toks, &mut pos)?;
        if pos != toks.len() {
            return Err("trailing input after pattern".into());
        }
        Ok(p)
    }

    pub fn vars(&self, out: &mut BTreeSet<String>) {
        match self {
            Pattern::Var(v) => {
                out.insert(v.clone());
            }
            Pattern::Node(_, kids) => kids.iter().for_each(|k| k.vars(out)),
        }
    }

    pub fn validate(&self, w: Workload) -> Result<(), String> {
        match self {
            Pattern::Var(_) => Ok(()),
            Pattern::Node(op, kids) => {
                w.check(op, kids.len())?;
                kids.iter().try_for_each(|k| k.validate(w))
            }
        }
    }

    /// Match against a tree at its root, extending `env`.
    pub fn match_tree<'t>(&self, t: &'t Tree, env: &mut HashMap<String, &'t Tree>) -> bool {
        match self {
            Pattern::Var(v) => match env.get(v) {
                Some(bound) => *bound == t,
                None => {
                    env.insert(v.clone(), t);
                    true
                }
            },
            Pattern::Node(op, kids) => {
                if *op != t.op || kids.len() != t.kids.len() {
                    return false;
                }
                kids.iter().zip(&t.kids).all(|(p, k)| p.match_tree(k, env))
            }
        }
    }

    pub fn instantiate(&self, env: &HashMap<String, &Tree>) -> Tree {
        match self {
            Pattern::Var(v) => env[v].clone(),
            Pattern::Node(op, kids) => Tree {
                op: op.clone(),
                kids: kids.iter().map(|k| k.instantiate(env)).collect(),
            },
        }
    }
}

impl std::fmt::Display for Pattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Pattern::Var(v) => write!(f, "?{}", v),
            Pattern::Node(op, kids) if kids.is_empty() => write!(f, "{}", op),
            Pattern::Node(op, kids) => {
                write!(f, "({}", op)?;
                for k in kids {
                    write!(f, " {}", k)?;
                }
                write!(f, ")")
            }
        }
    }
}

fn parse_at(toks: &[String], pos: &mut usize) -> Result<Pattern, String> {
    let tok = toks.get(*pos).ok_or("unexpected end of pattern")?;
    *pos += 1;
    match tok.as_str() {
        "(" => {
            let op = toks.get(*pos).ok_or("missing operator")?.clone();
            if op == "(" || op == ")" || op.starts_with('?') {
                return Err("expected operator after `(`".into());
            }
            *pos += 1;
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
            Ok(Pattern::Node(op, kids))
        }
        ")" => Err("unexpected `)`".into()),
        t if t.starts_with('?') => {
            let name = &t[1..];
            if name.is_empty() {
                return Err("empty variable name".into());
            }
            Ok(Pattern::Var(name.to_string()))
        }
        t => Ok(Pattern::Node(t.to_string(), Vec::new())),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub name: String,
    pub lhs: Pattern,
    pub rhs: Pattern,
}

impl Rule {
    /// All trees produced by applying this rule at the root of `t`.
    pub fn apply_at_root(&self, t: &Tree) -> Option<Tree> {
        let mut env = HashMap::new();
        if self.lhs.match_tree(t, &mut env) {
            Some(self.rhs.instantiate(&env))
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RuleSet {
    pub rules: Vec<Rule>,
    pub skipped: Vec<String>,
}

impl RuleSet {
    pub fn parse(w: Workload, src: &str) -> Result<RuleSet, String> {
        let mut set = RuleSet::default();
        let mut names = BTreeSet::new();
        for (i, raw) in src.lines().enumerate() {
            let line = raw.split(';').next().unwrap().trim();
            if line.is_empty() {
                continue;
            }
            let at = i + 1;
            let (name, body) = line
                .split_once(':')
                .ok_or(format!("line {}: expected `name: lhs => rhs`", at))?;
            let name = name.trim();
            if name.is_empty() || name.contains(char::is_whitespace) {
                return Err(format!("line {}: bad rule name", at));
            }
            let (both, (l, r)) = if let Some(p) = body.split_once("<=>") {
                (true, p)
            } else if let Some(p) = body.split_once("=>") {
                (false, p)
            } else {
                return Err(format!("line {}: missing `=>` or `<=>`", at));
            };
            let lhs = Pattern::parse(l).map_err(|e| format!("line {}: {}", at, e))?;
            let rhs = Pattern::parse(r).map_err(|e| format!("line {}: {}", at, e))?;
            lhs.validate(w).map_err(|e| format!("line {}: {}", at, e))?;
            rhs.validate(w).map_err(|e| format!("line {}: {}", at, e))?;
            let mut dirs = vec![(name.to_string(), lhs.clone(), rhs.clone())];
            if both {
                dirs.push((format!("{}-rev", name), rhs, lhs));
            }
            for (n, l, r) in dirs {
                if !names.insert(n.clone()) {
                    return Err(format!("line {}: duplicate rule name `{}`", at, n));
                }
                if let Some(reason) = unusable(&l, &r) {
                    if !both {
                        return Err(format!("line {}: rule `{}` {}", at, n, reason));
                    }
                    set.skipped.push(format!("{} ({})", n, reason));
                    continue;
                }
                set.rules.push(Rule { name: n, lhs: l, rhs: r });
            }
        }
        Ok(set)
    }

    pub fn load(w: Workload, path: &str) -> Result<RuleSet, String> {
        let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path, e))?;
        RuleSet::parse(w, &src).map_err(|e| format!("{}: {}", path, e))
    }
}

fn unusable(l: &Pattern, r: &Pattern) -> Option<&'static str> {
    if matches!(l, Pattern::Var(_)) {
        return Some("has a bare variable on the left");
    }
    let (mut lv, mut rv) = (BTreeSet::new(), BTreeSet::new());
    l.vars(&mut lv);
    r.vars(&mut rv);
    if !rv.is_subset(&lv) {
        return Some("uses a right-side variable the left side does not bind");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_apply() {
        let src = "comm: (+ ?a ?b) => (+ ?b ?a)\nunit: (* ?x #1) <=> ?x ; comment\n";
        let set = RuleSet::parse(Workload::Arith, src).unwrap();
        assert_eq!(set.rules.len(), 2);
        assert_eq!(set.skipped.len(), 1);
        let t = Tree::parse("(+ x (* y #1))").unwrap();
        assert_eq!(set.rules[0].apply_at_root(&t).unwrap().to_string(), "(+ (* y #1) x)");
        let inner = &t.kids[1];
        assert_eq!(set.rules[1].apply_at_root(inner).unwrap().to_string(), "y");
    }

    #[test]
    fn nonlinear_patterns() {
        let set = RuleSet::parse(Workload::Arith, "self-sub: (- ?a ?a) => #0").unwrap();
        let r = &set.rules[0];
        assert!(r.apply_at_root(&Tree::parse("(- x x)").unwrap()).is_some());
        assert!(r.apply_at_root(&Tree::parse("(- x y)").unwrap()).is_none());
    }

    #[test]
    fn rejects_bad_rules() {
        assert!(RuleSet::parse(Workload::Arith, "bad: ?x => (+ ?x #0)").is_err());
        assert!(RuleSet::parse(Workload::Arith, "bad: (+ ?x #0) => ?y").is_err());
        assert!(RuleSet::parse(Workload::Arith, "bad: (frob ?x) => ?x").is_err());
        assert!(RuleSet::parse(Workload::Arith, "a: (neg ?x) => ?x\na: (neg ?x) => ?x").is_err());
    }
}
