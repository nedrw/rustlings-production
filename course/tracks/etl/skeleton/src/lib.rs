//! Batch and stream ETL: extraction cursors, a cleaning transform with dead letters, event-time
//! watermarks, an idempotent sink, checkpoints, backfill, and the pipeline drill.
//!
//! Every step adds to the library; the binary stays a shell. Nothing here reads a clock or does
//! IO: offsets and event times are integers, and every window and row count can be done by hand.

/// The version of the service.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

// The region later scaffolds are allowed to write into (authoring.md §5). A scaffold may
// only *insert* lines inside it, and only *remove* nothing.
// kiln:scaffold:begin
// kiln:scaffold:end

/// One input record from a source: where it sits, when it happened, its key and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// The source offset; records are ordered by it, starting at 1.
    pub offset: u64,
    /// The event time in whole units (for example seconds); not the arrival order.
    pub event_time: u64,
    /// The record's key.
    pub key: String,
    /// The record's signed value.
    pub value: i64,
}

/// Read at most `limit` records with `offset > cursor`, in source order; answer the page and the
/// new cursor (the last record's offset, or `cursor` when the page is empty or `limit` is zero).
#[must_use]
pub fn read_page(records: &[Input], cursor: u64, limit: usize) -> (Vec<Input>, u64) {
    let _ = (records, cursor, limit);
    todo!("take the next page after the cursor and advance it")
}

/// Every record with `offset > after`, in source order.
#[must_use]
pub fn batch(records: &[Input], after: u64) -> Vec<Input> {
    let _ = (records, after);
    todo!("all records after the given offset")
}
