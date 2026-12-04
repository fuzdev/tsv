// The whole crate lives here, so `main.rs` is a shim over `cli` and every module —
// `audit` and `cli` included — is reachable by
// the integration tests in `tests/` and documented by `cargo doc`.
pub mod audit;
pub mod cli;
pub mod compile_fixtures;
pub mod depth_shapes;
pub mod diff;
pub mod fixtures;
pub mod format_source;
pub mod imports_fixtures;
pub mod json;
pub mod oracle_dialect;
pub mod render_browser;
pub mod render_normalize;
pub mod sidecar;
pub mod strip_fixtures;
pub mod tape;
pub mod test262;
pub mod transcoder;
pub mod tsc_conformance;
