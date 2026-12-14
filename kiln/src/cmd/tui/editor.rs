//! Opening the learner's editor on a step's files without giving up the TUI.
//!
//! The TUI does not embed an editor: `e` leaves the alternate screen, hands the terminal to
//! `$VISUAL`/`$EDITOR` (or `vim`), and re-enters the TUI when the editor exits. That is the whole
//! integration — no editor protocol, no key forwarding — and it means any terminal editor works.
//!
//! Which file: the one source file the step's reference patch (or scaffold, when a step has no
//! solution) touches; when the step touches several, the project directory is opened instead and
//! the editor's own file list takes over.

use std::path::{Path, PathBuf};
use std::process::Command;

use ratatui::DefaultTerminal;

use crate::cmd::{FilePrint, Session, project_files};
use crate::error::{KilnError, Result};
use crate::info::Step;
use crate::patch::Patch;

/// One editor invocation: the program and any words that followed it in the environment variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Editor {
    /// The program to run (`vim`, `nvim`, `hx`, …).
    pub(super) program: String,
    /// Arguments the user put in `$VISUAL`/`$EDITOR` before the file name.
    pub(super) args: Vec<String>,
}

impl Editor {
    /// The editor the environment asks for: `$VISUAL`, then `$EDITOR`, then `vim`.
    pub(super) fn from_env() -> Self {
        let raw = std::env::var("VISUAL")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                std::env::var("EDITOR")
                    .ok()
                    .filter(|value| !value.trim().is_empty())
            })
            .unwrap_or_else(|| "vim".to_owned());
        Self::parse(&raw)
    }

    /// Split one environment-variable line into program and arguments.
    ///
    /// Words are split on whitespace; an editor installation whose *path* contains a space is not
    /// handled (the common forms are `vim`, `nvim`, `code --wait`, `hx`). An empty line falls back
    /// to `vim` so a stray `EDITOR=` does not mean "no editor".
    pub(super) fn parse(line: &str) -> Self {
        let mut words = line.split_whitespace();
        let program = words.next().unwrap_or("vim").to_owned();
        Self {
            program,
            args: words.map(str::to_owned).collect(),
        }
    }

    /// The command line for `cwd`, opening `target` (a path relative to `cwd`).
    pub(super) fn command(&self, cwd: &Path, target: &Path) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.args).current_dir(cwd).arg(target);
        command
    }
}

/// The file (or directory) `e` opens for `step`.
///
/// The step's patch names its files relative to the project; a step that touches exactly one file
/// under `src/` opens that file, and anything else opens the project directory.
pub(super) fn target(session: &Session, step: &Step) -> PathBuf {
    let Ok(track) = session.course().track(&step.track) else {
        return PathBuf::from(".");
    };
    let project_dir = track.project_dir(session.course().root());
    let track_dir = track.dir(session.course().root());
    let declared = [step.solution.as_deref(), step.scaffold.as_deref()]
        .into_iter()
        .flatten()
        .find(|patch| *patch != "skeleton");
    let Some(patch) = declared else {
        return project_dir;
    };
    let Ok(text) = std::fs::read_to_string(track_dir.join(patch)) else {
        return project_dir;
    };
    let Ok(parsed) = Patch::parse(&text) else {
        return project_dir;
    };
    let mut files: Vec<PathBuf> = parsed
        .paths()
        .into_iter()
        .filter(|path| path.starts_with("src/"))
        .map(|path| project_dir.join(path))
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    files.dedup();
    match files.as_slice() {
        [one] => one.clone(),
        _ => project_dir,
    }
}

/// Suspend the TUI, run the editor on the step, restore the TUI, and say what changed.
pub(super) fn edit(
    terminal: &mut DefaultTerminal,
    session: &Session,
    step: &Step,
) -> Result<Vec<String>> {
    let track = session.course().track(&step.track)?;
    let project_dir = track.project_dir(session.course().root());
    let target = target(session, step);
    let relative = target
        .strip_prefix(&project_dir)
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let shown = if relative.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        relative
    };
    let editor = Editor::from_env();
    let before = project_files(&project_dir);

    // `restore` disables raw mode and leaves the alternate screen; the editor gets the normal
    // terminal. No `clear`: it asks the terminal for its cursor position, which a terminal that
    // does not answer (a pipe-backed pty, some multiplexers) turns into an error. The fresh
    // `Terminal` after `try_init` starts with an empty buffer, so the next draw repaints every
    // cell anyway.
    ratatui::restore();
    let status = editor.command(&project_dir, &shown).status();
    *terminal = ratatui::try_init().map_err(|source| tui_error("start", source))?;

    let after = project_files(&project_dir);
    let mut lines = vec![String::new()];
    match status {
        Ok(status) if status.success() => {
            lines.push(format!(
                "editor `{}` exited on {}",
                editor.program,
                shown.display()
            ));
        }
        Ok(status) => {
            lines.push(format!(
                "editor `{}` exited with {status} on {}",
                editor.program,
                shown.display()
            ));
        }
        Err(error) => {
            lines.push(format!(
                "✗ could not start editor `{}`: {error}",
                editor.program
            ));
        }
    }
    let changes = changed_paths(&before, &after);
    if changes.is_empty() {
        lines.push("no files changed".to_owned());
    } else {
        lines.extend(changes);
    }
    Ok(lines)
}

/// The paths whose content differs between two listings of the same project.
fn changed_paths(before: &[FilePrint], after: &[FilePrint]) -> Vec<String> {
    let mut changed = Vec::new();
    for (path, hash) in after {
        match before.iter().find(|(known, _)| known == path) {
            Some((_, old)) if old == hash => {}
            Some(_) => changed.push(format!("changed  {path}")),
            None => changed.push(format!("added    {path}")),
        }
    }
    for (path, _) in before {
        if !after.iter().any(|(now, _)| now == path) {
            changed.push(format!("removed  {path}"));
        }
    }
    changed
}

fn tui_error(what: &str, source: std::io::Error) -> KilnError {
    KilnError::Invalid(format!("could not {what} the terminal: {source}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_words_become_program_and_arguments() {
        assert_eq!(
            Editor::parse("nvim"),
            Editor {
                program: "nvim".to_owned(),
                args: Vec::new(),
            }
        );
        assert_eq!(
            Editor::parse("  code --wait  "),
            Editor {
                program: "code".to_owned(),
                args: vec!["--wait".to_owned()],
            }
        );
        assert_eq!(Editor::parse("").program, "vim");
    }

    #[test]
    fn the_command_opens_the_target_relative_to_the_project() {
        let editor = Editor::parse("nvim -u NONE");
        let command = editor.command(Path::new("/tmp/project"), Path::new("src/lib.rs"));
        assert_eq!(command.get_program(), "nvim");
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["-u", "NONE", "src/lib.rs"]
        );
    }

    #[test]
    fn changed_paths_names_added_changed_and_removed_files() {
        let before = vec![
            ("src/lib.rs".to_owned(), "a".to_owned()),
            ("src/gone.rs".to_owned(), "b".to_owned()),
        ];
        let after = vec![
            ("src/lib.rs".to_owned(), "a".to_owned()),
            ("src/new.rs".to_owned(), "c".to_owned()),
        ];
        let changes = changed_paths(&before, &after);
        assert!(
            changes.iter().any(|line| line == "added    src/new.rs"),
            "{changes:?}"
        );
        assert!(
            changes.iter().any(|line| line == "removed  src/gone.rs"),
            "{changes:?}"
        );
    }
}
