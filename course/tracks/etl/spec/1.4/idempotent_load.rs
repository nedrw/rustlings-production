//! What `etl/1.4-idempotent-load` has to be true about.

use etl::load::{LoadReport, Sink};
use etl::watermark::Window;

fn window(key: &str, start: u64, total: i64) -> Window {
    Window {
        key: key.to_owned(),
        start,
        total,
    }
}

#[test]
fn an_empty_sink_has_no_rows() {
    let sink = Sink::new();
    assert!(sink.is_empty());
    assert_eq!(sink.len(), 0);
    assert_eq!(sink.get("a", 0), None);
}

#[test]
fn loading_new_windows_inserts_rows() {
    let mut sink = Sink::new();
    let report = sink.load(&[window("a", 0, 5), window("b", 10, 7)]);
    assert_eq!(
        report,
        LoadReport {
            inserted: 2,
            updated: 0,
        }
    );
    assert!(!sink.is_empty());
    assert_eq!(sink.len(), 2);
    assert_eq!(sink.get("a", 0), Some(5));
    assert_eq!(sink.get("b", 10), Some(7));
    assert_eq!(sink.get("a", 10), None);
}

#[test]
fn replaying_the_same_windows_changes_nothing() {
    let mut sink = Sink::new();
    let windows = [window("a", 0, 5), window("b", 10, 7)];
    sink.load(&windows);
    let before = sink.clone();
    let report = sink.load(&windows);
    assert_eq!(
        report,
        LoadReport {
            inserted: 0,
            updated: 0,
        }
    );
    assert_eq!(sink, before);
}

#[test]
fn a_changed_value_updates_the_row_in_place() {
    let mut sink = Sink::new();
    sink.load(&[window("a", 0, 5)]);
    let report = sink.load(&[window("a", 0, 9)]);
    assert_eq!(
        report,
        LoadReport {
            inserted: 0,
            updated: 1,
        }
    );
    assert_eq!(sink.len(), 1);
    assert_eq!(sink.get("a", 0), Some(9));
}

#[test]
fn a_mixed_batch_inserts_updates_and_leaves_identical_rows_alone() {
    let mut sink = Sink::new();
    sink.load(&[window("a", 0, 5), window("b", 0, 6)]);
    let report = sink.load(&[window("a", 0, 5), window("b", 0, 7), window("c", 0, 8)]);
    assert_eq!(
        report,
        LoadReport {
            inserted: 1,
            updated: 1,
        }
    );
    assert_eq!(sink.len(), 3);
    assert_eq!(sink.get("a", 0), Some(5));
    assert_eq!(sink.get("b", 0), Some(7));
    assert_eq!(sink.get("c", 0), Some(8));
}

#[test]
fn duplicate_rows_in_one_batch_apply_in_order() {
    let mut sink = Sink::new();
    let report = sink.load(&[window("a", 0, 5), window("a", 0, 7)]);
    assert_eq!(
        report,
        LoadReport {
            inserted: 1,
            updated: 1,
        }
    );
    assert_eq!(sink.get("a", 0), Some(7));
    assert_eq!(sink.len(), 1);
}
