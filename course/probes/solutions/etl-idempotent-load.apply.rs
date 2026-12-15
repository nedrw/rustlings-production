//! probe = "etl/idempotent-load@apply"
//! title = "Upsert by (key, window start): replay inserts and updates nothing"
//! hint = "A new (key, start) inserts; an existing row with a different value updates; an identical value changes nothing; count only rows that changed."
//!
//! Step `etl/1.4-idempotent-load` makes loading safe to repeat: the sink is keyed by
//! `(key, window start)`, and loading is an upsert that reports inserts and changed values.
//!
//! ## What you write
//!
//! * [`Sink::load`] — process windows in order: absent row → insert; existing row with a
//!   different value → update; existing row with the same value → nothing;
//! * [`Sink::get`], [`Sink::len`], [`Sink::is_empty`] — the stored value, distinct row count, and
//!   emptiness.
//!
//! ## What the tests ask
//!
//! An empty sink has no rows; new windows insert; replaying the same windows reports zero
//! inserts and zero updates; a changed value updates in place; a mixed batch counts only
//! changes; and duplicates in one batch apply in order.

use std::collections::BTreeMap;

/// One tumbling window's aggregate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    /// The key the window belongs to.
    pub key: String,
    /// The window's first event-time unit.
    pub start: u64,
    /// The sum of the values in the window.
    pub total: i64,
}

/// What one load call changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadReport {
    /// Rows that did not exist before.
    pub inserted: usize,
    /// Rows whose stored value changed.
    pub updated: usize,
}

/// A sink table keyed by `(key, window start)`.
#[allow(dead_code)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sink {
    rows: BTreeMap<(String, u64), i64>,
}

impl Sink {
    /// An empty sink.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many rows the sink holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// `true` when the sink holds no row.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The value stored for `(key, start)`.
    #[must_use]
    pub fn get(&self, key: &str, start: u64) -> Option<i64> {
        self.rows.get(&(key.to_owned(), start)).copied()
    }

    /// Upsert every window in order; answer the inserts and value changes.
    pub fn load(&mut self, windows: &[Window]) -> LoadReport {
        let mut report = LoadReport::default();
        for window in windows {
            let row = (window.key.clone(), window.start);
            match self.rows.get(&row) {
                Some(existing) if *existing == window.total => {}
                Some(_) => {
                    self.rows.insert(row, window.total);
                    report.updated += 1;
                }
                None => {
                    self.rows.insert(row, window.total);
                    report.inserted += 1;
                }
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_mixed_batch_counts_only_changes() {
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
}
