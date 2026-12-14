//! probe = "store/btree-index@apply"
//! title = "A lookup reads a handful of entries, not the whole list"
//! hint = "Binary search the sorted entries; every midpoint comparison is one read, and a missing key never reads the whole table."
//!
//! Step `sqlidx/1.2-btree-index` is a tree whose lookup reads one node per level. This probe strips
//! the tree to its sorted entries and asks for the same habit: a lookup that halves the range and
//! counts the reads it paid.
//!
//! ## What you write
//!
//! [`lookup`] — binary-search `entries` (sorted by key) for `key`, answering `(value, reads)`:
//! `None` when the key is absent, and each midpoint comparison counts as one read.
//!
//! ## What the tests ask
//!
//! An empty list reads nothing and finds nothing; a single entry reads once; the first, last and
//! middle keys are found with their values; a missing key returns `None` with a bounded read
//! count; a hundred entries cost at most seven reads and far fewer than a scan; and a short list
//! stays within its logarithmic bound.

/// Look `key` up in `entries` (sorted by key), counting each midpoint read.
#[must_use]
pub fn lookup(entries: &[(u64, u64)], key: u64) -> (Option<u64>, usize) {
    let mut low = 0usize;
    let mut high = entries.len();
    let mut reads = 0usize;
    while low < high {
        let middle = low + (high - low) / 2;
        reads += 1;
        let Some((entry_key, entry_value)) = entries.get(middle) else {
            break;
        };
        match (*entry_key).cmp(&key) {
            std::cmp::Ordering::Equal => return (Some(*entry_value), reads),
            std::cmp::Ordering::Less => low = middle + 1,
            std::cmp::Ordering::Greater => high = middle,
        }
    }
    (None, reads)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(n: u64) -> Vec<(u64, u64)> {
        (0..n).map(|key| (key, key * 10)).collect()
    }

    #[test]
    fn an_empty_list_finds_nothing_and_reads_nothing() {
        assert_eq!(lookup(&[], 1), (None, 0));
    }

    #[test]
    fn a_single_entry_costs_one_read() {
        let entries = [(5, 50)];
        assert_eq!(lookup(&entries, 5), (Some(50), 1));
        assert_eq!(lookup(&entries, 4), (None, 1));
    }

    #[test]
    fn the_first_last_and_middle_keys_are_found() {
        let entries = table(100);
        assert_eq!(lookup(&entries, 0).0, Some(0));
        assert_eq!(lookup(&entries, 99).0, Some(990));
        assert_eq!(lookup(&entries, 50).0, Some(500));
    }

    #[test]
    fn a_missing_key_returns_none_within_the_logarithmic_bound() {
        let entries = table(100);
        let (value, reads) = lookup(&entries, 200);
        assert_eq!(value, None);
        assert!(
            reads <= 7,
            "100 entries need at most 7 comparisons: {reads}"
        );
        let sparse = [(10, 1), (20, 2), (30, 3)];
        assert_eq!(lookup(&sparse, 25).0, None);
        assert!(lookup(&sparse, 25).1 <= 2);
    }

    #[test]
    fn a_hundred_entries_read_far_fewer_than_a_scan() {
        let entries = table(100);
        let (value, reads) = lookup(&entries, 73);
        assert_eq!(value, Some(730));
        assert!(reads <= 7, "{reads}");
        assert!(reads < entries.len(), "{reads} vs {}", entries.len());
    }

    #[test]
    fn a_short_list_stays_within_its_bound() {
        assert!(lookup(&table(4), 2).1 <= 3);
        assert!(lookup(&table(64), 63).1 <= 7);
    }
}
