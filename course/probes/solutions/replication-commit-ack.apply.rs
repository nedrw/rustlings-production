//! probe = "replication/commit-ack@apply"
//! title = "Async acknowledges on the log; sync waits for every replica; no replica refuses sync"
//! hint = "Append the record first; Async returns the LSN and leaves replicas alone; Sync returns NoReplica { lsn } when there are none, otherwise advances every replica to the LSN."
//!
//! Step `repl/1.3-commit-ack` makes the commit mode the durability promise: an asynchronous
//! commit is acknowledged as soon as the primary's log holds the record, while a synchronous
//! commit waits for every replica and refuses to promise durability when there is none.
//!
//! ## What you write
//!
//! [`commit`] — append `op` to the log helper, then:
//! * `Async`: answer the new LSN and do not touch the replicas;
//! * `Sync`: if there are no replicas, return `CommitError::NoReplica { lsn }` (the record stays
//!   in the log); otherwise set every replica's applied LSN to the new LSN and answer it.
//!
//! ## What the tests ask
//!
//! Async acknowledges without waiting; sync advances every replica; a sync commit with no
//! replica is refused and the record stays in the log; a sync commit catches a lagging replica
//! up; async commits leave a tail; and a second sync commit advances from the first.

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
    /// Remove `key`.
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

/// Append `op`, giving it the next LSN from 1 (given).
pub fn append(records: &mut Vec<Record>, op: Op) -> u64 {
    let lsn = records
        .last()
        .map_or(1, |record| record.lsn.saturating_add(1));
    records.push(Record { lsn, op });
    lsn
}

/// A replica reduced to its applied LSN (the log helper and LSN are all this probe needs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replica {
    /// The last LSN the replica has applied.
    pub applied: u64,
}

impl Replica {
    /// A replica that has applied nothing.
    #[must_use]
    pub fn new() -> Self {
        Self { applied: 0 }
    }
}

/// How long a commit waits before it is acknowledged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Answer as soon as the primary's log holds the record.
    Async,
    /// Wait until every replica handed to the commit has applied the record.
    Sync,
}

/// Why a commit was not acknowledged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitError {
    /// A synchronous commit had no replica to wait for; the record is in the log at `lsn`.
    NoReplica {
        /// The LSN the unacknowledged record was appended at.
        lsn: u64,
    },
}

/// Append `op` and acknowledge it according to `mode`; answer the new LSN.
///
/// # Errors
///
/// [`CommitError::NoReplica`] when `mode` is `Sync` and `replicas` is empty.
pub fn commit(
    records: &mut Vec<Record>,
    replicas: &mut [Replica],
    op: Op,
    mode: Mode,
) -> Result<u64, CommitError> {
    let lsn = append(records, op);
    match mode {
        Mode::Async => Ok(lsn),
        Mode::Sync => {
            if replicas.is_empty() {
                return Err(CommitError::NoReplica { lsn });
            }
            for replica in replicas {
                replica.applied = lsn;
            }
            Ok(lsn)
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

    #[test]
    fn async_acknowledges_without_waiting_for_a_replica() {
        let mut records = Vec::new();
        let mut replicas = [Replica::new()];
        let lsn = commit(&mut records, &mut replicas, put("a", "1"), Mode::Async).expect("async");
        assert_eq!(lsn, 1);
        assert_eq!(replicas[0].applied, 0);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].lsn, 1);
    }

    #[test]
    fn sync_waits_until_every_replica_has_applied() {
        let mut records = Vec::new();
        let mut replicas = [Replica::new(), Replica::new()];
        let lsn = commit(&mut records, &mut replicas, put("a", "1"), Mode::Sync).expect("sync");
        assert_eq!(lsn, 1);
        for replica in &replicas {
            assert_eq!(replica.applied, 1);
        }
    }

    #[test]
    fn a_sync_commit_with_no_replica_is_refused_and_the_record_stays_in_the_log() {
        let mut records = Vec::new();
        let mut replicas: Vec<Replica> = Vec::new();
        let error =
            commit(&mut records, &mut replicas, put("a", "1"), Mode::Sync).expect_err("refused");
        assert_eq!(error, CommitError::NoReplica { lsn: 1 });
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].lsn, 1);
    }

    #[test]
    fn a_sync_commit_catches_a_lagging_replica_up() {
        let mut records = Vec::new();
        let mut replicas = [Replica::new()];
        commit(&mut records, &mut replicas, put("a", "1"), Mode::Async).expect("async");
        commit(&mut records, &mut replicas, put("b", "2"), Mode::Async).expect("async");
        assert_eq!(replicas[0].applied, 0);
        let lsn = commit(&mut records, &mut replicas, put("c", "3"), Mode::Sync).expect("sync");
        assert_eq!(lsn, 3);
        assert_eq!(replicas[0].applied, 3);
    }

    #[test]
    fn async_commits_leave_a_tail_the_replica_does_not_have() {
        let mut records = Vec::new();
        let mut replicas = [Replica::new()];
        for index in 0..3 {
            commit(
                &mut records,
                &mut replicas,
                put("k", &index.to_string()),
                Mode::Async,
            )
            .expect("async");
        }
        assert_eq!(replicas[0].applied, 0);
        let lsn = commit(&mut records, &mut replicas, put("d", "4"), Mode::Sync).expect("sync");
        assert_eq!(lsn, 4);
        assert_eq!(replicas[0].applied, 4);
    }

    #[test]
    fn a_second_sync_commit_advances_from_the_first() {
        let mut records = Vec::new();
        let mut replicas = [Replica::new()];
        let first = commit(&mut records, &mut replicas, put("a", "1"), Mode::Sync).expect("first");
        let second =
            commit(&mut records, &mut replicas, put("b", "2"), Mode::Sync).expect("second");
        assert_eq!((first, second), (1, 2));
        assert_eq!(replicas[0].applied, 2);
    }
}
