//! Drawing the TUI: one frame from the app state, and nothing else.
//!
//! Every widget is built from [`super::app::App`] and the frame's own `Rect`; no state is read from
//! the filesystem here. That is what lets the tests render into a `TestBackend` and assert on the
//! buffer without a terminal.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, Paragraph, Wrap};

use crate::state::StepStatus;

use super::app::{Action, App, Focus};

const MIN_WIDTH: u16 = 60;
const MIN_HEIGHT: u16 = 15;

/// Draw one frame of the interface.
pub(super) fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let message = format!(
            "terminal is {}×{} — `kiln tui` needs at least {MIN_WIDTH}×{MIN_HEIGHT}",
            area.width, area.height
        );
        frame.render_widget(Paragraph::new(message).block(Block::bordered()), area);
        return;
    }

    let [main_area, output_area, status_area] = Layout::vertical([
        Constraint::Min(6),
        Constraint::Length(9),
        Constraint::Length(1),
    ])
    .areas(area);
    let [list_area, detail_area] =
        Layout::horizontal([Constraint::Length(40), Constraint::Min(20)]).areas(main_area);
    let [head_area, body_area] =
        Layout::vertical([Constraint::Length(5), Constraint::Min(3)]).areas(detail_area);

    draw_list(frame, app, list_area);
    draw_header(frame, app, head_area);
    draw_body(frame, app, body_area);
    draw_output(frame, app, output_area);
    draw_status(frame, app, status_area);

    if app.help {
        draw_help(frame, area);
    }
    if let Some(action) = app.confirm {
        draw_confirm(frame, area, action);
    }
}

fn draw_list(frame: &mut Frame, app: &mut App, area: Rect) {
    let mut items: Vec<ListItem> = Vec::new();
    let mut selected_row: Option<usize> = None;
    let mut current_track: Option<&str> = None;
    for (index, entry) in app.entries.iter().enumerate() {
        if current_track != Some(entry.track_id.as_str()) {
            current_track = Some(entry.track_id.as_str());
            let done = app
                .entries
                .iter()
                .filter(|other| {
                    other.track_id == entry.track_id && other.status == StepStatus::Done
                })
                .count();
            let total = app
                .entries
                .iter()
                .filter(|other| other.track_id == entry.track_id)
                .count();
            let header = format!(
                "{} {} — {} ({done}/{total})",
                entry.track_label, entry.track_id, entry.track_title
            );
            items.push(ListItem::new(Line::from(Span::styled(
                header,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ))));
        }
        if index == app.selected {
            selected_row = Some(items.len());
        }
        let line = Line::from(vec![
            Span::styled(entry.status.marker().to_owned(), marker_style(entry.status)),
            Span::raw(" "),
            Span::raw(format!("{:<width$}", entry.step.id, width = app.id_width)),
            Span::raw(" "),
            Span::raw(entry.title.clone()),
        ]);
        items.push(ListItem::new(line));
    }
    let marker = if app.focus == Focus::List { "▶" } else { " " };
    let list = List::new(items)
        .block(Block::bordered().title(format!("{marker} steps ")))
        .highlight_symbol("▌")
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    app.list_state.select(selected_row);
    frame.render_stateful_widget(list, area, &mut app.list_state);
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let title = match app.entries.get(app.selected) {
        Some(entry) => format!(" {} — {} ", entry.step.id, entry.title),
        None => " step ".to_owned(),
    };
    let lines: Vec<Line> = app
        .header
        .iter()
        .map(|line| Line::from(line.clone()))
        .collect();
    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(title))
        .wrap(Wrap { trim: false });
    frame.render_widget(paragraph, area);
}

fn draw_body(frame: &mut Frame, app: &App, area: Rect) {
    let marker = if app.focus == Focus::Body { "▶" } else { " " };
    let paragraph = Paragraph::new(app.body.clone())
        .block(Block::bordered().title(format!("{marker} body ")))
        .wrap(Wrap { trim: false })
        .scroll((clamp_scroll(app.body_scroll), 0));
    frame.render_widget(paragraph, area);
}

fn draw_output(frame: &mut Frame, app: &App, area: Rect) {
    let marker = if app.focus == Focus::Output {
        "▶"
    } else {
        " "
    };
    let state = if app.busy() { " (running)" } else { "" };
    let title = format!("{marker} output{state} ");
    let lines: Vec<Line> = if app.output.is_empty() {
        vec![Line::from(Span::styled(
            "(nothing yet — r runs the spec, c checks the gates)",
            Style::default().fg(Color::DarkGray),
        ))]
    } else {
        app.output.iter().map(|line| output_line(line)).collect()
    };
    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(title))
        .wrap(Wrap { trim: false })
        .scroll((clamp_scroll(app.output_scroll), 0));
    frame.render_widget(paragraph, area);
}

fn draw_status(frame: &mut Frame, app: &App, area: Rect) {
    let text = if let Some(job) = &app.job {
        let seconds = job.started.elapsed().as_secs();
        format!(
            " {} {} … {seconds}s — navigation still works; q quits",
            spinner(seconds),
            job.kind.label()
        )
    } else if !app.status.is_empty() {
        format!(" {}", app.status)
    } else {
        " Tab focus · j/k move · r run · c check · C slow check · e edit · s solution · x reset · ? help · q quit"
            .to_owned()
    };
    let style = if app.job.is_some() {
        Style::default().fg(Color::Yellow)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    frame.render_widget(Paragraph::new(Line::from(Span::styled(text, style))), area);
}

fn draw_help(frame: &mut Frame, area: Rect) {
    let box_area = centered(area, 70, 80);
    frame.render_widget(Clear, box_area);
    let lines = vec![
        Line::from(Span::styled(
            "navigation",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("  j / k, ↓ / ↑     move in the list, or scroll the focused pane"),
        Line::from("  g / G            first / last step"),
        Line::from("  Tab / Shift-Tab  cycle focus: list → body → output"),
        Line::from("  Ctrl-d / Ctrl-u  scroll the focused pane by ten lines"),
        Line::from(""),
        Line::from(Span::styled(
            "actions on the selected step",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from("  r  run the spec tests (same as `kiln run`)"),
        Line::from("  c  run the must gates (same as `kiln check`)"),
        Line::from("  C  run the slow gates too (`kiln check --slow`)"),
        Line::from("  e  edit the step's file in $VISUAL / $EDITOR / vim"),
        Line::from("  h  show the step's hint"),
        Line::from("  s  apply the reference solution (asks first)"),
        Line::from("  x  reset the step's scaffold (asks first)"),
        Line::from(""),
        Line::from("  q  quit      ? or Esc  close this help"),
        Line::from(""),
        Line::from(Span::styled(
            "A judgement runs in the background; the screen stays live while cargo works.",
            Style::default().fg(Color::DarkGray),
        )),
    ];
    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" keys — ? or Esc closes "))
        .wrap(Wrap { trim: false });
    frame.render_widget(paragraph, box_area);
}

fn draw_confirm(frame: &mut Frame, area: Rect, action: Action) {
    let box_area = centered(area, 60, 30);
    frame.render_widget(Clear, box_area);
    let (title, body) = match action {
        Action::Solution => (
            " apply the reference solution? ",
            "This applies the course's reference solution to the step's project and records \
             that you did. Continue?",
        ),
        Action::Reset => (
            " reset the step's scaffold? ",
            "This removes the course's scaffold from the step's project, keeping the files you \
             wrote, and forgets the recorded progress. Continue?",
        ),
    };
    let lines = vec![
        Line::from(""),
        Line::from(body.to_owned()),
        Line::from(""),
        Line::from(Span::styled(
            "  y — yes        n / Esc — no",
            Style::default().add_modifier(Modifier::BOLD),
        )),
    ];
    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(title))
        .wrap(Wrap { trim: false });
    frame.render_widget(paragraph, box_area);
}

/// A rectangle `width`% × `height`% of `area`, centred.
fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let left = (100u16.saturating_sub(width)) / 2;
    let [_, middle, _] = Layout::horizontal([
        Constraint::Percentage(left),
        Constraint::Percentage(width),
        Constraint::Percentage(100u16.saturating_sub(left).saturating_sub(width)),
    ])
    .areas(area);
    let top = (100u16.saturating_sub(height)) / 2;
    let [_, center, _] = Layout::vertical([
        Constraint::Percentage(top),
        Constraint::Percentage(height),
        Constraint::Percentage(100u16.saturating_sub(top).saturating_sub(height)),
    ])
    .areas(middle);
    center
}

fn marker_style(status: StepStatus) -> Style {
    match status {
        StepStatus::Done => Style::default().fg(Color::Green),
        StepStatus::SpecPassed => Style::default().fg(Color::Yellow),
        StepStatus::Skipped => Style::default().fg(Color::Magenta),
        StepStatus::Pending => Style::default().fg(Color::DarkGray),
    }
}

fn output_line(text: &str) -> Line<'static> {
    let trimmed = text.trim_start();
    let style = if trimmed.starts_with('✓') {
        Style::default().fg(Color::Green)
    } else if trimmed.starts_with('✗') {
        Style::default().fg(Color::Red)
    } else if trimmed.starts_with('⚠') {
        Style::default().fg(Color::Yellow)
    } else if trimmed.starts_with('>') {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else if trimmed.starts_with("running") {
        Style::default().fg(Color::Yellow)
    } else if trimmed.starts_with("changed")
        || trimmed.starts_with("added")
        || trimmed.starts_with("removed")
        || trimmed.starts_with("editor ")
    {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    };
    Line::from(Span::styled(text.to_owned(), style))
}

fn clamp_scroll(offset: usize) -> u16 {
    u16::try_from(offset).unwrap_or(u16::MAX)
}

fn spinner(seconds: u64) -> &'static str {
    const FRAMES: [&str; 4] = ["⠋", "⠙", "⠹", "⠸"];
    let index = usize::try_from(seconds % 4).unwrap_or(0);
    FRAMES.get(index).copied().unwrap_or("…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::Cli;
    use crate::cmd::Session;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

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

    fn rendered(app: &mut App, width: u16, height: u16) -> String {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).expect("a test terminal");
        terminal
            .draw(|frame| draw(frame, app))
            .expect("the frame draws");
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(ratatui::buffer::Cell::symbol)
            .collect::<String>()
    }

    #[test]
    fn the_frame_shows_the_list_the_selected_step_and_the_keys() {
        let session = session();
        let mut app = App::new(&session, None, Some("cache/6.1-read-through"))
            .expect("the interface state builds");
        let text = rendered(&mut app, 100, 30);
        for needle in [
            "steps",
            "T6 cache",
            "6.1-read-through",
            "A hit does not touch the store",
            "q quit",
        ] {
            assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
        }
    }

    #[test]
    fn a_tiny_terminal_gets_a_message_instead_of_a_broken_layout() {
        let session = session();
        let mut app = App::new(&session, None, None).expect("the interface state builds");
        let text = rendered(&mut app, 30, 8);
        assert!(text.contains("kiln tui"), "{text}");
    }

    #[test]
    fn the_help_and_confirm_overlays_draw_over_the_base() {
        let session = session();
        let mut app = App::new(&session, None, None).expect("the interface state builds");
        app.help = true;
        let help = rendered(&mut app, 100, 30);
        assert!(help.contains("apply the reference solution"), "{help}");
        app.help = false;
        app.confirm = Some(Action::Reset);
        let confirm = rendered(&mut app, 100, 30);
        assert!(confirm.contains("reset the step's scaffold?"), "{confirm}");
        assert!(confirm.contains("y — yes"), "{confirm}");
    }
}
