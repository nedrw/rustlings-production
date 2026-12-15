//! probe = "etl/backfill@apply"
//! title = "A backfill builds a shadow sink, validates its row count, and only then swaps"
//! hint = "Use the given shadow() for the inclusive range; if its row count differs from expected_rows return ValidationFailed without touching live; otherwise load a fresh sink and replace live."
//!
//! Step `etl/1.6-backfill` reprocesses a source range into a shadow table and swaps it into the
//! live table only after validation passes. This probe gives the shadow builder and the sink and
//! asks for [`run`].
//!
//! ## What you write
//!
//! [`run`] — build the windows with `shadow(records, from, to, window_size, allowed_lateness)`;
//! * when the number of windows differs from `expected_rows`, answer
//!   `Err(BackfillError::ValidationFailed { expected, actual })` and leave `live` untouched;
//! * otherwise load a fresh `Sink` with the windows, assign it to `live`, and answer
//!   `Ok(Report { rows: actual })`.
//!
//! ## What the tests ask
//!
//! A validated backfill replaces the live sink; a mismatch leaves live untouched; rerunning the
//! same backfill is idempotent; the range includes both ends; and bad rows are skipped by the
//! shadow builder.

use std::collections::BTreeMap;

/// One input record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// The source offset.
    pub offset: u64,
    /// The event time.
    pub event_time: u64,
    /// The record's key.
    pub key: String,
    /// The record's signed value.
    pub value: i64,
}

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

/// A sink table keyed by `(key, window start)`.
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

    /// Upsert every window in order (given).
    pub fn load(&mut self, windows: &[Window]) {
        for window in windows {
            self.rows
                .insert((window.key.clone(), window.start), window.total);
        }
    }
}

/// Build the shadow's windows for `from..=to` (given: cleaning and watermark aggregation).
#[must_use]
pub fn shadow(
    records: &[Input],
    from: u64,
    to: u64,
    window_size: u64,
    allowed_lateness: u64,
) -> Vec<Window> {
    let size = window_size.max(1);
    let mut max_event_time = 0u64;
    let mut totals: BTreeMap<(String, u64), i64> = BTreeMap::new();
    for record in records
        .iter()
        .filter(|record| record.offset >= from && record.offset <= to)
    {
        let key = record.key.trim().to_ascii_lowercase();
        if key.is_empty() || record.value < 0 {
            continue;
        }
        max_event_time = max_event_time.max(record.event_time);
        let watermark = max_event_time.saturating_sub(allowed_lateness);
        if record.event_time < watermark {
            continue;
        }
        let start = record.event_time - (record.event_time % size);
        *totals.entry((key, start)).or_insert(0) += record.value;
    }
    totals
        .into_iter()
        .map(|((key, start), total)| Window { key, start, total })
        .collect()
}

/// What a successful backfill produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// How many rows the shadow held and the live table now holds.
    pub rows: usize,
}

/// Why a backfill did not swap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackfillError {
    /// The shadow's row count did not match the expected count; `live` was untouched.
    ValidationFailed {
        /// The expected row count.
        expected: usize,
        /// The actual row count.
        actual: usize,
    },
}

/// Backfill `live` from the inclusive record range `from..=to`.
///
/// # Errors
///
/// [`BackfillError::ValidationFailed`] when the shadow's row count differs from `expected_rows`.
pub fn run(
    live: &mut Sink,
    records: &[Input],
    from: u64,
    to: u64,
    window_size: u64,
    allowed_lateness: u64,
    expected_rows: usize,
) -> Result<Report, BackfillError> {
    let windows = shadow(records, from, to, window_size, allowed_lateness);
    let actual = windows.len();
    if actual != expected_rows {
        return Err(BackfillError::ValidationFailed {
            expected: expected_rows,
            actual,
        });
    }
    let mut shadow_sink = Sink::new();
    shadow_sink.load(&windows);
    *live = shadow_sink;
    Ok(Report { rows: actual })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_validation_mismatch_leaves_live_untouched() {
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
        let after_first = live.clone();
        let second = run(&mut live, &records, 1, 6, 10, 5, 2).expect("second");
        assert_eq!(second, first);
        assert_eq!(live, after_first);
        assert_eq!(live.get("a", 0), Some(3));
        assert_eq!(live.get("a", 10), Some(12));
    }

    #[test]
    fn the_range_includes_both_ends() {
        let mut live = Sink::new();
        let report = run(&mut live, &source(), 2, 2, 10, 5, 1).expect("single offset");
        assert_eq!(report.rows, 1);
        assert_eq!(live.len(), 1);
        assert_eq!(live.get("a", 0), Some(2));
        assert_eq!(live.get("a", 10), None);
    }

    #[test]
    fn bad_rows_are_skipped_by_the_shadow_builder() {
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
}
