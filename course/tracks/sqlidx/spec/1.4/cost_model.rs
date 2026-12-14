//! What `sqlidx/1.4-cost-model` has to be true about.
//!
//! The step's subject is a cost that is a formula over pages and rows — and that agrees with the
//! pages and nodes a real heap and tree actually touch.

use sqlidx::Heap;
use sqlidx::Row;
use sqlidx::cost::{hash_join, index_lookup, nested_loop_join, scan};
use sqlidx::index::BTree;

fn row(id: u64) -> Row {
    Row {
        id,
        name: None,
        age: None,
    }
}

#[test]
fn scan_and_index_costs_are_exact_formulas() {
    assert_eq!(scan(0), 0);
    assert_eq!(scan(7), 7);
    assert_eq!(index_lookup(1), 2, "one node read plus the row page");
    assert_eq!(index_lookup(3), 4);
}

#[test]
fn join_costs_are_page_and_row_formulas() {
    assert_eq!(nested_loop_join(10, 3), 30);
    assert_eq!(nested_loop_join(0, 5), 0);
    assert_eq!(hash_join(10, 7), 17);
    assert_eq!(hash_join(0, 0), 0);
    assert_eq!(
        nested_loop_join(u64::MAX, 2),
        u64::MAX,
        "a cost saturates instead of wrapping"
    );
}

#[test]
fn the_scan_estimate_is_what_a_heap_scan_measures() {
    let mut heap = Heap::new();
    for id in 0..10u64 {
        heap.insert(row(id));
    }
    let measured = heap.scan().pages_read as u64;
    assert_eq!(measured, 3, "ten rows in pages of four");
    assert_eq!(scan(heap.pages() as u64), measured);
}

#[test]
fn the_index_estimate_is_what_a_probe_measures() {
    let mut tree = BTree::new();
    for id in 0..20u64 {
        tree.insert(id, id);
    }
    let (value, nodes_read) = tree.probe(7);
    assert_eq!(value, Some(7));
    let measured = nodes_read as u64 + 1;
    assert_eq!(index_lookup(tree.height() as u64), measured);
}

#[test]
fn the_join_estimates_are_what_the_loops_count() {
    let mut outer = Heap::new();
    for id in 0..5u64 {
        outer.insert(row(id));
    }
    let mut inner = Heap::new();
    for id in 10..13u64 {
        inner.insert(row(id));
    }
    let outer_rows = outer.len() as u64;
    let inner_pages = inner.pages() as u64;
    let observed: u64 = (0..outer_rows)
        .map(|_| inner.scan().pages_read as u64)
        .sum();
    assert_eq!(observed, nested_loop_join(outer_rows, inner_pages));

    let left = 6u64;
    let right = 4u64;
    let observed_rows = left + right;
    assert_eq!(observed_rows, hash_join(left, right));
}
