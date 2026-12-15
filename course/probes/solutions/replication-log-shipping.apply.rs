//! probe = "replication/log-shipping@apply"
//! title = "A replica applies the log prefix in order and reports its lag"
//! hint = "Apply only records after the replica's LSN and up to the target (clamped to the last LSN); a same or older target is a no-op; lag is last minus applied, saturating at zero."
//!
//! Step `repl/1.2-log-shipping` gives a replica no write path: it applies the primary's log
//! prefix in order and knows how far behind it is. This probe provides the log helpers and asks
//! for [`Replica`].
//!
//! ## What you write
//!
//! * [`Replica::apply_through`] — apply records with `lsn()` < LSN ≤ `up_to`, clamped to the
//!   log's last LSN, and answer the new applied LSN (a no-op for a target at or below it);
//! * [`Replica::lag`] — the primary's last LSN minus the applied LSN, saturating at zero;
//! * [`Replica::restore`] — start from a snapshot's state and LSN;
//! * [`Replica::lsn`] / [`Replica::get`] — the applied position and a key's value.
//!
//! ## What the tests ask
//!
//! A fresh replica is at zero and behind the whole log; applying stops at the target, clamps past
//! the end, and is a no-op for older targets; incremental apply equals a one-shot replay; and a
//! restored replica starts at the snapshot LSN and applies only the tail.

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

/// One log record: its LSN and the write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The log sequence number, from 1.
    pub lsn: u64,
    /// The write.
    pub op: Op,
}

/// Replay the prefix through `up_to` (given, so the exercise stays about the replica).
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

/// A read replica: the LSN it has applied and the state that prefix produces.
#[allow(dead_code)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Replica {
    lsn: u64,
    state: BTreeMap<String, String>,
}

impl Replica {
    /// An empty replica that has applied nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A replica at `lsn` holding `state`.
    #[must_use]
    pub fn restore(lsn: u64, state: BTreeMap<String, String>) -> Self {
        Self { lsn, state }
    }

    /// The applied LSN.
    #[must_use]
    pub fn lsn(&self) -> u64 {
        self.lsn
    }

    /// The value for `key`, if any.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<String> {
        self.state.get(key).cloned()
    }

    /// Apply the missing prefix through `up_to`; answer the new applied LSN.
    pub fn apply_through(&mut self, records: &[Record], up_to: u64) -> u64 {
        let last = records.last().map_or(0, |record| record.lsn);
        let target = up_to.min(last);
        if target <= self.lsn {
            return self.lsn;
        }
        for record in records {
            if record.lsn <= self.lsn {
                continue;
            }
            if record.lsn > target {
                break;
            }
            match &record.op {
                Op::Put { key, value } => {
                    self.state.insert(key.clone(), value.clone());
                }
                Op::Delete { key } => {
                    self.state.remove(key);
                }
            }
            self.lsn = record.lsn;
        }
        self.lsn
    }

    /// How far behind the primary's log the replica is.
    #[must_use]
    pub fn lag(&self, records: &[Record]) -> u64 {
        let last = records.last().map_or(0, |record| record.lsn);
        last.saturating_sub(self.lsn)
    }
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

    fn log() -> Vec<Record> {
        vec![
            Record {
                lsn: 1,
                op: put("a", "1"),
            },
            Record {
                lsn: 2,
                op: put("b", "2"),
            },
            Record {
                lsn: 3,
                op: put("a", "3"),
            },
            Record {
                lsn: 4,
                op: delete("b"),
            },
        ]
    }

    fn same_state(replica: &Replica, expected: &BTreeMap<String, String>) -> bool {
        expected
            .iter()
            .all(|(key, value)| replica.get(key).as_deref() == Some(value.as_str()))
            && expected.len() == replica_state_len(replica)
    }

    fn replica_state_len(replica: &Replica) -> usize {
        let mut count = 0;
        for key in ["a", "b", "c"] {
            if replica.get(key).is_some() {
                count += 1;
            }
        }
        count
    }

    #[test]
    fn a_fresh_replica_is_at_zero_and_behind_the_whole_log() {
        let records = log();
        let replica = Replica::new();
        assert_eq!(replica.lsn(), 0);
        assert_eq!(replica.get("a"), None);
        assert_eq!(replica.lag(&records), 4);
    }

    #[test]
    fn applying_stops_at_the_target() {
        let records = log();
        let mut replica = Replica::new();
        assert_eq!(replica.apply_through(&records, 2), 2);
        assert_eq!(replica.get("a"), Some("1".to_owned()));
        assert_eq!(replica.get("b"), Some("2".to_owned()));
        assert_eq!(replica.lag(&records), 2);
    }

    #[test]
    fn applying_past_the_end_clamps_to_the_last_lsn() {
        let records = log();
        let mut replica = Replica::new();
        assert_eq!(replica.apply_through(&records, 99), 4);
        assert_eq!(replica.lsn(), 4);
        assert_eq!(replica.get("a"), Some("3".to_owned()));
        assert_eq!(replica.get("b"), None);
        assert_eq!(replica.lag(&records), 0);
    }

    #[test]
    fn applying_the_same_or_an_older_target_is_a_no_op() {
        let records = log();
        let mut replica = Replica::new();
        assert_eq!(replica.apply_through(&records, 3), 3);
        assert_eq!(replica.apply_through(&records, 3), 3);
        assert_eq!(replica.apply_through(&records, 1), 3);
        assert_eq!(replica.get("a"), Some("3".to_owned()));
    }

    #[test]
    fn incremental_apply_equals_a_one_shot_replay() {
        let records = log();
        let mut replica = Replica::new();
        assert_eq!(replica.apply_through(&records, 1), 1);
        assert_eq!(replica.get("a"), Some("1".to_owned()));
        assert_eq!(replica.apply_through(&records, 4), 4);
        assert_eq!(replica.lsn(), 4);
        assert!(same_state(&replica, &replay_through(&records, 4)));
    }

    #[test]
    fn a_restored_replica_starts_from_the_snapshot_and_applies_the_tail() {
        let records = log();
        let snapshot = replay_through(&records, 2);
        let mut replica = Replica::restore(2, snapshot.clone());
        assert_eq!(replica.lsn(), 2);
        assert!(same_state(&replica, &snapshot));
        assert_eq!(replica.apply_through(&records, 2), 2);
        assert_eq!(replica.apply_through(&records, 4), 4);
        assert_eq!(replica.lsn(), 4);
        assert!(same_state(&replica, &replay_through(&records, 4)));
    }
}
