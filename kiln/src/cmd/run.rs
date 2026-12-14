//! `kiln run [step]` — judge a step's spec tests.
//!
//! The fast path of the whole course (plan §6.1): one command, one answer, under a minute of
//! wall clock. Getting there takes three steps, in this order:
//!
//! 1. the step's content has to exist at all (otherwise: exit 3, "not authored yet");
//! 2. the spec files are synced and the scaffold applied, both idempotently (authoring.md §5);
//! 3. the spec files have to *still be* the ones the course shipped — a judgement made against an
//!    edited spec would be worthless, so the run refuses instead of guessing (plan §3 D2).
//!
//! When a step has no spec or no project yet, this says so and exits 3 — "you still have work to
//! do" and "this step is not written yet" must not look the same.

use crate::cmd::Session;
use crate::error::Result;
use crate::i18n::{fallback_notice, resolve_step_doc};
use crate::info::Step;
use crate::judge::Output;
use crate::project;

/// Run the spec tests of one step.
pub fn run(session: &mut Session, reference: Option<&str>) -> Result<u8> {
    let step = super::resolve_step(session, reference)?;
    let id = step.qualified_id();
    judge(session, &id, true)
}

/// The body of `run`, shared with `watch`.
///
/// `announce` controls the header: a watcher prints it once and judges many times, and a header
/// between every turn is scrollback nobody reads. The judgement itself lives in [`crate::judge`],
/// which the TUI calls too; this wrapper prints its lines as they are produced, so the child's
/// own output still streams between the command line and the summary.
pub(crate) fn judge(session: &mut Session, reference: &str, announce: bool) -> Result<u8> {
    let step = super::resolve_step(session, Some(reference))?;
    if announce {
        print_step_header(session, &step)?;
    }
    let verdict = crate::judge::spec(session, &step, Output::Stream, &mut |line| {
        println!("{line}")
    })?;
    Ok(verdict.code)
}

/// Print what the runner put in place before judging, when it had to put anything there.
pub fn print_preparation(prepared: &project::Outcome) {
    if prepared.is_empty() {
        return;
    }
    for line in prepared.lines() {
        println!("  {line}");
    }
    for note in &prepared.notes {
        println!("  note: {note}");
    }
}

/// Print the step header, including where its body is (and whether it is translated).
pub fn print_step_header(session: &Session, step: &Step) -> Result<()> {
    println!(
        "{} — {}",
        step.qualified_id(),
        crate::i18n::step_title(
            &session.course().dir(),
            step,
            session.locale(),
            session.source()
        )
    );
    println!(
        "  kind: {} · origin: {} · {}",
        step.kind, step.origin, step.time_hint
    );

    let doc = resolve_step_doc(
        &session.course().dir(),
        &step.entry,
        session.locale(),
        session.source(),
    )?;
    let relative = doc
        .path()
        .strip_prefix(session.course().root())
        .unwrap_or_else(|_| doc.path());
    match doc.locale() {
        Some(locale) => println!("  body: {} ({locale})", relative.display()),
        None => println!("  body: not authored yet ({})", relative.display()),
    }
    if let Some(notice) = fallback_notice(
        &step.qualified_id(),
        session.locale(),
        &doc,
        session.source(),
    ) {
        println!("  {notice}");
    }
    Ok(())
}
