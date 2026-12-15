//! probe = "etl/watermark@apply"
//! title = "Tumbling windows by event time, a watermark, and the records that arrive late"
//! hint = "Start = event_time - event_time % window_size; watermark = max event time seen - allowed lateness; below the watermark is late, equal is on time; sort by key then start."
//!
//! Step `etl/1.3-watermark` separates event time from arrival order: events sum into tumbling
//! windows, a watermark moves with the highest event time seen minus allowed lateness, and
//! records below it are counted as late instead of entering a window.
//!
//! ## What you write
//!
//! [`aggregate`] — scan events in order:
//! * raise the maximum event time with the current event;
//! * `watermark = max.saturating_sub(allowed_lateness)`;
//! * if `event_time < watermark`, count it as late and skip it;
//! * otherwise add the value to the `(key, start)` window where
//!   `start = event_time - event_time % window_size.max(1)`;
//! * answer the windows sorted by key then start, the late count and the final watermark.
//!
//! ## What the tests ask
//!
//! An empty stream has no windows and a zero watermark; events sum into sorted tumbling windows;
//! a record below the watermark is late and counted; a record exactly on the watermark is on
//! time; zero allowed lateness makes any drop in event time late; and keys aggregate separately.

/// A clean event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// The source offset.
    pub offset: u64,
    /// When the event happened.
    pub event_time: u64,
    /// The event's key.
    pub key: String,
    /// The event's value.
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

/// What one aggregation pass produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The windows, sorted by key then start.
    pub windows: Vec<Window>,
    /// How many events arrived below the watermark.
    pub late: u64,
    /// The final watermark.
    pub watermark: u64,
}

/// Sum `events` into tumbling windows, counting events below the watermark.
#[must_use]
pub fn aggregate(events: &[Event], window_size: u64, allowed_lateness: u64) -> Outcome {
    let size = window_size.max(1);
    let mut max_event_time = 0u64;
    let mut late = 0u64;
    let mut totals: std::collections::BTreeMap<(String, u64), i64> =
        std::collections::BTreeMap::new();
    for event in events {
        max_event_time = max_event_time.max(event.event_time);
        let watermark = max_event_time.saturating_sub(allowed_lateness);
        if event.event_time < watermark {
            late += 1;
            continue;
        }
        let start = event.event_time - (event.event_time % size);
        *totals.entry((event.key.clone(), start)).or_insert(0) += event.value;
    }
    let windows = totals
        .into_iter()
        .map(|((key, start), total)| Window { key, start, total })
        .collect();
    Outcome {
        windows,
        late,
        watermark: max_event_time.saturating_sub(allowed_lateness),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn events_sum_into_sorted_tumbling_windows() {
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
    fn keys_aggregate_separately_and_sort_by_key() {
        let events = [
            event(1, 1, "b", 1),
            event(2, 2, "a", 2),
            event(3, 3, "a", 3),
            event(4, 4, "b", 4),
        ];
        let outcome = aggregate(&events, 10, 10);
        assert_eq!(outcome.windows, [window("a", 0, 5), window("b", 0, 5)]);
    }
}
