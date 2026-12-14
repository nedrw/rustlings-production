//! Actions on one step, as data — the shared core behind the CLI and the TUI.
//!
//! `kiln run`, `kiln check`, `kiln watch`, `kiln solution`, `kiln reset` and `kiln hint` each have a
//! command-line wrapper that prints a step header and a report. What they *do* — check the content
//! is there, put the scaffold in place, refuse an edited spec, run the tests, record the result in
//! the learner's state, count the gates — lives here once and returns a [`Verdict`]. The terminal
//! interface (`kiln tui`) calls the same functions, so the two surfaces cannot disagree about what
//! a step's state means or what an action did.
//!
//! Nothing in this module prints: lines go to a `sink` (the spec run does, so `kiln run` can still
//! stream a build while it happens) and into the returned verdict (so a caller can show or inspect
//! them afterwards).

use crate::cmd::Session;
use crate::error::{EXIT_ERROR, EXIT_FAILED, EXIT_NOT_AUTHORED, EXIT_OK, KilnError, Result};
use crate::gates::{GateResult, Outcome, Tier, all_must_passed};
use crate::info::Step;
use crate::process;
use crate::project;
use crate::spec;
use crate::state::StepStatus;

/// Whether a spec run streams its child's output to the caller or captures it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// Let the child write straight to the terminal, in the order it wrote it (`kiln run`, `watch`).
    Stream,
    /// Capture stdout and stderr into the verdict, for a caller with its own screen (the TUI).
    Capture,
}

/// What one action on a step produced.
///
/// `lines` is the whole report, in order, with no step header and no terminal styling. The header
/// (`kiln run`'s title block) belongs to whoever asked for the action: the CLI prints it, the TUI
/// puts it in its own pane.
#[derive(Debug, Clone)]
pub struct Verdict {
    /// Process exit code the caller should return: one of the `EXIT_*` constants.
    pub code: u8,
    /// Report lines in order: preparation, drift, child output, summary.
    pub lines: Vec<String>,
    /// Gate results when the action judged gates; empty for the other actions.
    pub gates: Vec<GateResult>,
}

impl Verdict {
    /// `true` when the action passed (exit code [`EXIT_OK`]).
    #[must_use]
    pub fn passed(&self) -> bool {
        self.code == EXIT_OK
    }

    fn plain(code: u8, lines: Vec<String>) -> Self {
        Self {
            code,
            lines,
            gates: Vec::new(),
        }
    }
}

/// Emit one report line to the sink and keep it for the verdict.
fn emit(lines: &mut Vec<String>, sink: &mut dyn FnMut(&str), line: impl Into<String>) {
    let line = line.into();
    sink(&line);
    lines.push(line);
}

/// The lines `project::prepare` produced, in the shape both surfaces show them.
fn preparation_lines(prepared: &project::Outcome) -> Vec<String> {
    let mut lines: Vec<String> = prepared
        .lines()
        .into_iter()
        .map(|line| format!("  {line}"))
        .collect();
    lines.extend(prepared.notes.iter().map(|note| format!("  note: {note}")));
    lines
}

/// The report for a step whose content is not authored yet.
fn not_authored_lines(missing: &[String], summary: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    lines.extend(missing.iter().map(|line| format!("  {line}")));
    lines.push(String::new());
    lines.push(summary.to_owned());
    lines
}

/// Append a captured command's output to the report, stdout before stderr.
fn append_output(lines: &mut Vec<String>, ran: &process::Ran) {
    for stream in [&ran.stdout, &ran.stderr] {
        let text = stream.trim_end();
        if !text.is_empty() {
            lines.extend(text.lines().map(str::to_owned));
        }
    }
}

/// Run one step's spec tests, applying its scaffold first, and record the result.
///
/// This is the body of `kiln run` (and the turn `kiln watch` repeats): content check, preparation,
/// the edited-spec refusal, the run, the state record, and the summary. `sink` receives every report
/// line as it is produced — with [`Output::Stream`] the child's own output lands between the
/// command line and the summary, because it goes straight to the terminal.
pub fn spec(
    session: &mut Session,
    step: &Step,
    output: Output,
    sink: &mut dyn FnMut(&str),
) -> Result<Verdict> {
    let track = session.course().track(&step.track)?;
    let project_label = track.project.clone();
    let project_dir = track.project_dir(session.course().root());
    let missing = project::missing_content(session.course(), track, step);
    if !missing.is_empty() {
        let lines = not_authored_lines(
            &missing,
            "nothing to judge: this step's content is not authored yet (metadata is in place).",
        );
        for line in &lines {
            sink(line);
        }
        return Ok(Verdict::plain(EXIT_NOT_AUTHORED, lines));
    }

    let Some(run) = &step.run else {
        return Err(KilnError::Invalid(format!(
            "{} declares no `run.cmd`, so its spec tests cannot be started",
            step.qualified_id()
        )));
    };

    let mut lines = Vec::new();
    emit(&mut lines, sink, "");
    for line in preparation_lines(&project::prepare(session.course(), track, step)?) {
        emit(&mut lines, sink, line);
    }

    // Refuse to judge against a spec the project's author changed: the result would say something
    // about that file, not about the step.
    let drift = spec::check_learner(session.course().root(), track, step, &project_dir)?;
    let id = step.qualified_id();
    if !drift.is_clean() {
        emit(&mut lines, sink, "");
        for problem in &drift.problems {
            emit(&mut lines, sink, format!("✗ {problem}"));
        }
        session.state_mut().record_spec_modified(&id, true);
        session.save_state()?;
        emit(&mut lines, sink, "");
        emit(
            &mut lines,
            sink,
            "nothing was judged: a judgement against an edited spec is not a judgement.",
        );
        return Ok(Verdict::plain(EXIT_ERROR, lines));
    }
    session.state_mut().record_spec_modified(&id, false);

    let deadline = step.deadline(session.timeout());
    emit(&mut lines, sink, "");
    emit(
        &mut lines,
        sink,
        format!(
            "> {}  (in {}, deadline {:?})",
            run.cmd, project_label, deadline
        ),
    );
    let ran = match output {
        Output::Stream => process::run_streamed_line(&run.cmd, &project_dir, deadline)?,
        Output::Capture => process::run_line(&run.cmd, &project_dir, deadline)?,
    };
    for line in captured_output_lines(&ran) {
        emit(&mut lines, sink, line);
    }

    let passed = ran.success();
    session.state_mut().record_spec(&id, passed);
    // Spec and gates both green: the step is done, and its capabilities are proven. `check` writes
    // the same record when it is the one that completes the step; the rule lives in the state so
    // both paths agree on when "done" happened.
    if session.state().status(&id) == StepStatus::Done {
        let teaches = step.teaches.clone();
        session.state_mut().record_step_capabilities(&teaches, &id);
    }
    session.save_state()?;

    emit(&mut lines, sink, "");
    if passed {
        emit(
            &mut lines,
            sink,
            format!("✓ {id} spec tests pass — now run `kiln check {id}` for the gates"),
        );
        Ok(Verdict::plain(EXIT_OK, lines))
    } else {
        emit(
            &mut lines,
            sink,
            format!(
                "✗ {id} spec tests failed — `kiln hint {id}` for a nudge, `kiln solution {id}` to \
                 compare"
            ),
        );
        Ok(Verdict::plain(EXIT_FAILED, lines))
    }
}

/// The captured output of a spec run, as report lines.
///
/// In streamed mode the child wrote to the terminal itself and `Ran` carries nothing except a
/// timeout note — printing that note is the caller's job because nobody else can.
fn captured_output_lines(ran: &process::Ran) -> Vec<String> {
    let mut lines = Vec::new();
    append_output(&mut lines, ran);
    lines
}

/// Run one step's production gates, applying its scaffold first, and record the result.
pub fn gates(session: &mut Session, step: &Step, run_slow: bool) -> Result<Verdict> {
    let track = session.course().track(&step.track)?;
    let project_dir = track.project_dir(session.course().root());
    let missing = project::missing_content(session.course(), track, step);
    if !missing.is_empty() {
        return Ok(Verdict::plain(
            EXIT_NOT_AUTHORED,
            not_authored_lines(
                &missing,
                "nothing to judge: no gate can run without the step's content.",
            ),
        ));
    }

    let mut lines = vec![String::new()];
    lines.extend(preparation_lines(&project::prepare(
        session.course(),
        track,
        step,
    )?));
    lines.push(String::new());

    let results = session.gates(step, run_slow)?;
    lines.extend(results.iter().map(GateResult::line));

    let passed = all_must_passed(&results);
    // Every count is over the gates that *ran*: with `--slow` the slow ones ran and belong in the
    // fraction, and without it a skipped gate is not "not implemented" — it is skipped, which is a
    // different sentence and a different number (a slow run and a typo in a gate name must not look
    // alike in the summary a learner reads).
    let must_ran = results
        .iter()
        .filter(|gate| gate.spec.tier == Tier::Must && gate.outcome != Outcome::Pending)
        .count();
    let must_passed = results
        .iter()
        .filter(|gate| gate.spec.tier == Tier::Must && gate.outcome == Outcome::Passed)
        .count();
    let blocking = results.iter().filter(|gate| gate.breaks_the_step()).count();
    let should_ran = results
        .iter()
        .filter(|gate| gate.spec.tier == Tier::Should && gate.outcome != Outcome::Pending)
        .count();
    let skipped = results
        .iter()
        .filter(|gate| gate.outcome == Outcome::Pending && gate.spec.slow)
        .count();
    let unknown = results
        .iter()
        .filter(|gate| gate.outcome == Outcome::Pending && !gate.spec.slow)
        .count();

    // `check` looks at the spec files too (the `spec-integrity` gate), so the honesty marker is
    // refreshed here as well: it is a fact about this tree, not a historical note (plan §3 D2).
    let drift = spec::check_learner(session.course().root(), track, step, &project_dir)?;
    let id = step.qualified_id();
    session
        .state_mut()
        .record_spec_modified(&id, !drift.is_clean());
    session.state_mut().record_gates(&id, passed);
    // The learner's capability record is written the moment a step is *done* — spec tests and must
    // gates both green — because that is the moment the capability is actually established.
    // `kiln review --due` reads the timestamps this writes.
    if session.state().status(&id) == StepStatus::Done {
        let teaches = step.teaches.clone();
        session.state_mut().record_step_capabilities(&teaches, &id);
    }
    session.save_state()?;

    lines.push(String::new());
    lines.push(format!(
        "{must_passed}/{must_ran} must gate(s) passed · {should_ran} should gate(s) run · {skipped} \
         slow gate(s) skipped · {unknown} catalogue gate(s) not implemented yet"
    ));
    let code = if passed {
        lines.push(format!(
            "✓ every must gate passed for {id} — `kiln list` shows what is next"
        ));
        EXIT_OK
    } else {
        lines.push(format!(
            "✗ {blocking} must gate(s) did not pass for {id} — `kiln hint {id}` points at what to fix"
        ));
        EXIT_FAILED
    };
    Ok(Verdict {
        code,
        lines,
        gates: results,
    })
}

/// Apply one step's reference solution and record that it was applied.
pub fn apply_solution(session: &mut Session, step: &Step) -> Result<Verdict> {
    let id = step.qualified_id();
    if step.solution.is_none() {
        return Err(KilnError::NotAuthored {
            what: format!("the reference solution of {id}"),
        });
    }

    let track = session.course().track(&step.track)?;
    let project_dir = track.project_dir(session.course().root());
    if !project_dir.is_dir() {
        return Ok(Verdict::plain(
            EXIT_NOT_AUTHORED,
            vec![
                String::new(),
                format!(
                    "  {} does not exist yet — apply the step's scaffold first (`kiln run {id}`)",
                    track.project
                ),
            ],
        ));
    }

    let mut lines = vec![String::new()];
    lines.extend(preparation_lines(&project::prepare(
        session.course(),
        track,
        step,
    )?));
    let outcome = project::apply_solution(session.course(), track, step)?;

    lines.push(String::new());
    lines.extend(outcome.lines().into_iter().map(|line| format!("  {line}")));
    session.state_mut().record_solution_applied(&id, true);
    session.save_state()?;

    lines.push(String::new());
    lines.push(format!(
        "applied the reference solution of {id} — this is not your own work, and the record says so"
    ));
    lines.push(format!(
        "`kiln run {id}` now shows what the course's implementation does"
    ));
    Ok(Verdict::plain(EXIT_OK, lines))
}

/// Take one step's scaffold back out, keeping the learner's own files, and forget its progress.
pub fn reset(session: &mut Session, step: &Step) -> Result<Verdict> {
    let track = session.course().track(&step.track)?;
    let project_dir = track.project_dir(session.course().root());
    let id = step.qualified_id();
    if !project_dir.is_dir() {
        return Ok(Verdict::plain(
            EXIT_NOT_AUTHORED,
            vec![
                String::new(),
                format!(
                    "  {} does not exist yet — there is nothing to reset",
                    track.project
                ),
            ],
        ));
    }

    let outcome = project::reset_scaffold(session.course(), track, step)?;
    let mut lines = vec![String::new()];
    if outcome.changes.is_empty() && outcome.notes.is_empty() {
        lines
            .push("nothing to revert: the scaffold of this step is not in the project.".to_owned());
    }
    lines.extend(outcome.lines().iter().map(|line| format!("  {line}")));
    lines.extend(outcome.notes.iter().map(|note| format!("  note: {note}")));

    session.state_mut().forget_progress(&id);
    session.save_state()?;

    lines.push(String::new());
    lines.push(format!(
        "forgot what was recorded for {id} — `kiln run {id}` puts the scaffold back"
    ));
    let state = crate::state::State::path(session.course().root());
    let state = state
        .strip_prefix(session.course().root())
        .unwrap_or(&state);
    lines.push(format!(
        "(the honesty markers in {} are kept: they are the record of what happened)",
        state.display()
    ));
    Ok(Verdict::plain(EXIT_OK, lines))
}

/// One step's hint and the two commands that act on it.
pub fn hint(step: &Step) -> Verdict {
    let Some(hint) = &step.hint else {
        return Verdict::plain(
            EXIT_NOT_AUTHORED,
            vec![
                String::new(),
                "  this step has no hint yet — its content is not authored.".to_owned(),
            ],
        );
    };
    let id = step.qualified_id();
    Verdict::plain(
        EXIT_OK,
        vec![
            String::new(),
            format!("hint: {hint}"),
            String::new(),
            "next:".to_owned(),
            format!("  kiln run  {id}"),
            format!("  kiln check {id}"),
        ],
    )
}
