//! probe = "replication/log-replay@apply"
//! title = "A write is a log record, and replaying a prefix rebuilds the state"
//! hint = "Assign LSNs from 1, apply records in order, stop at the target LSN (inclusive), and treat a delete of a missing key as a no-op."
//!
//! Step `repl/1.1-log-replay` makes the write-ahead log the source of truth: a write is an `Op`,
//! `append` gives it the next log sequence number, and a prefix replay rebuilds the state at that
//! LSN.
//!
//! ## What you write
//!
//! * [`append`] — assign `last + 1` (from 1) and push the record, answering its LSN;
//! * [`since`] — the records strictly after `after_lsn`;
//! * [`replay_through`] — apply records with `lsn <= up_to` in order and answer the state.
//!
//! ## What the tests ask
//!
//! An empty log replays nothing; appends are consecutive from 1; replay applies puts and deletes
//! in order; prefixes include the target LSN; `since` is strictly after; and deleting a missing
//! key is a no-op.

use std::collections::BTreeMap;

/// One write in the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// Store `value` under `key`.
    Put {
        /// The key to write.
        key: String,
        /// The value to store.
        value: String,
    },
    /// Remove `key`; deleting a missing key is a no-op.
    Delete {
        /// The key to remove.
        key: String,
    },
}

/// One log record: its LSN and the write at it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The log sequence number, from 1.
    pub lsn: u64,
    /// The write.
    pub op: Op,
}

/// Append `op` and answer the LSN it was assigned.
pub fn append(records: &mut Vec<Record>, op: Op) -> u64 {
    let lsn = records
        .last()
        .map_or(1, |record| record.lsn.saturating_add(1));
    records.push(Record { lsn, op });
    lsn
}

/// The records with `lsn > after_lsn`, in order.
#[must_use]
pub fn since(records: &[Record], after_lsn: u64) -> Vec<Record> {
    records
        .iter()
        .filter(|record| record.lsn > after_lsn)
        .cloned()
        .collect()
}

/// Replay records with `lsn <= up_to` in order into the state they produce.
#[must_use]
pub fn replay_through(records: &[Record], up_to: u64) -> BTreeMap<String, String> {
    let mut state = BTreeMap::new();
    for record in records.iter().filter(|record| record.lsn <= up_to) {
        match &record.op {
            Op::Put { key, value } => {
                state.insert(key.clone(), value.clone());
            }
            Op::Delete { key } => {
                state.remove(key);
            }
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(key: &str, value: &str) -> Op {
        Op::Put {
            key: key.to_owned(),
            value: value.to_owned(),
        }
    }

    fn delete(key: &str) -> Op {
        Op::Delete {
            key: key.to_owned(),
        }
    }

    #[test]
    fn an_empty_log_replays_nothing() {
        let records: Vec<Record> = Vec::new();
        assert!(replay_through(&records, 0).is_empty());
        assert!(replay_through(&records, 9).is_empty());
        assert!(since(&records, 0).is_empty());
    }

    #[test]
    fn appends_are_consecutive_from_one() {
        let mut records = Vec::new();
        assert_eq!(append(&mut records, put("a", "1")), 1);
        assert_eq!(append(&mut records, put("b", "2")), 2);
        assert_eq!(append(&mut records, delete("a")), 3);
        let lsns: Vec<u64> = records.iter().map(|record| record.lsn).collect();
        assert_eq!(lsns, [1, 2, 3]);
    }

    #[test]
    fn replay_applies_puts_and_deletes_in_order() {
        let mut records = Vec::new();
        append(&mut records, put("a", "1"));
        append(&mut records, put("b", "2"));
        append(&mut records, put("a", "3"));
        append(&mut records, delete("b"));
        let state = replay_through(&records, 4);
        assert_eq!(state.len(), 1);
        assert_eq!(state.get("a").map(String::as_str), Some("3"));
    }

    #[test]
    fn prefixes_include_the_target_lsn() {
        let mut records = Vec::new();
        append(&mut records, put("a", "1"));
        append(&mut records, put("a", "2"));
        append(&mut records, put("b", "3"));
        assert!(replay_through(&records, 0).is_empty());
        assert_eq!(
            replay_through(&records, 1).get("a").map(String::as_str),
            Some("1")
        );
        assert_eq!(
            replay_through(&records, 2).get("a").map(String::as_str),
            Some("2")
        );
        assert!(!replay_through(&records, 2).contains_key("b"));
        assert_eq!(replay_through(&records, 99), replay_through(&records, 3));
    }

    #[test]
    fn since_is_strictly_after() {
        let mut records = Vec::new();
        append(&mut records, put("a", "1"));
        append(&mut records, put("b", "2"));
        append(&mut records, put("c", "3"));
        let all: Vec<u64> = since(&records, 0).iter().map(|record| record.lsn).collect();
        assert_eq!(all, [1, 2, 3]);
        let tail: Vec<u64> = since(&records, 1).iter().map(|record| record.lsn).collect();
        assert_eq!(tail, [2, 3]);
        assert!(since(&records, 3).is_empty());
    }

    #[test]
    fn deleting_a_missing_key_is_a_no_op() {
        let mut records = Vec::new();
        append(&mut records, delete("ghost"));
        append(&mut records, put("a", "1"));
        append(&mut records, delete("ghost"));
        let state = replay_through(&records, 3);
        assert_eq!(state.len(), 1);
        assert_eq!(state.get("a").map(String::as_str), Some("1"));
    }
}
