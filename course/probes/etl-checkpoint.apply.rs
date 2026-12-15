//! probe = "etl/checkpoint@apply"
//! title = "A checkpoint saves the source offset and a copy of the sink; resume restores both"
//! hint = "save clones the sink beside the offset; resume replaces the sink with the checkpoint's copy and returns the offset; a checkpoint saved before the load loses rows."
//!
//! Step `etl/1.5-checkpoint` makes a crash survivable: the pair (source offset, sink state) is
//! saved after the page is loaded; resume replaces the sink with that state and returns the
//! offset to continue after. This probe gives the sink and asks for [`save`] and [`resume`].
//!
//! ## What you write
//!
//! * [`save`] — answer a `Checkpoint` with the offset and a clone of `sink`;
//! * [`resume`] — replace `sink` with the checkpoint's copy and answer its offset.
//!
//! ## What the tests ask
//!
//! Save copies the sink at that offset; resume replaces the sink and returns the offset; a crash
//! between pages resumes without duplicates; and a checkpoint saved before the load is empty.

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

/// A sink table keyed by `(key, window start)`, given so the exercise focuses on the checkpoint.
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

    /// Upsert every window in order.
    pub fn load(&mut self, windows: &[Window]) {
        for window in windows {
            self.rows
                .insert((window.key.clone(), window.start), window.total);
        }
    }
}

/// A checkpoint: the source offset and the sink state at that offset.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checkpoint {
    /// The last source offset included in the checkpoint.
    pub offset: u64,
    /// The sink state as of `offset`.
    pub sink: Sink,
}

/// Save `offset` together with a copy of `sink`.
#[must_use]
pub fn save(offset: u64, sink: &Sink) -> Checkpoint {
    let _ = (offset, sink);
    todo!("clone the sink state and pair it with the offset")
}

/// Replace `sink` with the checkpoint's state and answer the offset to resume after.
pub fn resume(checkpoint: &Checkpoint, sink: &mut Sink) -> u64 {
    let _ = (checkpoint, sink);
    todo!("restore the sink from the checkpoint and return the offset")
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
    fn a_default_checkpoint_is_empty_at_offset_zero() {
        let checkpoint = Checkpoint::default();
        assert_eq!(checkpoint.offset, 0);
        assert!(checkpoint.sink.is_empty());
    }

    #[test]
    fn save_copies_the_sink_at_that_offset() {
        let mut sink = Sink::new();
        sink.load(&[window("a", 0, 5)]);
        let checkpoint = save(2, &sink);
        assert_eq!(checkpoint.offset, 2);
        assert_eq!(checkpoint.sink.get("a", 0), Some(5));
        sink.load(&[window("b", 0, 7)]);
        assert_eq!(checkpoint.sink.len(), 1);
        assert_eq!(checkpoint.sink.get("b", 0), None);
        assert_eq!(sink.len(), 2);
    }

    #[test]
    fn resume_replaces_the_sink_and_returns_the_offset() {
        let mut saved = Sink::new();
        saved.load(&[window("a", 0, 5)]);
        let checkpoint = save(4, &saved);
        let mut sink = Sink::new();
        sink.load(&[window("stale", 0, 99)]);
        let offset = resume(&checkpoint, &mut sink);
        assert_eq!(offset, 4);
        assert_eq!(sink, saved);
        assert_eq!(sink.get("stale", 0), None);
    }

    #[test]
    fn a_crash_between_pages_resumes_without_duplicates() {
        let page_one = [window("a", 0, 5)];
        let page_two = [window("b", 0, 7)];
        let mut final_sink = Sink::new();
        final_sink.load(&page_one);
        final_sink.load(&page_two);

        let mut sink = Sink::new();
        sink.load(&page_one);
        let checkpoint = save(2, &sink);
        sink.load(&page_two);

        let mut resumed = Sink::new();
        let offset = resume(&checkpoint, &mut resumed);
        assert_eq!(offset, 2);
        assert_eq!(resumed.get("b", 0), None);
        resumed.load(&page_two);
        assert_eq!(resumed, final_sink);
    }

    #[test]
    fn a_checkpoint_saved_before_the_load_is_empty() {
        let mut sink = Sink::new();
        let early = save(2, &sink);
        sink.load(&[window("a", 0, 5)]);
        let late = save(2, &sink);
        assert!(early.sink.is_empty());
        assert_eq!(late.sink.len(), 1);
        let mut restored = Sink::new();
        resume(&early, &mut restored);
        assert!(restored.is_empty());
    }
}
