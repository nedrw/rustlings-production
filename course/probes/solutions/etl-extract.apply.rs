//! probe = "etl/extract@apply"
//! title = "A page is the records strictly after the cursor, and an empty page does not move it"
//! hint = "Filter offset > cursor in source order, take at most limit; the new cursor is the last returned offset or the old cursor when the page is empty or limit is zero."
//!
//! Step `etl/1.1-extract` gives a source one position: the cursor. A page is the records
//! strictly after it up to a limit; a zero limit or an empty page leaves the cursor where it
//! was, and `batch` is every record after an offset.
//!
//! ## What you write
//!
//! * [`read_page`] — at most `limit` records with `offset > cursor` in source order; answer the
//!   page and the new cursor (the last returned offset, or `cursor` when nothing was read or
//!   `limit` is zero);
//! * [`batch`] — every record with `offset > after` in source order.
//!
//! ## What the tests ask
//!
//! An empty source reads nothing; a page takes the next records after the cursor; a zero limit
//! does not advance; `batch` returns everything after the offset; a cursor beyond the end stays
//! put; and records on the cursor are not returned again.

/// One input record from a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// The source offset, in source order.
    pub offset: u64,
    /// The event time.
    pub event_time: u64,
    /// The record's key.
    pub key: String,
    /// The record's signed value.
    pub value: i64,
}

/// Read at most `limit` records with `offset > cursor`; answer the page and the new cursor.
#[must_use]
pub fn read_page(records: &[Input], cursor: u64, limit: usize) -> (Vec<Input>, u64) {
    if limit == 0 {
        return (Vec::new(), cursor);
    }
    let page: Vec<Input> = records
        .iter()
        .filter(|record| record.offset > cursor)
        .take(limit)
        .cloned()
        .collect();
    let new_cursor = page.last().map_or(cursor, |record| record.offset);
    (page, new_cursor)
}

/// Every record with `offset > after`, in source order.
#[must_use]
pub fn batch(records: &[Input], after: u64) -> Vec<Input> {
    records
        .iter()
        .filter(|record| record.offset > after)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(offset: u64) -> Input {
        Input {
            offset,
            event_time: offset * 10,
            key: "a".to_owned(),
            value: offset as i64,
        }
    }

    fn source() -> Vec<Input> {
        (1..=5).map(input).collect()
    }

    #[test]
    fn an_empty_source_reads_nothing_and_keeps_the_cursor() {
        let (page, next) = read_page(&[], 0, 2);
        assert!(page.is_empty());
        assert_eq!(next, 0);
        assert!(batch(&[], 0).is_empty());
    }

    #[test]
    fn a_page_takes_the_next_records_after_the_cursor() {
        let records = source();
        let (page, next) = read_page(&records, 0, 2);
        assert_eq!(
            page.iter().map(|record| record.offset).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(next, 2);
        let (page, next) = read_page(&records, next, 2);
        assert_eq!(
            page.iter().map(|record| record.offset).collect::<Vec<_>>(),
            [3, 4]
        );
        assert_eq!(next, 4);
        let (page, next) = read_page(&records, next, 2);
        assert_eq!(
            page.iter().map(|record| record.offset).collect::<Vec<_>>(),
            [5]
        );
        assert_eq!(next, 5);
        let (page, next) = read_page(&records, next, 2);
        assert!(page.is_empty());
        assert_eq!(next, 5);
    }

    #[test]
    fn a_zero_limit_does_not_advance_the_cursor() {
        let records = source();
        let (page, next) = read_page(&records, 0, 0);
        assert!(page.is_empty());
        assert_eq!(next, 0);
        let (page, next) = read_page(&records, 3, 0);
        assert!(page.is_empty());
        assert_eq!(next, 3);
    }

    #[test]
    fn batch_returns_every_record_after_the_offset() {
        let records = source();
        assert_eq!(batch(&records, 0).len(), 5);
        let tail: Vec<u64> = batch(&records, 2)
            .iter()
            .map(|record| record.offset)
            .collect();
        assert_eq!(tail, [3, 4, 5]);
        assert!(batch(&records, 5).is_empty());
    }

    #[test]
    fn a_cursor_beyond_the_end_stays_put() {
        let records = source();
        let (page, next) = read_page(&records, 99, 2);
        assert!(page.is_empty());
        assert_eq!(next, 99);
        assert!(batch(&records, 99).is_empty());
    }

    #[test]
    fn records_on_the_cursor_are_not_returned_again() {
        let records = source();
        let (page, next) = read_page(&records, 1, 3);
        assert_eq!(
            page.iter().map(|record| record.offset).collect::<Vec<_>>(),
            [2, 3, 4]
        );
        assert_eq!(next, 4);
        let (page, _) = read_page(&records, 2, 1);
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].offset, 3);
    }
}
