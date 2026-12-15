//! What `etl/1.2-transform` has to be true about.

use etl::Input;
use etl::transform::clean;

fn input(offset: u64, event_time: u64, key: &str, value: i64) -> Input {
    Input {
        offset,
        event_time,
        key: key.to_owned(),
        value,
    }
}

#[test]
fn valid_records_become_events_in_order_with_normalized_keys() {
    let records = [input(1, 10, "  Alpha ", 5), input(2, 11, "BETA", 7)];
    let cleaned = clean(&records);
    assert!(cleaned.rejected.is_empty());
    assert_eq!(cleaned.events.len(), 2);
    assert_eq!(cleaned.events[0].offset, 1);
    assert_eq!(cleaned.events[0].event_time, 10);
    assert_eq!(cleaned.events[0].key, "alpha");
    assert_eq!(cleaned.events[0].value, 5);
    assert_eq!(cleaned.events[1].offset, 2);
    assert_eq!(cleaned.events[1].key, "beta");
    assert_eq!(cleaned.events[1].value, 7);
}

#[test]
fn an_empty_or_whitespace_key_goes_to_dead_letters() {
    let records = [
        input(1, 1, "", 1),
        input(2, 1, "   ", 2),
        input(3, 1, "ok", 3),
    ];
    let cleaned = clean(&records);
    assert_eq!(cleaned.events.len(), 1);
    assert_eq!(cleaned.events[0].offset, 3);
    assert_eq!(cleaned.events[0].key, "ok");
    assert_eq!(cleaned.rejected.len(), 2);
    assert_eq!(cleaned.rejected[0].offset, 1);
    assert!(cleaned.rejected[0].reason.contains("key"));
    assert_eq!(cleaned.rejected[1].offset, 2);
    assert!(cleaned.rejected[1].reason.contains("key"));
}

#[test]
fn a_negative_value_goes_to_dead_letters() {
    let records = [input(1, 1, "a", -1), input(2, 1, "b", 0)];
    let cleaned = clean(&records);
    assert_eq!(cleaned.events.len(), 1);
    assert_eq!(cleaned.events[0].offset, 2);
    assert_eq!(cleaned.events[0].value, 0);
    assert_eq!(cleaned.rejected.len(), 1);
    assert_eq!(cleaned.rejected[0].offset, 1);
    assert!(cleaned.rejected[0].reason.contains("negative"));
}

#[test]
fn rejections_keep_input_order_and_good_records_survive_around_them() {
    let records = [
        input(1, 1, "a", 1),
        input(2, 1, "", 2),
        input(3, 1, "b", -3),
        input(4, 1, "c", 4),
    ];
    let cleaned = clean(&records);
    let event_offsets: Vec<u64> = cleaned.events.iter().map(|event| event.offset).collect();
    assert_eq!(event_offsets, [1, 4]);
    let rejected_offsets: Vec<u64> = cleaned
        .rejected
        .iter()
        .map(|rejected| rejected.offset)
        .collect();
    assert_eq!(rejected_offsets, [2, 3]);
}

#[test]
fn an_empty_page_cleans_to_nothing() {
    let cleaned = clean(&[]);
    assert!(cleaned.events.is_empty());
    assert!(cleaned.rejected.is_empty());
}

#[test]
fn all_bad_records_leave_no_events() {
    let records = [input(1, 1, "", 1), input(2, 1, "a", -1)];
    let cleaned = clean(&records);
    assert!(cleaned.events.is_empty());
    assert_eq!(cleaned.rejected.len(), 2);
}
