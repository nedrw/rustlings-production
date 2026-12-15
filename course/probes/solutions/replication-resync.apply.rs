//! probe = "replication/resync@apply"
//! title = "Catch up from the log, restore from a snapshot below the horizon, refuse divergence"
//! hint = "Check ahead first (Diverged, untouched), then equal LSN (UpToDate), then below retained_from (restore from snapshot + tail), otherwise CatchUp from the current LSN to the last."
//!
//! Step `repl/1.6-resync` brings a returning replica back in line with the new primary: catch up
//! from the retained log, restore from a snapshot when the gap is gone, or refuse a replica that
//! is ahead of the new primary.
//!
//! ## What you write
//!
//! [`resync`] — the replica and log helpers are given; return:
//! * `Resync::Diverged { replica_lsn, primary_lsn }` and leave the replica untouched when the
//!   replica is ahead of the log's last LSN;
//! * `Resync::UpToDate` when the LSNs are equal;
//! * `Resync::Restored { snapshot_lsn, previous_lsn }` when the replica's LSN is below
//!   `retained_from`: replace it with `Replica::restore(snapshot.lsn, snapshot.state.clone())`,
//!   then apply through the log's last LSN;
//! * `Resync::CatchUp { from_lsn, to_lsn }` otherwise, applying through the log's last LSN.
//!
//! ## What the tests ask
//!
//! An up-to-date replica needs nothing; one at the horizon catches up from the log; one below the
//! horizon is restored from a snapshot then catches up; a diverged replica is refused and left
//! untouched; and a diverged replica can be reset from a snapshot and caught up.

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

/// Replay the prefix through `up_to` (given).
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

/// A replica, given so the exercise stays about the resync decision.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Replica {
    lsn: u64,
    state: BTreeMap<String, String>,
}

impl Replica {
    /// An empty replica.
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

    /// The replica's state.
    #[must_use]
    pub fn state(&self) -> &BTreeMap<String, String> {
        &self.state
    }

    /// A key's value, cloned.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<String> {
        self.state.get(key).cloned()
    }

    /// Apply the missing prefix through `up_to` (clamped to the last LSN); answer the new LSN.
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
}

/// A base backup: the state the primary had at `lsn`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// The LSN the state corresponds to.
    pub lsn: u64,
    /// The state at that LSN.
    pub state: BTreeMap<String, String>,
}

/// How a returning replica was brought in line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resync {
    /// The replica was already at the new primary's LSN.
    UpToDate,
    /// The replica was behind within the retained log and applied the tail.
    CatchUp {
        /// The LSN the replica started from.
        from_lsn: u64,
        /// The LSN it reached.
        to_lsn: u64,
    },
    /// The replica was below the retention horizon and was restored from a snapshot.
    Restored {
        /// The LSN the snapshot corresponded to.
        snapshot_lsn: u64,
        /// The LSN the replica had before it was replaced.
        previous_lsn: u64,
    },
    /// The replica was ahead of the new primary and is refused until reset.
    Diverged {
        /// The replica's LSN.
        replica_lsn: u64,
        /// The new primary's LSN.
        primary_lsn: u64,
    },
}

/// Bring `replica` in line with the new primary's log.
pub fn resync(
    replica: &mut Replica,
    records: &[Record],
    retained_from: u64,
    snapshot: &Snapshot,
) -> Resync {
    let primary_lsn = records.last().map_or(0, |record| record.lsn);
    if replica.lsn() > primary_lsn {
        return Resync::Diverged {
            replica_lsn: replica.lsn(),
            primary_lsn,
        };
    }
    if replica.lsn() == primary_lsn {
        return Resync::UpToDate;
    }
    if replica.lsn() < retained_from {
        let previous_lsn = replica.lsn();
        *replica = Replica::restore(snapshot.lsn, snapshot.state.clone());
        replica.apply_through(records, primary_lsn);
        Resync::Restored {
            snapshot_lsn: snapshot.lsn,
            previous_lsn,
        }
    } else {
        let from_lsn = replica.lsn();
        replica.apply_through(records, primary_lsn);
        Resync::CatchUp {
            from_lsn,
            to_lsn: replica.lsn(),
        }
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

    #[test]
    fn an_up_to_date_replica_needs_nothing() {
        let records = log();
        let mut replica = Replica::new();
        replica.apply_through(&records, 4);
        let snapshot = Snapshot {
            lsn: 4,
            state: replay_through(&records, 4),
        };
        assert_eq!(
            resync(&mut replica, &records, 1, &snapshot),
            Resync::UpToDate
        );
        assert_eq!(replica.lsn(), 4);
        assert_eq!(replica.state(), &replay_through(&records, 4));
    }

    #[test]
    fn a_replica_at_the_horizon_catches_up_from_the_log() {
        let records = log();
        let mut replica = Replica::new();
        replica.apply_through(&records, 1);
        let snapshot = Snapshot {
            lsn: 1,
            state: replay_through(&records, 1),
        };
        assert_eq!(
            resync(&mut replica, &records, 1, &snapshot),
            Resync::CatchUp {
                from_lsn: 1,
                to_lsn: 4,
            }
        );
        assert_eq!(replica.lsn(), 4);
        assert_eq!(replica.state(), &replay_through(&records, 4));
    }

    #[test]
    fn a_replica_below_the_horizon_is_restored_then_catches_up() {
        let records = log();
        let mut replica = Replica::new();
        replica.apply_through(&records, 1);
        let snapshot = Snapshot {
            lsn: 2,
            state: replay_through(&records, 2),
        };
        assert_eq!(
            resync(&mut replica, &records, 3, &snapshot),
            Resync::Restored {
                snapshot_lsn: 2,
                previous_lsn: 1,
            }
        );
        assert_eq!(replica.lsn(), 4);
        assert_eq!(replica.state(), &replay_through(&records, 4));
    }

    #[test]
    fn a_diverged_replica_is_refused_and_left_untouched() {
        let records = log();
        let mut old = Replica::restore(5, BTreeMap::from([("a".to_owned(), "unacked".to_owned())]));
        let snapshot = Snapshot {
            lsn: 4,
            state: replay_through(&records, 4),
        };
        assert_eq!(
            resync(&mut old, &records, 2, &snapshot),
            Resync::Diverged {
                replica_lsn: 5,
                primary_lsn: 4,
            }
        );
        assert_eq!(old.lsn(), 5);
        assert_eq!(old.get("a"), Some("unacked".to_owned()));
    }

    #[test]
    fn a_diverged_replica_can_be_reset_from_a_snapshot_and_caught_up() {
        let records = log();
        let snapshot = Snapshot {
            lsn: 2,
            state: replay_through(&records, 2),
        };
        let mut old = Replica::restore(9, BTreeMap::from([("a".to_owned(), "gone".to_owned())]));
        assert!(matches!(
            resync(&mut old, &records, 2, &snapshot),
            Resync::Diverged { .. }
        ));
        let mut reset = Replica::restore(snapshot.lsn, snapshot.state.clone());
        assert_eq!(
            resync(&mut reset, &records, 2, &snapshot),
            Resync::CatchUp {
                from_lsn: 2,
                to_lsn: 4,
            }
        );
        assert_eq!(reset.state(), &replay_through(&records, 4));
    }
}
