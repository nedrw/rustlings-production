//! `kiln solution [step]` — apply the reference implementation, and record that you did.
//!
//! Self-study courses cannot prevent this, and pretending otherwise is dishonest; what they *can* do
//! is leave a trace (plan §3 D2). So the patch is applied on top of the scaffold state, the
//! step's honesty marker is written to `.kiln/state.toml`, and `kiln list` and `kiln verify` both
//! show it from then on.

use crate::cmd::Session;
use crate::error::Result;

/// Apply the step's reference solution.
pub fn run(session: &mut Session, reference: Option<&str>) -> Result<u8> {
    let step = super::resolve_step(session, reference)?;
    super::run::print_step_header(session, &step)?;

    let verdict = crate::judge::apply_solution(session, &step)?;
    for line in &verdict.lines {
        println!("{line}");
    }
    Ok(verdict.code)
}
