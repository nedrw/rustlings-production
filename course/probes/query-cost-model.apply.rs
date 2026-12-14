//! probe = "query/cost-model@apply"
//! title = "A cost is a formula over pages and rows, and it saturates"
//! hint = "A lookup is the tree height plus the row page; nested loop multiplies outer rows by inner pages; hash join adds the two sides."
//!
//! Step `sqlidx/1.4-cost-model` prices an access path before running it. This probe asks for the
//! same four formulas without the heap or the tree: just pages and rows.
//!
//! ## What you write
//!
//! * [`scan`] — the pages a sequential scan reads (`pages`);
//! * [`index_lookup`] — one node per level plus the row's page (`height + 1`);
//! * [`nested_loop_join`] — outer rows × inner pages;
//! * [`hash_join`] — left rows + right rows.
//!
//! ## What the tests ask
//!
//! Scan and lookup match their formulas; the join formulas are exact; zeros cost zero (a lookup
//! still pays its row page); the costs are monotonic in their inputs; and a huge product saturates
//! instead of wrapping.

/// The pages a sequential scan reads.
#[must_use]
pub fn scan(pages: u64) -> u64 {
    let _ = pages;
    todo!("pages")
}

/// One node per level, plus the row's page.
#[must_use]
pub fn index_lookup(height: u64) -> u64 {
    let _ = height;
    todo!("height plus one")
}

/// Outer rows times inner pages.
#[must_use]
pub fn nested_loop_join(outer_rows: u64, inner_pages: u64) -> u64 {
    let _ = (outer_rows, inner_pages);
    todo!("outer rows times inner pages")
}

/// Left rows plus right rows.
#[must_use]
pub fn hash_join(left_rows: u64, right_rows: u64) -> u64 {
    let _ = (left_rows, right_rows);
    todo!("left rows plus right rows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_and_lookup_match_their_formulas() {
        assert_eq!(scan(0), 0);
        assert_eq!(scan(7), 7);
        assert_eq!(index_lookup(0), 1);
        assert_eq!(index_lookup(3), 4);
    }

    #[test]
    fn the_join_formulas_are_exact() {
        assert_eq!(nested_loop_join(10, 3), 30);
        assert_eq!(hash_join(10, 7), 17);
    }

    #[test]
    fn zeros_cost_zero_except_the_row_page() {
        assert_eq!(nested_loop_join(0, 5), 0);
        assert_eq!(hash_join(0, 0), 0);
        assert_eq!(index_lookup(0), 1, "a lookup still fetches the row page");
    }

    #[test]
    fn the_costs_are_monotonic() {
        assert!(scan(9) > scan(8));
        assert!(index_lookup(4) > index_lookup(3));
        assert!(nested_loop_join(5, 5) > nested_loop_join(5, 4));
        assert!(hash_join(5, 5) > hash_join(5, 4));
    }

    #[test]
    fn a_huge_product_saturates_instead_of_wrapping() {
        assert_eq!(nested_loop_join(u64::MAX, 2), u64::MAX);
        assert_eq!(hash_join(u64::MAX, 2), u64::MAX);
    }

    #[test]
    fn adding_one_row_never_lowers_the_cost() {
        for rows in 0..20u64 {
            assert!(hash_join(rows + 1, 3) >= hash_join(rows, 3));
            assert!(nested_loop_join(rows + 1, 3) >= nested_loop_join(rows, 3));
        }
    }
}
