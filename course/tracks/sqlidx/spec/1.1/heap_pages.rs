//! What `sqlidx/1.1-heap-pages` has to be true about.
//!
//! The step's subject is rows living in fixed-size pages and a scan paying for every page it
//! touches.

use sqlidx::{Heap, ROWS_PER_PAGE, Row, Scan};

fn row(id: u64) -> Row {
    Row {
        id,
        name: Some(format!("row-{id}")),
        age: Some(id as u32),
    }
}

#[test]
fn an_empty_heap_has_no_pages_and_reads_none() {
    let heap = Heap::new();
    assert_eq!(heap.len(), 0);
    assert!(heap.is_empty());
    assert_eq!(heap.pages(), 0);
    let scan = heap.scan();
    assert_eq!(
        scan,
        Scan {
            rows: Vec::new(),
            pages_read: 0
        }
    );
}

#[test]
fn pages_grow_at_the_row_boundary() {
    let mut heap = Heap::new();
    for id in 1..=4 {
        heap.insert(row(id));
        assert_eq!(heap.pages(), 1, "rows 1..=4 fit one page");
    }
    heap.insert(row(5));
    assert_eq!(heap.pages(), 2, "the fifth row allocates a second page");
    for id in 6..=9 {
        heap.insert(row(id));
    }
    assert_eq!(heap.len(), 9);
    assert_eq!(heap.pages(), 3);
    assert_eq!(ROWS_PER_PAGE, 4);
}

#[test]
fn insert_answers_the_page_the_row_landed_on() {
    let mut heap = Heap::new();
    let pages: Vec<usize> = (1..=9).map(|id| heap.insert(row(id))).collect();
    assert_eq!(pages, [0, 0, 0, 0, 1, 1, 1, 1, 2]);
}

#[test]
fn a_scan_reads_every_row_in_insertion_order_and_every_page_once() {
    let mut heap = Heap::new();
    for id in 1..=9 {
        heap.insert(row(id));
    }
    let scan = heap.scan();
    assert_eq!(scan.pages_read, heap.pages());
    assert_eq!(scan.rows.len(), 9);
    let ids: Vec<u64> = scan.rows.iter().map(|row| row.id).collect();
    assert_eq!(ids, (1..=9).collect::<Vec<u64>>());
}

#[test]
fn optional_columns_keep_their_absence() {
    let mut heap = Heap::new();
    heap.insert(Row {
        id: 1,
        name: None,
        age: None,
    });
    heap.insert(row(2));
    let rows = heap.scan().rows;
    assert_eq!(rows[0].name, None);
    assert_eq!(rows[0].age, None);
    assert_eq!(rows[1].name.as_deref(), Some("row-2"));
}
