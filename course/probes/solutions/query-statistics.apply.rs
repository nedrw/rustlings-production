//! probe = "query/statistics@apply"
//! title = "Count the rows, the nulls, the distinct values, and the buckets that add up"
//! hint = "Nulls count in rows but not in distinct, min or max; the bucket width rounds up so the largest value still has a bucket."
//!
//! Step `sqlidx/1.3-statistics` summarises a column before a planner reads it. This probe keeps the
//! column tiny — optional ages — and asks for the same summary: counts, bounds and equal-width
//! buckets.
//!
//! ## What you write
//!
//! [`summarize`] — one pass over `values`, answering [`Summary`]: `rows`, `nulls`, `distinct`,
//! `min`, `max`, and `buckets` counts over `[min, max]` split into `buckets` equal-width buckets
//! (width = `ceil(span / buckets)`, at least 1; empty when there are no values or no buckets).
//!
//! ## What the tests ask
//!
//! A mixed column counts rows, nulls, distinct and bounds; an all-null column has no bounds and no
//! buckets; an empty column is all zeros; duplicates are one distinct value; buckets keep empty
//! ones and count every non-null once; and zero buckets still leave the counts.

/// What one column's values add up to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Rows seen, nulls included.
    pub rows: u64,
    /// Rows with no value.
    pub nulls: u64,
    /// Different non-null values.
    pub distinct: u64,
    /// Smallest non-null value.
    pub min: Option<u64>,
    /// Largest non-null value.
    pub max: Option<u64>,
    /// How many non-null values landed in each equal-width bucket.
    pub bucket_counts: Vec<u64>,
}

/// Summarise one column of optional ages.
#[must_use]
pub fn summarize(values: &[Option<u32>], buckets: usize) -> Summary {
    let rows = values.len() as u64;
    let mut nulls = 0u64;
    let mut distinct = std::collections::BTreeSet::new();
    let mut numbers = Vec::new();
    let mut min: Option<u64> = None;
    let mut max: Option<u64> = None;
    for value in values {
        match value {
            None => nulls += 1,
            Some(number) => {
                let number = u64::from(*number);
                numbers.push(number);
                distinct.insert(number);
                min = Some(min.map_or(number, |current| current.min(number)));
                max = Some(max.map_or(number, |current| current.max(number)));
            }
        }
    }
    let mut bucket_counts = Vec::new();
    if let (Some(low), Some(high)) = (min, max)
        && buckets > 0
        && !numbers.is_empty()
    {
        let span = high.saturating_sub(low).saturating_add(1);
        let width = span.div_ceil(buckets as u64).max(1);
        bucket_counts = vec![0u64; buckets];
        for number in numbers {
            let offset = (number - low) / width;
            let index = usize::try_from(offset)
                .unwrap_or(usize::MAX)
                .min(bucket_counts.len().saturating_sub(1));
            if let Some(count) = bucket_counts.get_mut(index) {
                *count += 1;
            }
        }
    }
    Summary {
        rows,
        nulls,
        distinct: distinct.len() as u64,
        min,
        max,
        bucket_counts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mixed_column_counts_rows_nulls_distinct_and_bounds() {
        let summary = summarize(&[Some(10), None, Some(20), Some(30)], 2);
        assert_eq!(summary.rows, 4);
        assert_eq!(summary.nulls, 1);
        assert_eq!(summary.distinct, 3);
        assert_eq!(summary.min, Some(10));
        assert_eq!(summary.max, Some(30));
        assert_eq!(summary.bucket_counts, vec![2, 1]);
    }

    #[test]
    fn an_all_null_column_has_no_bounds_and_no_buckets() {
        let summary = summarize(&[None, None], 4);
        assert_eq!(summary.rows, 2);
        assert_eq!(summary.nulls, 2);
        assert_eq!(summary.distinct, 0);
        assert_eq!(summary.min, None);
        assert_eq!(summary.max, None);
        assert!(summary.bucket_counts.is_empty());
    }

    #[test]
    fn an_empty_column_is_all_zeros() {
        let summary = summarize(&[], 4);
        assert_eq!(summary.rows, 0);
        assert_eq!(summary.nulls, 0);
        assert_eq!(summary.distinct, 0);
        assert!(summary.bucket_counts.is_empty());
    }

    #[test]
    fn duplicates_are_one_distinct_value() {
        let summary = summarize(&[Some(5), Some(5), Some(7), Some(5)], 1);
        assert_eq!(summary.distinct, 2);
        assert_eq!(summary.min, Some(5));
        assert_eq!(summary.max, Some(7));
    }

    #[test]
    fn buckets_keep_empty_ones_and_count_every_non_null_once() {
        let summary = summarize(&[Some(0), Some(100), Some(26), None], 4);
        assert_eq!(summary.bucket_counts, vec![1, 1, 0, 1]);
        let total: u64 = summary.bucket_counts.iter().sum();
        assert_eq!(total, summary.rows - summary.nulls);
    }

    #[test]
    fn zero_buckets_mean_no_histogram_but_the_counts_remain() {
        let summary = summarize(&[Some(1), Some(2)], 0);
        assert_eq!(summary.rows, 2);
        assert_eq!(summary.distinct, 2);
        assert_eq!(summary.min, Some(1));
        assert!(summary.bucket_counts.is_empty());
    }
}
