//! `deny` — the supply-chain policy in `deny.toml` is run through `cargo-deny` where it is installed.
//!
//! `cargo-deny` is not part of the toolchain baseline (plan §10), so this gate is a *should* gate
//! (`?deny`): a machine without the tool reports [`GateOutcome::blocked`] with
//! `cargo install cargo-deny --locked`, never a failing step. Where the tool is present, the gate
//! runs the project's `deny.toml` through the three checks that read the project and its locked
//! dependency graph offline — licences, bans and sources. The advisories check is left out on
//! purpose: it needs the RustSec database, a network feed, and this gate must be answerable
//! offline like every other check in `kiln`.
//!
//! A project with no `deny.toml` fails the gate before any tool is probed: the file is the policy
//! the step delivers, and the gate exists to run it. (As a `should` gate, that failure is a warning
//! and never stops a step; a `must` gate that declared `deny` would still be blocked rather than
//! failed on a machine without the tool.)

use std::path::Path;

use crate::error::Result;
use crate::gates::runner::{GateContext, output_detail};
use crate::gates::tool::{self, Tool};
use crate::gates::{GateOutcome, GateSpec};
use crate::process;

/// The policy file the gate runs, relative to the learner's project.
pub const POLICY: &str = "deny.toml";

/// The three checks the gate runs: the ones that read the project and its locked dependency graph.
pub const CHECKS: [&str; 3] = ["licenses", "bans", "sources"];

/// The argument vector `cargo` receives: `cargo deny --offline --color never check licenses bans sources`.
pub const ARGUMENTS: [&str; 8] = [
    "deny",
    "--offline",
    "--color",
    "never",
    "check",
    "licenses",
    "bans",
    "sources",
];

/// Whether `project` carries the policy file this gate runs.
#[must_use]
pub fn policy_exists(project: &Path) -> bool {
    project.join(POLICY).is_file()
}

/// Run `cargo deny` over the project's supply-chain policy.
pub fn run(ctx: &GateContext<'_>, _spec: &GateSpec) -> Result<GateOutcome> {
    let Some(project) = ctx.existing_project() else {
        return Ok(GateOutcome::blocked(ctx.missing_project()));
    };
    if !policy_exists(project) {
        return Ok(GateOutcome::failed(format!(
            "`{POLICY}` is missing — write the supply-chain policy the gate runs (licences, bans \
             and sources) before `cargo deny` can judge it"
        )));
    }
    let probe = tool::probe(Tool::CargoDeny, ctx.probe_timeout());
    tool::require(&probe)?;
    let ran = process::run("cargo", &ARGUMENTS, project, ctx.timeout)?;
    if ran.success() {
        return Ok(GateOutcome::passed(format!(
            "`cargo deny check {}` passes `{POLICY}`",
            CHECKS.join(" ")
        )));
    }
    Ok(GateOutcome::failed(format!(
        "`cargo deny check {}` failed on `{POLICY}`:\n    {}",
        CHECKS.join(" "),
        output_detail(&ran)
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gate_runs_the_offline_policy_checks_in_order() {
        assert_eq!(ARGUMENTS[0], "deny");
        assert!(ARGUMENTS.contains(&"--offline"));
        assert!(ARGUMENTS.contains(&"check"));
        assert_eq!(
            &ARGUMENTS[5..],
            ["licenses", "bans", "sources"],
            "the gate runs the policy checks, not the network advisory feed"
        );
        assert!(!ARGUMENTS.contains(&"advisories"));
        assert!(!ARGUMENTS.contains(&"all"));
    }

    #[test]
    fn the_policy_file_is_read_from_the_project_root() {
        let root = std::env::temp_dir().join(format!(
            "kiln-deny-policy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        std::fs::create_dir_all(&root).expect("scratch directory is creatable");
        assert!(!policy_exists(&root));
        std::fs::write(root.join(POLICY), "[licenses]\nallow = [\"MIT\"]\n")
            .expect("policy is writable");
        assert!(policy_exists(&root));
        let _ = std::fs::remove_dir_all(&root);
    }
}
