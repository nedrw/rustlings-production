//! `kiln hint [step]` — one nudge, and where to read the rest.
//!
//! A hint is one line in `track.toml` (authoring.md §2: step metadata lives in one place). It
//! points at the shape of the solution without writing it, and it always comes with the commands
//! that judge the step, because a hint you cannot act on is a riddle.

use crate::cmd::Session;
use crate::error::Result;

/// Print the step's hint.
pub fn run(session: &Session, reference: Option<&str>) -> Result<u8> {
    let step = super::resolve_step(session, reference)?;
    super::run::print_step_header(session, &step)?;

    let verdict = crate::judge::hint(&step);
    for line in &verdict.lines {
        println!("{line}");
    }
    Ok(verdict.code)
}
