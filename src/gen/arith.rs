//! Arithmetic workload: polynomial-style expressions over wrapping
//! integers, obfuscated with distribution, identities and doubling.

use super::{GenParams, Pair, PairGen};
use crate::dag::Dag;
use crate::workload::Workload;

pub fn generate(p: &GenParams) -> (Dag, Dag) {
    let mut g = PairGen::new(Workload::Arith, p.seed);
    for i in 0..p.vars {
        g.leaf(&format!("x{}", i));
    }
    let consts: &[&str] = if p.small { &["#3"] } else { &["#3", "#5", "#7"] };
    for c in consts {
        g.leaf(c);
    }
    // Count operator nodes only, so small cases are not all leaves.
    let leaves = g.input.len();
    while g.input.len() < leaves + p.nodes {
        step(&mut g);
    }
    g.finish("+")
}

fn step(g: &mut PairGen) {
    let t = g.rng.below(20);
    let a = g.pick();
    let pair = match t {
        // Plain operators keep the term growing.
        0..=4 => {
            let b = g.pick();
            let op = if t % 2 == 0 { "+" } else { "*" };
            Pair { p: g.p(op, &[a.p, b.p]), o: g.o(op, &[a.o, b.o]) }
        }
        5 | 6 => {
            let b = g.pick();
            Pair { p: g.p("+", &[a.p, b.p]), o: g.o("+", &[b.o, a.o]) }
        }
        7 => {
            let b = g.pick();
            Pair { p: g.p("*", &[a.p, b.p]), o: g.o("*", &[b.o, a.o]) }
        }
        // a*(b+c) planted, a*b + a*c in the input.
        8..=10 => {
            let (b, c) = (g.pick(), g.pick());
            let s = g.p("+", &[b.p, c.p]);
            let pp = g.p("*", &[a.p, s]);
            let ab = g.o("*", &[a.o, b.o]);
            let ac = g.o("*", &[a.o, c.o]);
            Pair { p: pp, o: g.o("+", &[ab, ac]) }
        }
        11 => {
            let one = g.p("#1", &[]);
            let two = g.o("#2", &[]);
            Pair { p: g.p("shl", &[a.p, one]), o: g.o("*", &[a.o, two]) }
        }
        12 => {
            let one = g.p("#1", &[]);
            Pair { p: g.p("shl", &[a.p, one]), o: g.o("+", &[a.o, a.o]) }
        }
        // Identities that should vanish.
        13 => {
            let z = g.o("#0", &[]);
            Pair { p: a.p, o: g.o("+", &[a.o, z]) }
        }
        14 => {
            let one = g.o("#1", &[]);
            Pair { p: a.p, o: g.o("*", &[a.o, one]) }
        }
        15 => {
            let n = g.o("neg", &[a.o]);
            Pair { p: a.p, o: g.o("neg", &[n]) }
        }
        16 => {
            let r = g.pick();
            let z = g.o("-", &[r.o, r.o]);
            Pair { p: a.p, o: g.o("+", &[a.o, z]) }
        }
        17 => {
            let b = g.pick();
            let nb = g.o("neg", &[b.o]);
            Pair { p: g.p("-", &[a.p, b.p]), o: g.o("+", &[a.o, nb]) }
        }
        18 => {
            let b = g.pick();
            let m = g.p("*", &[a.p, b.p]);
            let na = g.o("neg", &[a.o]);
            Pair { p: g.p("neg", &[m]), o: g.o("*", &[na, b.o]) }
        }
        _ => {
            let b = g.pick();
            Pair { p: g.p("-", &[a.p, b.p]), o: g.o("-", &[a.o, b.o]) }
        }
    };
    g.push(pair);
}
