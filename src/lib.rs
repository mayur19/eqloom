//! Eqloom: an equality-saturation rewrite engine.
//!
//! The pipeline is: read a term DAG, load it into an e-graph (a compact
//! structure holding many equivalent expressions at once), apply rewrite
//! rules until nothing new appears or a limit is hit, then pick the
//! cheapest expression the e-graph now represents.
//!
//! What works today: the term and DAG formats, the rule language, the
//! seeded workload generators, semantic evaluation, the slow exhaustive
//! reference search, union-find and the add/union half of the e-graph.
//! Matching, rebuilding, scheduling and every extractor are stubs that
//! return [`notimpl::NotImplemented`] carrying a task ID from
//! `docs/TASKS.md`.

pub mod cli;
pub mod dag;
pub mod egraph;
pub mod eval;
pub mod extract;
pub mod gen;
pub mod json;
pub mod notimpl;
pub mod pipeline;
pub mod reference;
pub mod rng;
pub mod rules;
pub mod saturate;
pub mod suite;
pub mod tree;
pub mod workload;

pub use notimpl::NotImplemented;
pub use workload::Workload;
