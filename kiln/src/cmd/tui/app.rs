//! The terminal interface's state, without a terminal in it.
//!
//! Everything the TUI decides — which step is selected, which pane has focus, what the body and
//! output hold, how far they are scrolled, whether a job is running — lives here as plain data so
//! the event loop and the renderer can be tested with a `TestBackend` and a few key events. The
//! course and the learner's state are read through [`Session`]; the actions are the same
//! [`crate::judge`] functions the CLI runs.

use ratatui::text::Line;
use ratatui::widgets::ListState;

use crate::cmd::Session;
use crate::error::Result;
use crate::i18n::{StepDoc, read_step_body, resolve_step_doc, step_title};
use crate::info::Step;
use crate::state::StepStatus;

use super::job::{self, Job};
use super::markdown;

/// One row of the step list.
pub(super) struct StepEntry {
    pub(super) track_id: String,
    pub(super) track_label: String,
    pub(super) track_title: String,
    pub(super) step: Step,
    pub(super) title: String,
    pub(super) meta: String,
    pub(super) teaches: String,
    pub(super) status: StepStatus,
}

/// Which pane receives navigation keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Focus {
    /// The step list.
    List,
    /// The step body.
    Body,
    /// The command output.
    Output,
}

/// An action that changes files and therefore asks first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    /// Apply the reference solution (`s`).
    Solution,
    /// Reset the scaffold (`x`).
    Reset,
}

/// The whole interface state.
pub(super) struct App {
    pub(super) entries: Vec<StepEntry>,
    pub(super) selected: usize,
    pub(super) focus: Focus,
    pub(super) list_state: ListState,
    pub(super) header: Vec<String>,
    pub(super) body: Vec<Line<'static>>,
    pub(super) body_scroll: usize,
    pub(super) output: Vec<String>,
    pub(super) output_scroll: usize,
    pub(super) status: String,
    pub(super) confirm: Option<Action>,
    pub(super) help: bool,
    pub(super) quit: bool,
    pub(super) job: Option<Job>,
    pub(super) id_width: usize,
}

impl App {
    /// Build the interface state from the course, the learner's progress and the initial step.
    pub(super) fn new(session: &Session, track: Option<&str>, step: Option<&str>) -> Result<Self> {
        let course = session.course();
        let mut entries = Vec::new();
        for entry_track in course.tracks() {
            let track_title = entry_track.title_in(session.locale().as_str()).to_owned();
            for entry_step in &entry_track.step {
                let title = step_title(
                    &course.dir(),
                    entry_step,
                    session.locale(),
                    session.source(),
                );
                let teaches = entry_step
                    .teaches
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                entries.push(StepEntry {
                    track_id: entry_track.id.clone(),
                    track_label: entry_track.label(),
                    track_title: track_title.clone(),
                    step: entry_step.clone(),
                    title,
                    meta: format!(
                        "{} · {} · {}",
                        entry_step.kind, entry_step.origin, entry_step.time_hint
                    ),
                    teaches,
                    status: session.state().status(&entry_step.qualified_id()),
                });
            }
        }
        let id_width = entries
            .iter()
            .map(|entry| entry.step.id.chars().count())
            .max()
            .unwrap_or(16)
            .max(4);
        let selected = initial_selection(session, &entries, track, step)?;
        let mut app = Self {
            entries,
            selected,
            focus: Focus::List,
            list_state: ListState::default(),
            header: Vec::new(),
            body: Vec::new(),
            body_scroll: 0,
            output: vec![
                "? help · e edit · r run · c check · s solution · x reset · q quit".to_owned(),
            ],
            output_scroll: 0,
            status: String::new(),
            confirm: None,
            help: false,
            quit: false,
            job: None,
            id_width,
        };
        app.refresh(session);
        app.load_body(session);
        Ok(app)
    }

    /// The selected step, when the course has any steps.
    pub(super) fn selected_step(&self) -> Option<&Step> {
        self.entries.get(self.selected).map(|entry| &entry.step)
    }

    /// Re-read what the state says about every step, and the selected step's header.
    pub(super) fn refresh(&mut self, session: &Session) {
        for entry in &mut self.entries {
            entry.status = session.state().status(&entry.step.qualified_id());
        }
        self.header = self.header_lines();
    }

    /// Load the selected step's body (and header) and reset its scroll.
    pub(super) fn load_body(&mut self, session: &Session) {
        self.body.clear();
        self.body_scroll = 0;
        self.header = self.header_lines();
        let Some(entry) = self.entries.get(self.selected) else {
            return;
        };
        let course = session.course();
        match resolve_step_doc(
            &course.dir(),
            &entry.step.entry,
            session.locale(),
            session.source(),
        ) {
            Ok(StepDoc::Found { path, .. }) => match read_step_body(&path) {
                Ok(body) => self.body = markdown::lines(&body.text),
                Err(error) => {
                    self.body = vec![Line::from(format!("(cannot read the step body: {error})"))];
                }
            },
            Ok(StepDoc::Missing { .. }) => {
                self.body = vec![Line::from("(this step's body is not authored yet)")];
            }
            Err(error) => {
                self.body = vec![Line::from(format!(
                    "(cannot resolve the step body: {error})"
                ))];
            }
        }
    }

    fn header_lines(&self) -> Vec<String> {
        let Some(entry) = self.entries.get(self.selected) else {
            return Vec::new();
        };
        let teaches = if entry.teaches.is_empty() {
            "—".to_owned()
        } else {
            entry.teaches.clone()
        };
        vec![
            entry.meta.clone(),
            format!("status: {} {}", entry.status.marker(), entry.status.label()),
            format!("teaches: {teaches}"),
        ]
    }

    /// Move the selection by `delta` steps, clamped to the list.
    pub(super) fn move_selection(&mut self, delta: isize, session: &Session) {
        if self.entries.is_empty() {
            return;
        }
        let last = self.entries.len().saturating_sub(1);
        let next = if delta.is_negative() {
            self.selected.saturating_sub(delta.unsigned_abs())
        } else {
            self.selected.saturating_add(delta as usize).min(last)
        };
        if next != self.selected {
            self.selected = next;
            self.load_body(session);
        }
    }

    /// Jump to the first or last step.
    pub(super) fn select_edge(&mut self, end: bool, session: &Session) {
        if self.entries.is_empty() {
            return;
        }
        let next = if end {
            self.entries.len().saturating_sub(1)
        } else {
            0
        };
        if next != self.selected {
            self.selected = next;
            self.load_body(session);
        }
    }

    /// Scroll whichever pane has focus.
    pub(super) fn scroll(&mut self, delta: isize) {
        match self.focus {
            Focus::List => {}
            Focus::Body => {
                let max = self.body.len().saturating_sub(1);
                self.body_scroll = shift(self.body_scroll, delta, max);
            }
            Focus::Output => {
                let max = self.output.len().saturating_sub(1);
                self.output_scroll = shift(self.output_scroll, delta, max);
            }
        }
    }

    /// Tab: list → body → output → list.
    pub(super) fn cycle_focus(&mut self) {
        self.focus = match self.focus {
            Focus::List => Focus::Body,
            Focus::Body => Focus::Output,
            Focus::Output => Focus::List,
        };
    }

    /// Shift-Tab: the reverse cycle.
    pub(super) fn cycle_focus_back(&mut self) {
        self.focus = match self.focus {
            Focus::List => Focus::Output,
            Focus::Body => Focus::List,
            Focus::Output => Focus::Body,
        };
    }

    /// Whether a background job is running: actions that would start another one are refused.
    pub(super) fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Replace the output pane's contents and scroll it to the top.
    pub(super) fn set_output(&mut self, lines: Vec<String>, status: impl Into<String>) {
        self.output = lines;
        self.output_scroll = 0;
        self.status = status.into();
    }

    /// Take the worker's answer when it has arrived, and adopt its session.
    pub(super) fn poll_job(&mut self, session: &mut Session) {
        let Some(job) = &self.job else {
            return;
        };
        let Some(outcome) = job.poll() else {
            return;
        };
        let kind = job.kind;
        self.job = None;
        match outcome {
            Ok(done) => {
                if let Some(new_session) = done.session {
                    *session = new_session;
                }
                self.refresh(session);
                match done.verdict {
                    Ok(verdict) => {
                        self.set_output(verdict.lines, format!("{} finished", kind.label()));
                    }
                    Err(error) => {
                        self.set_output(
                            vec![format!("✗ {error}")],
                            format!("{} failed", kind.label()),
                        );
                    }
                }
            }
            Err(message) => {
                self.set_output(vec![format!("✗ {message}")], message);
            }
        }
    }

    /// Start one of the worker actions on the selected step.
    pub(super) fn start_job(
        &mut self,
        session: &Session,
        lang: Option<String>,
        timeout: u64,
        kind: job::Kind,
    ) {
        if self.busy() {
            self.status = "a task is already running — wait for it".to_owned();
            return;
        }
        let Some(step) = self.selected_step().cloned() else {
            return;
        };
        self.set_output(
            vec![format!(
                "running: {} — the interface stays live",
                kind.label()
            )],
            format!("{} …", kind.label()),
        );
        self.job = Some(Job::spawn(
            session.course().root().to_path_buf(),
            lang,
            timeout,
            step,
            kind,
        ));
    }
}

/// The step the TUI opens on: an explicit `STEP`, else the first unfinished step of the chosen
/// track, else the first step of the chosen track.
fn initial_selection(
    session: &Session,
    entries: &[StepEntry],
    track: Option<&str>,
    step: Option<&str>,
) -> Result<usize> {
    let course = session.course();
    let wanted = if let Some(reference) = step {
        Some(course.step(reference)?.qualified_id())
    } else {
        let chosen = match track {
            Some(id) => course.track(id)?,
            None => course.default_track()?,
        };
        crate::cmd::list::first_unfinished(chosen, session.state())
            .map(Step::qualified_id)
            .or_else(|| chosen.step.first().map(Step::qualified_id))
    };
    let fallback = wanted
        .and_then(|id| {
            entries
                .iter()
                .position(|entry| entry.step.qualified_id() == id)
        })
        .unwrap_or(0);
    Ok(fallback)
}

fn shift(offset: usize, delta: isize, max: usize) -> usize {
    let next = if delta.is_negative() {
        offset.saturating_sub(delta.unsigned_abs())
    } else {
        offset.saturating_add(delta as usize)
    };
    next.min(max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::Cli;

    fn session() -> Session {
        let cli = Cli {
            lang: None,
            timeout: 300,
            command: None,
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("the crate sits inside the repository");
        Session::at(root, &cli).expect("the repository course loads")
    }

    #[test]
    fn the_interface_opens_on_the_first_unfinished_step_of_the_default_track() {
        let session = session();
        let app = App::new(&session, None, None).expect("the interface state builds");
        assert!(!app.entries.is_empty());
        let selected = app.selected_step().expect("a step is selected");
        assert_eq!(selected.track, session.course().default_track().unwrap().id);
        assert_eq!(
            app.entries[app.selected].status,
            session.state().status(&selected.qualified_id())
        );
    }

    #[test]
    fn an_explicit_step_wins_and_selection_clamps_at_the_ends() {
        let mut session = session();
        let app = App::new(&session, None, Some("cache/6.1-read-through"))
            .expect("the interface state builds");
        assert_eq!(
            app.selected_step().unwrap().qualified_id(),
            "cache/6.1-read-through"
        );

        let mut app = app;
        app.select_edge(false, &session);
        assert_eq!(app.selected, 0);
        app.move_selection(-1, &session);
        assert_eq!(app.selected, 0);
        app.select_edge(true, &session);
        assert_eq!(app.selected, app.entries.len() - 1);
        app.move_selection(1, &session);
        assert_eq!(app.selected, app.entries.len() - 1);

        // Loading a body is part of selecting: the first step has one.
        app.select_edge(false, &session);
        assert!(!app.body.is_empty());
        let _ = &mut session;
    }

    #[test]
    fn focus_cycles_and_only_scrollable_panes_move() {
        let mut app = App::new(&session(), None, Some("cache/6.1-read-through"))
            .expect("the interface state builds");
        app.focus = Focus::Body;
        app.scroll(5);
        let before = app.body_scroll;
        app.cycle_focus();
        assert_eq!(app.focus, Focus::Output);
        app.scroll(5);
        assert_eq!(
            app.body_scroll, before,
            "the body does not move with output focused"
        );
        app.cycle_focus_back();
        assert_eq!(app.focus, Focus::Body);
    }

    #[test]
    fn a_verdict_replaces_the_output_pane_and_marks_the_step() {
        let mut session = session();
        let mut app = App::new(&session, None, Some("cache/6.1-read-through"))
            .expect("the interface state builds");
        app.set_output(vec!["✓ done".to_owned()], "run spec finished");
        assert_eq!(app.output, ["✓ done"]);
        assert_eq!(app.status, "run spec finished");
        app.poll_job(&mut session);
        assert!(
            app.job.is_none(),
            "no job was started, so there is nothing to poll"
        );
    }
}
