//! What `plug/1.7-plugin-drill` has to be true about.

use plug::drill::{Report, run};

#[test]
fn the_plugin_drill_reports_every_observation() {
    assert_eq!(
        run(),
        Report {
            sum: 5,
            reloaded: 6,
            logged: 7,
            pages: 2,
            reload_preserved: true,
            denied: true,
            out_of_fuel: true,
            growth_refused: true,
            abi_rejected: true,
            trapped: true,
            abi_echo: vec![42],
        }
    );
}

#[test]
fn the_drill_is_deterministic() {
    assert_eq!(run(), run());
}

#[test]
fn the_design_page_names_the_boundary_and_the_contract() {
    let text = std::fs::read_to_string("docs/plugins.md")
        .expect("docs/plugins.md ships with the step — it is the design page");
    for heading in [
        "## The sandbox boundary",
        "## The host ABI",
        "## Capabilities are a whitelist",
        "## Limits and fuel",
        "## Reload and the ABI version",
    ] {
        assert!(text.contains(heading), "the design page has no `{heading}`");
    }
    for term in [
        "wasmi",
        "sandbox",
        "linear memory",
        "host ABI",
        "default-deny",
        "capability",
        "fuel",
        "memory limit",
        "reload",
        "ABI version",
    ] {
        assert!(
            text.contains(term),
            "the design page does not mention `{term}`"
        );
    }
}

#[test]
fn the_runbook_page_names_the_drill_and_the_checks() {
    let text = std::fs::read_to_string("docs/runbook.md")
        .expect("docs/runbook.md ships with the step — it is the runbook");
    for heading in ["## The drill", "## What to check", "## When to stop"] {
        assert!(text.contains(heading), "the runbook has no `{heading}`");
    }
    for term in [
        "plugin",
        "fuel",
        "capability",
        "reload",
        "ABI version",
        "runbook",
        "trap",
        "sandbox",
    ] {
        assert!(text.contains(term), "the runbook does not mention `{term}`");
    }
}
