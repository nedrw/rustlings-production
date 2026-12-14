//! What `sqlidx/1.2-btree-index` has to be true about.
//!
//! The step's subject is a tree that answers point and range lookups by reading a handful of nodes
//! instead of every page.

use std::collections::BTreeMap;

use sqlidx::Heap;
use sqlidx::index::BTree;

#[test]
fn an_empty_tree_finds_nothing() {
    let tree = BTree::new();
    assert!(tree.is_empty());
    assert_eq!(tree.len(), 0);
    assert_eq!(tree.height(), 0);
    assert_eq!(tree.get(1), None);
    assert_eq!(tree.probe(1), (None, 0));
    assert!(tree.range(0, 100).is_empty());
    assert!(tree.entries().is_empty());
}

#[test]
fn insert_get_and_overwrite() {
    let mut tree = BTree::new();
    tree.insert(10, 100);
    tree.insert(20, 200);
    tree.insert(30, 300);
    assert_eq!(tree.len(), 3);
    assert_eq!(tree.get(20), Some(200));
    assert_eq!(tree.get(25), None);
    assert_eq!(tree.insert(20, 201), ());
    assert_eq!(tree.len(), 3, "an overwrite is not a new key");
    assert_eq!(tree.get(20), Some(201));
    assert_eq!(tree.height(), 1);
}

#[test]
fn range_is_half_open_and_sorted() {
    let mut tree = BTree::new();
    for key in [5u64, 1, 9, 3, 7] {
        tree.insert(key, key * 10);
    }
    assert_eq!(
        tree.range(3, 9),
        vec![(3, 30), (5, 50), (7, 70)],
        "the lower bound is included and the upper bound is not"
    );
    assert_eq!(tree.range(0, 100).len(), 5);
    assert!(tree.range(100, 200).is_empty());
}

#[test]
fn split_and_merge_survive_random_inserts_and_removes() {
    let mut tree = BTree::new();
    let mut model: BTreeMap<u64, u64> = BTreeMap::new();
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state
    };
    for step in 0..200 {
        let key = next() % 50;
        if next().is_multiple_of(3) {
            assert_eq!(tree.remove(key), model.remove(&key));
        } else {
            let value = key * 2 + 1;
            tree.insert(key, value);
            model.insert(key, value);
        }
        assert_eq!(tree.len(), model.len(), "at step {step}");
        assert_eq!(
            tree.entries(),
            model.iter().map(|(k, v)| (*k, *v)).collect::<Vec<_>>(),
            "at step {step}"
        );
        assert!(
            tree.height() <= 5,
            "the tree lost its balance at step {step}"
        );
    }
    for (key, value) in &model {
        assert_eq!(tree.get(*key), Some(*value));
    }
}

#[test]
fn a_lookup_reads_far_fewer_nodes_than_a_scan_reads_pages() {
    let mut tree = BTree::new();
    let mut heap = Heap::new();
    for id in 0..100u64 {
        tree.insert(id, id * 3);
        heap.insert(sqlidx::Row {
            id,
            name: None,
            age: None,
        });
    }
    let pages = heap.scan().pages_read;
    let (value, reads) = tree.probe(73);
    assert_eq!(value, Some(219));
    assert!(reads >= 1);
    assert!(
        reads <= tree.height(),
        "a probe reads one node per level: {reads} > {}",
        tree.height()
    );
    assert!(
        reads < pages,
        "the index read {reads} nodes while the scan read {pages} pages"
    );
    assert!(tree.height() <= 4, "100 keys need at most 4 levels");
}

#[test]
fn remove_answers_the_old_value_and_forgets_the_key() {
    let mut tree = BTree::new();
    for key in 0..10u64 {
        tree.insert(key, key + 100);
    }
    assert_eq!(tree.remove(4), Some(104));
    assert_eq!(tree.remove(4), None);
    assert_eq!(tree.get(4), None);
    assert_eq!(tree.len(), 9);
    for key in 0..10u64 {
        if key != 4 {
            tree.remove(key);
        }
    }
    assert!(tree.is_empty());
    assert_eq!(tree.height(), 0);
}
