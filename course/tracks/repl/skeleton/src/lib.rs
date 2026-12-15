//! A primary-replica database: a write-ahead log, a replica that applies it, commits that wait
//! for an acknowledgement, reads that carry an LSN, promotion with an epoch fence, resync, and
//! the failover drill.
//!
//! Every step adds to the library; the binary stays a shell. Nothing here reads a clock: LSNs
//! are integers, loss is counted in log records, and every scenario can be computed by hand.

use std::collections::BTreeMap;

/// The version of the service.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

// The region later scaffolds are allowed to write into (authoring.md §5). A scaffold may
// only *insert* lines inside it, and only *remove* nothing.
// kiln:scaffold:begin
// kiln:scaffold:end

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

/// One log record: where it sits and the write at that position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The log sequence number, starting at 1.
    pub lsn: u64,
    /// The write at this position.
    pub op: Op,
}

/// The state a log produces: key to value.
pub type State = BTreeMap<String, String>;

/// A write-ahead log: an ordered list of records, numbered from 1.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wal {
    records: Vec<Record>,
}

impl Wal {
    /// An empty log.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The LSN of the last record, or `0` for an empty log.
    #[must_use]
    pub fn last_lsn(&self) -> u64 {
        todo!("0 for an empty log, otherwise the last record's lsn")
    }

    /// Append `op` and answer the LSN it was assigned.
    pub fn append(&mut self, op: Op) -> u64 {
        let _ = op;
        todo!("assign last_lsn + 1 and push the record")
    }

    /// Every record, in LSN order.
    #[must_use]
    pub fn records(&self) -> &[Record] {
        todo!("the records in order")
    }

    /// The records with `lsn > after_lsn`, in order.
    #[must_use]
    pub fn since(&self, after_lsn: u64) -> Vec<Record> {
        let _ = after_lsn;
        todo!("records after the given LSN")
    }

    /// Replay records with `lsn <= up_to` in order and answer the state they produce.
    #[must_use]
    pub fn replay_through(&self, up_to: u64) -> State {
        let _ = up_to;
        todo!("apply the prefix through up_to")
    }
}
