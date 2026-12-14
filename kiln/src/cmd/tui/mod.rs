//! `kiln tui` — the course in one terminal screen.
//!
//! A browser and a launcher, not a new implementation of the runner: it lists every track and step
//! with the same markers `kiln list` prints, shows the selected step's body (rendered from the same
//! markdown), and runs the same [`crate::judge`] functions the CLI commands run — on a worker
//! thread so cargo does not freeze the screen. Editing is left to the learner's editor: `e`
//! suspends the interface, runs `$VISUAL`/`$EDITOR` (or `vim`), and re-enters when it exits.
//!
//! `kiln` with no argument stays the plain welcome: scripts, pipes and the course's own checks
//! depend on that output, so the interface is its own subcommand.

use std::io::IsTerminal;
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::cmd::{Cli, Session};
use crate::error::{EXIT_OK, KilnError, Result};
use crate::judge;

mod app;
mod editor;
mod job;
mod markdown;
mod render;

use app::{Action, App, Focus};
use job::Kind;

/// How often the loop wakes up to poll the worker and keep the spinner moving.
const POLL: Duration = Duration::from_millis(100);

/// Run the terminal interface for the course.
///
/// `track` chooses where the selection starts when `step` is not given; `step` is the `STEP`
/// argument every step-taking command accepts (`cache/6.1-read-through`, `6.1`, `6.1-read-through`).
/// Returns `0` when the learner quits; every failure is a typed error so `kiln`'s usual exit codes
/// apply (2 for a terminal this cannot use).
pub fn run(
    session: &mut Session,
    cli: &Cli,
    step: Option<&str>,
    track: Option<&str>,
) -> Result<u8> {
    if !std::io::stdout().is_terminal() || !std::io::stdin().is_terminal() {
        return Err(KilnError::Invalid(
            "`kiln tui` needs an interactive terminal — use `kiln list`, `kiln run` or `kiln check` \
             when this is not one"
                .to_owned(),
        ));
    }
    let mut app = App::new(session, track, step)?;
    let mut terminal = ratatui::try_init().map_err(terminal_error)?;
    let _restore = RestoreOnDrop;
    event_loop(&mut terminal, session, cli, &mut app)?;
    Ok(EXIT_OK)
}

/// Puts the terminal back however the loop leaves: normal return, error, or unwind.
struct RestoreOnDrop;

impl Drop for RestoreOnDrop {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

fn terminal_error(source: std::io::Error) -> KilnError {
    KilnError::Invalid(format!("could not use the terminal: {source}"))
}

fn event_loop(
    terminal: &mut DefaultTerminal,
    session: &mut Session,
    cli: &Cli,
    app: &mut App,
) -> Result<()> {
    loop {
        app.poll_job(session);
        terminal
            .draw(|frame| render::draw(frame, app))
            .map_err(terminal_error)?;
        if app.quit {
            return Ok(());
        }
        let ready = event::poll(POLL).map_err(terminal_error)?;
        if !ready {
            continue;
        }
        let event = event::read().map_err(terminal_error)?;
        if let Event::Key(key) = event
            && key.kind == KeyEventKind::Press
        {
            handle_key(terminal, session, cli, app, key)?;
        }
    }
}

fn handle_key(
    terminal: &mut DefaultTerminal,
    session: &mut Session,
    cli: &Cli,
    app: &mut App,
    key: KeyEvent,
) -> Result<()> {
    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        app.quit = true;
        return Ok(());
    }
    if app.help {
        if matches!(
            key.code,
            KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q')
        ) {
            app.help = false;
        }
        return Ok(());
    }
    if let Some(action) = app.confirm {
        match key.code {
            KeyCode::Char('y' | 'Y') => {
                app.confirm = None;
                let kind = match action {
                    Action::Solution => Kind::Solution,
                    Action::Reset => Kind::Reset,
                };
                app.start_job(session, cli.lang.clone(), cli.timeout, kind);
            }
            KeyCode::Char('n' | 'N') | KeyCode::Esc => app.confirm = None,
            _ => {}
        }
        return Ok(());
    }
    match key.code {
        KeyCode::Char('q') => app.quit = true,
        KeyCode::Char('?') => app.help = true,
        KeyCode::Tab => app.cycle_focus(),
        KeyCode::BackTab => app.cycle_focus_back(),
        KeyCode::Char('j') | KeyCode::Down => move_or_scroll(app, session, 1),
        KeyCode::Char('k') | KeyCode::Up => move_or_scroll(app, session, -1),
        KeyCode::PageDown => move_or_scroll(app, session, 10),
        KeyCode::PageUp => move_or_scroll(app, session, -10),
        KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            move_or_scroll(app, session, 10);
        }
        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            move_or_scroll(app, session, -10);
        }
        KeyCode::Char('g') => edge(app, session, false),
        KeyCode::Char('G') => edge(app, session, true),
        KeyCode::Char('r') => app.start_job(session, cli.lang.clone(), cli.timeout, Kind::RunSpec),
        KeyCode::Char('c') => app.start_job(
            session,
            cli.lang.clone(),
            cli.timeout,
            Kind::Check { slow: false },
        ),
        KeyCode::Char('C') => app.start_job(
            session,
            cli.lang.clone(),
            cli.timeout,
            Kind::Check { slow: true },
        ),
        KeyCode::Char('h') => show_hint(app),
        KeyCode::Char('s') => ask_confirm(app, Action::Solution),
        KeyCode::Char('x') => ask_confirm(app, Action::Reset),
        KeyCode::Char('e') => edit_step(terminal, session, app)?,
        KeyCode::Esc => app.status.clear(),
        _ => {}
    }
    Ok(())
}

/// In the list `j`/`k` move the selection; in the body and output panes they scroll.
fn move_or_scroll(app: &mut App, session: &mut Session, delta: isize) {
    if app.focus == Focus::List {
        app.move_selection(delta, session);
    } else {
        app.scroll(delta);
    }
}

/// `g`/`G`: first or last step in the list, top or bottom of the focused pane elsewhere.
fn edge(app: &mut App, session: &mut Session, end: bool) {
    match app.focus {
        Focus::List => app.select_edge(end, session),
        Focus::Body => {
            app.body_scroll = if end {
                app.body.len().saturating_sub(1)
            } else {
                0
            }
        }
        Focus::Output => {
            app.output_scroll = if end {
                app.output.len().saturating_sub(1)
            } else {
                0
            };
        }
    }
}

fn show_hint(app: &mut App) {
    let Some(step) = app.selected_step() else {
        return;
    };
    let verdict = judge::hint(step);
    app.set_output(verdict.lines, "hint");
}

fn ask_confirm(app: &mut App, action: Action) {
    if app.busy() {
        app.status = "a task is running — wait for it".to_owned();
        return;
    }
    app.confirm = Some(action);
}

fn edit_step(terminal: &mut DefaultTerminal, session: &Session, app: &mut App) -> Result<()> {
    if app.busy() {
        app.status = "a task is running — wait for it".to_owned();
        return Ok(());
    }
    let Some(step) = app.selected_step().cloned() else {
        return Ok(());
    };
    let lines = editor::edit(terminal, session, &step)?;
    app.set_output(lines, "editor");
    app.refresh(session);
    Ok(())
}
