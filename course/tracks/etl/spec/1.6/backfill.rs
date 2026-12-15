//! What `etl/1.6-backfill` has to be true about.

use etl::Input;
use etl::backfill::{BackfillError, run};
use etl::load::Sink;
use etl::watermark::Window;

fn input(offset: u64, event_time: u64, key: &str, value: i64) -> Input {
    Input {
        offset,
        event_time,
        key: key.to_owned(),
        value,
    }
}

fn window(key: &str, start: u64, total: i64) -> Window {
    Window {
        key: key.to_owned(),
        start,
        total,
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
fn a_validated_backfill_replaces_the_live_sink() {
    let mut live = Sink::new();
    live.load(&[window("old", 0, 9)]);
    let report = run(&mut live, &source(), 2, 5, 10, 5, 2).expect("backfill");
    assert_eq!(report.rows, 2);
    assert_eq!(live.len(), 2);
    assert_eq!(live.get("a", 0), Some(2));
    assert_eq!(live.get("a", 10), Some(12));
    assert_eq!(live.get("old", 0), None);
}

#[test]
fn a_validation_mismatch_leaves_the_live_sink_untouched() {
    let mut live = Sink::new();
    live.load(&[window("old", 0, 9)]);
    let before = live.clone();
    let error = run(&mut live, &source(), 2, 5, 10, 5, 3).expect_err("mismatch");
    assert_eq!(
        error,
        BackfillError::ValidationFailed {
            expected: 3,
            actual: 2,
        }
    );
    assert_eq!(live, before);
}

#[test]
fn rerunning_the_same_backfill_is_idempotent() {
    let records = source();
    let mut live = Sink::new();
    let first = run(&mut live, &records, 1, 6, 10, 5, 2).expect("first");
    assert_eq!(first.rows, 2);
    let after_first = live.clone();
    let second = run(&mut live, &records, 1, 6, 10, 5, 2).expect("second");
    assert_eq!(second, first);
    assert_eq!(live, after_first);
    assert_eq!(live.get("a", 0), Some(3));
    assert_eq!(live.get("a", 10), Some(12));
}

#[test]
fn the_range_includes_both_ends() {
    let records = source();
    let mut live = Sink::new();
    let report = run(&mut live, &records, 2, 2, 10, 5, 1).expect("single offset");
    assert_eq!(report.rows, 1);
    assert_eq!(live.len(), 1);
    assert_eq!(live.get("a", 0), Some(2));
    assert_eq!(live.get("a", 10), None);
}

#[test]
fn cleaning_runs_before_aggregation_so_bad_rows_do_not_contribute() {
    let records = [
        input(1, 1, "", 5),
        input(2, 2, "a", -1),
        input(3, 3, "a", 4),
    ];
    let mut live = Sink::new();
    let report = run(&mut live, &records, 1, 3, 10, 5, 1).expect("valid rows");
    assert_eq!(report.rows, 1);
    assert_eq!(live.get("a", 0), Some(4));
}
