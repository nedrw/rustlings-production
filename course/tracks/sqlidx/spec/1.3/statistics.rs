//! What `sqlidx/1.3-statistics` has to be true about.
//!
//! The step's subject is the numbers the planner reads instead of scanning: row count, nulls,
//! distinct values, the bounds, and histogram buckets that add up.

use sqlidx::stats::analyze;

#[test]
fn a_column_summarises_counts_distinct_and_bounds() {
    let stats = analyze(&[Some(10), None, Some(20), Some(30), Some(40), None], 2);
    assert_eq!(stats.rows, 6);
    assert_eq!(stats.nulls, 2);
    assert_eq!(stats.non_null(), 4);
    assert_eq!(stats.distinct, 4);
    assert_eq!(stats.min, Some(10));
    assert_eq!(stats.max, Some(40));
}

#[test]
fn duplicate_values_are_one_distinct_value() {
    let stats = analyze(&[Some(5), Some(5), Some(7), Some(5)], 1);
    assert_eq!(stats.rows, 4);
    assert_eq!(stats.nulls, 0);
    assert_eq!(stats.distinct, 2);
    assert_eq!(stats.min, Some(5));
    assert_eq!(stats.max, Some(7));
}

#[test]
fn buckets_keep_empty_ones_and_count_every_non_null_once() {
    // min 0, max 100, span 101, four buckets → width 26: [0,26) [26,52) [52,78) [78,104).
    let stats = analyze(&[Some(0), Some(100), Some(26), None], 4);
    let counts: Vec<u64> = stats.buckets.iter().map(|bucket| bucket.count).collect();
    assert_eq!(counts, vec![1, 1, 0, 1]);
    let total: u64 = counts.iter().sum();
    assert_eq!(total, stats.non_null());
    assert_eq!(stats.buckets[0].lower, 0);
    assert_eq!(stats.buckets[0].upper, 26);
}

#[test]
fn an_all_null_or_empty_column_has_no_bounds_and_no_buckets() {
    let all_null = analyze(&[None, None], 4);
    assert_eq!(all_null.rows, 2);
    assert_eq!(all_null.nulls, 2);
    assert_eq!(all_null.non_null(), 0);
    assert_eq!(all_null.distinct, 0);
    assert_eq!(all_null.min, None);
    assert_eq!(all_null.max, None);
    assert!(all_null.buckets.is_empty());

    let empty = analyze(&[], 4);
    assert_eq!(empty.rows, 0);
    assert!(empty.buckets.is_empty());
}

#[test]
fn zero_buckets_means_no_histogram_but_the_counts_remain() {
    let stats = analyze(&[Some(1), Some(2)], 0);
    assert_eq!(stats.rows, 2);
    assert_eq!(stats.distinct, 2);
    assert_eq!(stats.min, Some(1));
    assert!(stats.buckets.is_empty());
}

#[test]
fn the_same_input_is_the_same_statistics_and_a_stale_snapshot_shows_the_change() {
    let before = analyze(&[Some(1), Some(2)], 2);
    assert_eq!(before, analyze(&[Some(1), Some(2)], 2));
    let after = analyze(&[Some(1), Some(2), Some(3)], 2);
    assert_eq!(before.rows, 2);
    assert_eq!(after.rows, 3, "the old snapshot did not silently change");
}
