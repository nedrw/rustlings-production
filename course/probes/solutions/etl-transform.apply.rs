//! probe = "etl/transform@apply"
//! title = "Clean keys, keep order, and dead-letter empty keys and negative values"
//! hint = "Trim and lowercase each key; an empty key or a negative value is rejected with its offset and a reason naming the problem; zero is valid."
//!
//! Step `etl/1.2-transform` is the pure middle of a pipeline: input records become clean events
//! plus a dead letter list with offsets and reasons, in input order.
//!
//! ## What you write
//!
//! [`clean`] — for each record in order:
//! * `key = key.trim().to_ascii_lowercase()`;
//! * if the key is empty, reject it with reason `empty key` and its offset;
//! * else if `value < 0`, reject it with reason `negative value` and its offset;
//! * else emit an `Event` with offset, event time, normalized key and value.
//!
//! ## What the tests ask
//!
//! Valid records become events with normalized keys; empty and whitespace keys are dead-lettered;
//! negative values are dead-lettered while zero survives; both lists keep input order; and an
//! empty or all-bad page produces no events.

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

/// A clean event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// The source offset.
    pub offset: u64,
    /// The event time.
    pub event_time: u64,
    /// The normalized key.
    pub key: String,
    /// The value.
    pub value: i64,
}

/// A rejected record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    /// The source offset.
    pub offset: u64,
    /// Why it was rejected.
    pub reason: String,
}

/// What one pass produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clean {
    /// The clean events, in input order.
    pub events: Vec<Event>,
    /// The rejected records, in input order.
    pub rejected: Vec<Rejected>,
}

/// Clean `records`: normalize keys, dead-letter empty keys and negative values.
#[must_use]
pub fn clean(records: &[Input]) -> Clean {
    let mut clean = Clean::default();
    for record in records {
        let key = record.key.trim().to_ascii_lowercase();
        if key.is_empty() {
            clean.rejected.push(Rejected {
                offset: record.offset,
                reason: "empty key".to_owned(),
            });
        } else if record.value < 0 {
            clean.rejected.push(Rejected {
                offset: record.offset,
                reason: "negative value".to_owned(),
            });
        } else {
            clean.events.push(Event {
                offset: record.offset,
                event_time: record.event_time,
                key,
                value: record.value,
            });
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(offset: u64, key: &str, value: i64) -> Input {
        Input {
            offset,
            event_time: offset * 10,
            key: key.to_owned(),
            value,
        }
    }

    #[test]
    fn valid_records_become_events_with_normalized_keys() {
        let cleaned = clean(&[input(1, "  Alpha ", 5), input(2, "BETA", 7)]);
        assert!(cleaned.rejected.is_empty());
        assert_eq!(cleaned.events.len(), 2);
        assert_eq!(cleaned.events[0].key, "alpha");
        assert_eq!(cleaned.events[0].offset, 1);
        assert_eq!(cleaned.events[0].event_time, 10);
        assert_eq!(cleaned.events[0].value, 5);
        assert_eq!(cleaned.events[1].key, "beta");
    }

    #[test]
    fn empty_and_whitespace_keys_are_dead_lettered() {
        let cleaned = clean(&[input(1, "", 1), input(2, "   ", 2), input(3, "ok", 3)]);
        assert_eq!(cleaned.events.len(), 1);
        assert_eq!(cleaned.events[0].offset, 3);
        assert_eq!(cleaned.rejected.len(), 2);
        assert_eq!(cleaned.rejected[0].offset, 1);
        assert!(cleaned.rejected[0].reason.contains("key"));
        assert_eq!(cleaned.rejected[1].offset, 2);
        assert!(cleaned.rejected[1].reason.contains("key"));
    }

    #[test]
    fn negative_values_are_dead_lettered_and_zero_survives() {
        let cleaned = clean(&[input(1, "a", -1), input(2, "b", 0)]);
        assert_eq!(cleaned.events.len(), 1);
        assert_eq!(cleaned.events[0].offset, 2);
        assert_eq!(cleaned.events[0].value, 0);
        assert_eq!(cleaned.rejected.len(), 1);
        assert_eq!(cleaned.rejected[0].offset, 1);
        assert!(cleaned.rejected[0].reason.contains("negative"));
    }

    #[test]
    fn both_lists_keep_input_order() {
        let cleaned = clean(&[
            input(1, "a", 1),
            input(2, "", 2),
            input(3, "b", -3),
            input(4, "c", 4),
        ]);
        assert_eq!(
            cleaned
                .events
                .iter()
                .map(|event| event.offset)
                .collect::<Vec<_>>(),
            [1, 4]
        );
        assert_eq!(
            cleaned
                .rejected
                .iter()
                .map(|rejected| rejected.offset)
                .collect::<Vec<_>>(),
            [2, 3]
        );
    }

    #[test]
    fn an_empty_page_cleans_to_nothing() {
        let cleaned = clean(&[]);
        assert!(cleaned.events.is_empty());
        assert!(cleaned.rejected.is_empty());
    }

    #[test]
    fn an_all_bad_page_has_no_events() {
        let cleaned = clean(&[input(1, "", 1), input(2, "a", -1)]);
        assert!(cleaned.events.is_empty());
        assert_eq!(cleaned.rejected.len(), 2);
    }
}
