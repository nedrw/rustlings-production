//! `kiln reset [step]` — take a step's scaffold back out.
//!
//! Reset is not "delete my work": it removes what the *course* put there — an inserted line, a file
//! nobody touched — and keeps everything the learner wrote, saying which files it kept and why. The
//! usual sequence is `kiln reset <step>` and then `kiln run <step>`, which puts the scaffold back.
//!
//! The step's recorded *progress* is forgotten with it, because the learner is about to earn it
//! again; the honesty markers stay, because those are the record of what actually happened (plan
//! §3 D2).

use crate::cmd::Session;
use crate::error::Result;

/// Revert the step's scaffold, keeping the learner's own files.
pub fn run(session: &mut Session, reference: Option<&str>) -> Result<u8> {
    let step = super::resolve_step(session, reference)?;
    super::run::print_step_header(session, &step)?;

    let verdict = crate::judge::reset(session, &step)?;
    for line in &verdict.lines {
        println!("{line}");
    }
    Ok(verdict.code)
}
