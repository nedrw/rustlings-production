//! `kiln check [step]` — run a step's production gates, without its spec tests.
//!
//! `run` answers "does the step work?", `check` answers "would this pass review?" (plan §3 D3).
//! Gates that are catalogued but not implemented, or that a later milestone brings, are reported
//! as pending — never as passes — and only `must` gates can stop the step.
//!
//! `--slow` asks for the slow gates too (`mutants`, `coverage`, `bench-budget`, `conformance` …),
//! which is the same set `verify --slow` and `selftest` run. Without it they are skipped with a
//! line that says so: the fast path is what a learner runs between edits, and a slow gate would
//! cost minutes (handoff M2 §1.3).

use crate::cmd::Session;
use crate::error::Result;

/// Run the gates of one step.
pub fn run(session: &mut Session, reference: Option<&str>, run_slow: bool) -> Result<u8> {
    let step = super::resolve_step(session, reference)?;
    super::run::print_step_header(session, &step)?;

    let verdict = crate::judge::gates(session, &step, run_slow)?;
    for line in &verdict.lines {
        println!("{line}");
    }
    Ok(verdict.code)
}
