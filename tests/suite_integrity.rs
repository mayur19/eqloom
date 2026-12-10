//! The committed small suite must parse, have the advertised size, and
//! re-derive its stored optima. Engine results are not checked here; that
//! is `eqloom-check small`.

use eqloom::reference::{optimum, RefConfig};
use eqloom::rules::RuleSet;
use eqloom::suite::{load_small, SMALL_SUITE_PATH};
use eqloom::Workload;

#[test]
fn small_suite_shape() {
    let cases = load_small(SMALL_SUITE_PATH).expect("small suite loads");
    assert_eq!(cases.len(), 1500);
    for w in Workload::ALL {
        assert_eq!(cases.iter().filter(|c| c.workload == w).count(), 500, "{}", w.name());
    }
    let mut ids: Vec<&str> = cases.iter().map(|c| c.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), cases.len(), "duplicate case ids");
    for c in &cases {
        assert!(c.input.size() < c.max_size, "{}", c.id);
        assert!(c.ref_cost <= c.input.dag_cost(c.workload).unwrap(), "{}", c.id);
    }
}

#[test]
fn stored_optima_reproduce() {
    let cases = load_small(SMALL_SUITE_PATH).expect("small suite loads");
    for w in Workload::ALL {
        let rules = RuleSet::load(w, w.rules_file()).unwrap();
        for c in cases.iter().filter(|c| c.workload == w).take(5) {
            let r = optimum(&c.input, &rules.rules, w, RefConfig { max_size: c.max_size, max_states: 20_000 }).unwrap();
            assert!(r.complete, "{}", c.id);
            assert_eq!(r.cost, c.ref_cost, "{}", c.id);
        }
    }
}
