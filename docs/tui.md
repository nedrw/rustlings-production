# `kiln tui` — the course in one terminal screen

`kiln tui` is a terminal interface over the same runner the CLI uses. It is a **browser and a
launcher**, not a second implementation:

- the list shows every track and step with `kiln list`'s own markers (`✓ ◐ » ·`) and the selected
  step's brief (rendered from the same markdown bodies, in the requested `--lang` locale);
- `r` runs the spec tests, `c` checks the gates, `C` checks with the slow gates, `h` shows the hint,
  `s` applies the reference solution and `x` resets the scaffold — each calls the library functions
  in `kiln/src/judge.rs` that the CLI commands call, so the two surfaces cannot disagree about what
  happened or what the state means;
- `e` does not embed an editor: it leaves the alternate screen, runs `$VISUAL` / `$EDITOR` (or
  `vim`) with the terminal, and re-enters the interface when the editor exits. The opened file is the
  one source file the step's reference/scaffold patch touches (the project directory when there are
  several).

## Running

```sh
kiln tui                       # open at the first unfinished step of the default track
kiln tui cache/6.5-versioned-keys
kiln tui --track cache
```

It needs an interactive terminal (stdin and stdout). `kiln` with no argument and every other
subcommand are unchanged, so scripts and `cargo xtask ci` keep their output.

## Keys

| key | action |
| --- | --- |
| `j` / `k`, `↓` / `↑` | move in the list, or scroll the focused pane |
| `g` / `G` | first / last step (top / bottom in a scrollable pane) |
| `Tab` / `Shift-Tab` | cycle focus: list → body → output |
| `PgUp` / `PgDn`, `Ctrl-u` / `Ctrl-d` | scroll the focused pane by ten lines |
| `r` | run the selected step's spec tests (`kiln run`) |
| `c` / `C` | check its must gates (`kiln check`, `C` also runs the slow gates) |
| `e` | edit the step's file in `$VISUAL` / `$EDITOR` / `vim` |
| `h` | show the step's hint |
| `s` | apply the reference solution (asks first) |
| `x` | reset the step's scaffold (asks first) |
| `?` | the key list |
| `q`, `Ctrl-C` | quit |

## How it is built

- `kiln/src/judge.rs` is the shared core: `spec`, `gates`, `apply_solution`, `reset` and `hint`
  return a `Verdict` (exit code, report lines, gate results) and record the learner's state. The
  CLI commands are thin printers over it; the TUI calls the same functions.
- `kiln/src/cmd/tui/` is the interface: `app.rs` (state model: selection, focus, scroll, output,
  pending confirmation), `markdown.rs` (step bodies → ratatui lines using the existing
  `pulldown-cmark`), `render.rs` (layout and widgets), `editor.rs` (editor resolution, target file
  and the suspend/restore sequence), `job.rs` (background work), `mod.rs` (the event loop and
  keymap).
- A judgement runs on a worker thread with its own `Session` (the course is immutable metadata and
  the state file is loaded fresh), and its finished session comes back so the screen updates from
  the state the run wrote. One job at a time; the interface stays navigable while it runs.
- The renderer draws only from `App` and the frame's `Rect`, so tests render frames into
  ratatui's `TestBackend` and assert on the buffer without a terminal. The editor suspend/restore
  and the keymap were exercised against a real pty (render, help overlay, `e` → editor → restore,
  `r` → background run → state recorded).

Dependency: `ratatui` (0.30, with its `crossterm` backend). It is in the workspace dependency
table; the rest of the runner does not use it.
