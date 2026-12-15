//! What `etl/1.3-watermark` has to be true about.

use etl::transform::Event;
use etl::watermark::{Outcome, Window, aggregate};

fn event(offset: u64, event_time: u64, key: &str, value: i64) -> Event {
    Event {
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

#[test]
fn an_empty_stream_has_no_windows_and_a_zero_watermark() {
    assert_eq!(
        aggregate(&[], 10, 5),
        Outcome {
            windows: vec![],
            late: 0,
            watermark: 0,
        }
    );
}

#[test]
fn events_sum_into_tumbling_windows_sorted_by_key_and_start() {
    let events = [
        event(1, 1, "a", 1),
        event(2, 12, "a", 2),
        event(3, 14, "a", 3),
    ];
    let outcome = aggregate(&events, 10, 5);
    assert_eq!(outcome.late, 0);
    assert_eq!(outcome.watermark, 9);
    assert_eq!(outcome.windows, [window("a", 0, 1), window("a", 10, 5)]);
}

#[test]
fn a_record_below_the_watermark_is_late_and_counted() {
    let events = [
        event(1, 1, "a", 1),
        event(2, 12, "a", 2),
        event(3, 14, "a", 3),
        event(4, 3, "a", 4),
    ];
    let outcome = aggregate(&events, 10, 5);
    assert_eq!(outcome.late, 1);
    assert_eq!(outcome.watermark, 9);
    assert_eq!(outcome.windows, [window("a", 0, 1), window("a", 10, 5)]);
}

#[test]
fn a_record_exactly_on_the_watermark_is_on_time() {
    let events = [event(1, 12, "a", 1), event(2, 7, "a", 2)];
    let outcome = aggregate(&events, 10, 5);
    assert_eq!(outcome.late, 0);
    assert_eq!(outcome.windows, [window("a", 0, 2), window("a", 10, 1)]);
}

#[test]
fn zero_allowed_lateness_makes_any_drop_in_event_time_late() {
    let events = [
        event(1, 10, "a", 1),
        event(2, 9, "a", 2),
        event(3, 10, "a", 3),
    ];
    let outcome = aggregate(&events, 10, 0);
    assert_eq!(outcome.late, 1);
    assert_eq!(outcome.watermark, 10);
    assert_eq!(outcome.windows, [window("a", 10, 4)]);
}

#[test]
fn keys_aggregate_in_separate_windows_and_windows_sort_by_key() {
    let events = [
        event(1, 1, "b", 1),
        event(2, 2, "a", 2),
        event(3, 3, "a", 3),
        event(4, 4, "b", 4),
    ];
    let outcome = aggregate(&events, 10, 10);
    assert_eq!(outcome.windows, [window("a", 0, 5), window("b", 0, 5)]);
}
