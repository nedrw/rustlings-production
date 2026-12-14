//! probe = "store/heap-pages@apply"
//! title = "Every page is read once, and the boundary is where the count moves"
//! hint = "The rows come back untouched; the page count is ceil(rows / rows_per_page), and an empty table reads no pages."
//!
//! Step `sqlidx/1.1-heap-pages` stores rows in fixed-size pages and counts the pages a scan reads.
//! This probe keeps the rows as plain numbers and asks for the one function that makes the count
//! visible.
//!
//! ## What you write
//!
//! [`scan`] — return every row in order and the number of pages a scan would read:
//! `0` when there are no rows, otherwise `ceil(rows / rows_per_page)`.
//!
//! ## What the tests ask
//!
//! An empty table reads no pages; a full page does not allocate the next one; one row past the
//! boundary does; the rows come back in order; a single page bigger than the table still counts
//! one; and one row per page counts every row.

/// What a sequential scan read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    /// The rows, in order.
    pub rows: Vec<u64>,
    /// How many pages the scan touched.
    pub pages_read: usize,
}

/// Scan `rows` with `rows_per_page` rows per page.
#[must_use]
pub fn scan(rows: &[u64], rows_per_page: usize) -> Scan {
    let pages_read = if rows.is_empty() || rows_per_page == 0 {
        0
    } else {
        rows.len().div_ceil(rows_per_page)
    };
    Scan {
        rows: rows.to_vec(),
        pages_read,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_table_reads_no_pages() {
        let scanned = scan(&[], 4);
        assert!(scanned.rows.is_empty());
        assert_eq!(scanned.pages_read, 0);
    }

    #[test]
    fn a_full_page_does_not_allocate_the_next_one() {
        let scanned = scan(&[1, 2, 3, 4], 4);
        assert_eq!(scanned.pages_read, 1);
        let two = scan(&[1, 2, 3, 4, 5, 6, 7, 8], 4);
        assert_eq!(two.pages_read, 2);
    }

    #[test]
    fn one_row_past_the_boundary_allocates_a_page() {
        let scanned = scan(&[1, 2, 3, 4, 5], 4);
        assert_eq!(scanned.pages_read, 2);
        let nine = scan(&[1, 2, 3, 4, 5, 6, 7, 8, 9], 4);
        assert_eq!(nine.pages_read, 3);
    }

    #[test]
    fn the_rows_come_back_in_order() {
        let rows = [3, 1, 4, 1, 5];
        let scanned = scan(&rows, 2);
        assert_eq!(scanned.rows, rows);
        assert_eq!(scanned.pages_read, 3);
    }

    #[test]
    fn a_single_big_page_still_counts_one() {
        let scanned = scan(&[10, 20], 10);
        assert_eq!(scanned.pages_read, 1);
        assert_eq!(scanned.rows, [10, 20]);
    }

    #[test]
    fn one_row_per_page_counts_every_row() {
        let scanned = scan(&[7, 8, 9], 1);
        assert_eq!(scanned.pages_read, 3);
    }
}
