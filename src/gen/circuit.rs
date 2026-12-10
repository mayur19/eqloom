//! Logic-circuit workload: gate networks obfuscated with inversions,
//! expanded multiplexers and exclusive-ors, absorption and distribution.

use super::{GenParams, Pair, PairGen};
use crate::dag::Dag;
use crate::workload::Workload;

pub fn generate(p: &GenParams) -> (Dag, Dag) {
    let mut g = PairGen::new(Workload::Circuit, p.seed);
    for i in 0..p.vars {
        g.leaf(&format!("i{}", i));
    }
    // Count operator nodes only, so small cases are not all leaves.
    let leaves = g.input.len();
    while g.input.len() < leaves + p.nodes {
        step(&mut g);
    }
    g.finish("xor")
}

fn step(g: &mut PairGen) {
    let t = g.rng.below(18);
    let a = g.pick();
    let pair = match t {
        0..=4 => {
            let b = g.pick();
            let op = ["and", "or", "xor", "and", "or"][t as usize];
            Pair { p: g.p(op, &[a.p, b.p]), o: g.o(op, &[a.o, b.o]) }
        }
        5 => Pair { p: g.p("not", &[a.p]), o: g.o("not", &[a.o]) },
        // and(a,b) planted, not(or(not a, not b)) in the input.
        6 | 7 => {
            let b = g.pick();
            let (na, nb) = (g.o("not", &[a.o]), g.o("not", &[b.o]));
            let inner = if t == 6 { g.o("or", &[na, nb]) } else { g.o("and", &[na, nb]) };
            let op = if t == 6 { "and" } else { "or" };
            Pair { p: g.p(op, &[a.p, b.p]), o: g.o("not", &[inner]) }
        }
        8 => {
            let n = g.o("not", &[a.o]);
            Pair { p: a.p, o: g.o("not", &[n]) }
        }
        // Absorption: a and (a or r) is just a.
        9 => {
            let r = g.pick();
            let or = g.o("or", &[a.o, r.o]);
            Pair { p: a.p, o: g.o("and", &[a.o, or]) }
        }
        10 | 11 => {
            let (x, y) = (g.pick(), g.pick());
            let pp = g.p("mux", &[a.p, x.p, y.p]);
            let l = g.o("and", &[a.o, x.o]);
            let ns = g.o("not", &[a.o]);
            let r = g.o("and", &[ns, y.o]);
            Pair { p: pp, o: g.o("or", &[l, r]) }
        }
        12 | 13 => {
            let b = g.pick();
            let pp = g.p("xor", &[a.p, b.p]);
            let (na, nb) = (g.o("not", &[a.o]), g.o("not", &[b.o]));
            let l = g.o("and", &[a.o, nb]);
            let r = g.o("and", &[na, b.o]);
            Pair { p: pp, o: g.o("or", &[l, r]) }
        }
        14 | 15 => {
            let (b, c) = (g.pick(), g.pick());
            let s = g.p("or", &[b.p, c.p]);
            let pp = g.p("and", &[a.p, s]);
            let ab = g.o("and", &[a.o, b.o]);
            let ac = g.o("and", &[a.o, c.o]);
            Pair { p: pp, o: g.o("or", &[ab, ac]) }
        }
        16 => {
            let z = g.o("#0", &[]);
            Pair { p: a.p, o: g.o("xor", &[a.o, z]) }
        }
        _ => {
            let b = g.pick();
            Pair { p: g.p("and", &[a.p, b.p]), o: g.o("and", &[b.o, a.o]) }
        }
    };
    g.push(pair);
}
