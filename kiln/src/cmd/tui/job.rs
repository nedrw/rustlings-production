//! Work the TUI runs off the drawing loop: judging, checking, applying, resetting.
//!
//! A cargo test can take minutes; a blocking call would freeze the interface (no spinner, no
//! scroll, no quit). The work runs on a worker thread with its own [`Session`] — the course is
//! immutable metadata and the state file is loaded fresh — and the finished session comes back so
//! the main loop can keep drawing from it. One job at a time: the keymap starts nothing while
//! another is running, so the two sessions never write the progress file concurrently.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

use crate::cmd::{Cli, Session};
use crate::error::Result;
use crate::info::Step;
use crate::judge::{self, Output, Verdict};

/// What a job does to the selected step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// Run the step's spec tests (`kiln run`).
    RunSpec,
    /// Run the step's gates (`kiln check`, with or without the slow ones).
    Check {
        /// Run the slow gates too (`check --slow`).
        slow: bool,
    },
    /// Apply the reference solution (`kiln solution`).
    Solution,
    /// Take the scaffold back out (`kiln reset`).
    Reset,
}

impl Kind {
    /// The label the status line and the output title use while the job runs.
    pub(super) fn label(self) -> &'static str {
        match self {
            Kind::RunSpec => "run spec",
            Kind::Check { slow: false } => "check gates",
            Kind::Check { slow: true } => "check gates --slow",
            Kind::Solution => "apply solution",
            Kind::Reset => "reset scaffold",
        }
    }
}

/// The answer a finished job sends back.
pub(super) struct Done {
    /// The worker's session (with the state it loaded and saved), when it could be created.
    pub(super) session: Option<Session>,
    /// What the action did.
    pub(super) verdict: Result<Verdict>,
}

/// One running job, and the channel its answer arrives on.
pub(super) struct Job {
    pub(super) kind: Kind,
    pub(super) started: Instant,
    receiver: Receiver<Done>,
}

impl Job {
    /// Start `kind` on `step` in a worker thread.
    pub(super) fn spawn(
        root: PathBuf,
        lang: Option<String>,
        timeout: u64,
        step: Step,
        kind: Kind,
    ) -> Self {
        let (sender, receiver) = mpsc::channel();
        let started = Instant::now();
        std::thread::spawn(move || {
            let cli = Cli {
                lang,
                timeout,
                command: None,
            };
            let done = match Session::at(&root, &cli) {
                Ok(mut session) => {
                    let verdict = match kind {
                        Kind::RunSpec => {
                            judge::spec(&mut session, &step, Output::Capture, &mut |_line| {})
                        }
                        Kind::Check { slow } => judge::gates(&mut session, &step, slow),
                        Kind::Solution => judge::apply_solution(&mut session, &step),
                        Kind::Reset => judge::reset(&mut session, &step),
                    };
                    Done {
                        session: Some(session),
                        verdict,
                    }
                }
                Err(error) => Done {
                    session: None,
                    verdict: Err(error),
                },
            };
            // The receiver is gone when the interface was closed first; that is not an error.
            let _ = sender.send(done);
        });
        Self {
            kind,
            started,
            receiver,
        }
    }

    /// The answer, if the worker has finished; `None` while it is still running.
    pub(super) fn poll(&self) -> Option<std::result::Result<Done, String>> {
        match self.receiver.try_recv() {
            Ok(done) => Some(Ok(done)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("the worker stopped before answering".to_owned()))
            }
        }
    }
}
