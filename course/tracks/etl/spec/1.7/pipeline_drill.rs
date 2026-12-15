//! What `etl/1.7-pipeline-drill` has to be true about.

use etl::Input;
use etl::drill::{Report, run};

fn input(offset: u64, event_time: u64, key: &str, value: i64) -> Input {
    Input {
        offset,
        event_time,
        key: key.to_owned(),
        value,
    }
}

fn source() -> Vec<Input> {
    vec![
        input(1, 1, "a", 1),
        input(2, 2, "a", 2),
        input(3, 11, "a", 3),
        input(4, 12, "a", 4),
        input(5, 13, "a", 5),
        input(6, 3, "a", 6),
    ]
}

#[test]
fn a_crash_after_the_first_page_resumes_from_the_checkpoint() {
    let report = run(&source(), 2, 1, 10, 5);
    assert_eq!(
        report,
        Report {
            late: 1,
            rows: 2,
            checkpoint_offset: 6,
            resumed: true,
            resumed_rows: 1,
            backfill_rows: 2,
            swapped: true,
        }
    );
}

#[test]
fn a_run_without_a_crash_has_the_same_table_and_late_count() {
    let records = source();
    let clean_run = run(&records, 2, 0, 10, 5);
    let crashed = run(&records, 2, 2, 10, 5);
    assert_eq!(clean_run.late, crashed.late);
    assert_eq!(clean_run.late, 1);
    assert_eq!(clean_run.rows, crashed.rows);
    assert_eq!(clean_run.rows, 2);
    assert_eq!(clean_run.checkpoint_offset, 6);
    assert_eq!(crashed.checkpoint_offset, 6);
    assert_eq!(clean_run.backfill_rows, crashed.backfill_rows);
    assert_eq!(clean_run.backfill_rows, 2);
    assert!(clean_run.swapped);
    assert!(crashed.swapped);
    assert!(!clean_run.resumed);
    assert_eq!(clean_run.resumed_rows, 0);
    assert!(crashed.resumed);
    assert_eq!(crashed.resumed_rows, 2);
}

#[test]
fn a_crash_on_the_last_page_still_ends_with_the_same_table() {
    let report = run(&source(), 2, 3, 10, 5);
    assert_eq!(report.rows, 2);
    assert_eq!(report.late, 1);
    assert_eq!(report.checkpoint_offset, 6);
    assert!(report.resumed);
    assert_eq!(report.resumed_rows, 2);
    assert_eq!(report.backfill_rows, 2);
    assert!(report.swapped);
}

#[test]
fn an_empty_source_runs_to_an_empty_swapped_table() {
    let report = run(&[], 2, 1, 10, 5);
    assert_eq!(
        report,
        Report {
            late: 0,
            rows: 0,
            checkpoint_offset: 0,
            resumed: false,
            resumed_rows: 0,
            backfill_rows: 0,
            swapped: true,
        }
    );
}

#[test]
fn a_zero_page_size_is_clamped_to_one() {
    let records = source();
    let clamped = run(&records, 0, 0, 10, 5);
    let one = run(&records, 1, 0, 10, 5);
    assert_eq!(clamped, one);
    assert_eq!(clamped.rows, 2);
    assert_eq!(clamped.checkpoint_offset, 6);
}

#[test]
fn the_design_page_names_the_four_decisions() {
    let text = std::fs::read_to_string("docs/pipeline.md")
        .expect("docs/pipeline.md ships with the step — it is the design page");
    for heading in [
        "## The watermark and lateness",
        "## The idempotent load",
        "## The checkpoint",
        "## The backfill",
    ] {
        assert!(text.contains(heading), "the design page has no `{heading}`");
    }
    for term in [
        "watermark",
        "lateness",
        "idempotent",
        "checkpoint",
        "backfill",
        "dead letter",
        "window",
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
        "checkpoint",
        "backfill",
        "late",
        "dead letter",
        "resume",
        "runbook",
        "sink",
        "offset",
    ] {
        assert!(text.contains(term), "the runbook does not mention `{term}`");
    }
}
