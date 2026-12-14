//! What `search/1.5-incremental-index` has to be true about.

use search::incremental::Indexer;

#[test]
fn a_fresh_indexer_shows_nothing() {
    let indexer = Indexer::new();
    let snapshot = indexer.snapshot();
    assert!(snapshot.is_empty());
    assert_eq!(snapshot.documents(), 0);
    assert!(snapshot.search("a").is_empty());
}

#[test]
fn a_staged_document_is_invisible_until_refresh() {
    let mut indexer = Indexer::new();
    indexer.add(1, "a b");
    let before = indexer.snapshot();
    assert_eq!(before.documents(), 0);
    assert!(before.search("a").is_empty());

    let after = indexer.refresh();
    assert_eq!(after.search("a"), [1]);
    assert_eq!(after.documents(), 1);
    assert!(!after.is_empty());
}

#[test]
fn an_old_snapshot_does_not_change_when_the_writer_moves_on() {
    let mut indexer = Indexer::new();
    indexer.add(1, "a");
    let old = indexer.refresh();
    indexer.add(2, "a");
    let new = indexer.refresh();
    assert_eq!(old.search("a"), [1]);
    assert_eq!(new.search("a"), [1, 2]);
}

#[test]
fn a_delete_is_staged_and_takes_effect_on_refresh() {
    let mut indexer = Indexer::new();
    indexer.add(1, "a");
    indexer.refresh();
    indexer.delete(1);
    let before = indexer.snapshot();
    assert_eq!(before.search("a"), [1], "a staged delete waits for refresh");
    let after = indexer.refresh();
    assert!(after.search("a").is_empty());
    assert_eq!(after.documents(), 0);
    assert!(after.is_empty());
}

#[test]
fn a_deleted_document_stays_deleted_across_refreshes() {
    let mut indexer = Indexer::new();
    indexer.add(1, "a");
    indexer.refresh();
    indexer.delete(1);
    indexer.refresh();
    let again = indexer.refresh();
    assert!(again.search("a").is_empty());
    assert_eq!(again.documents(), 0);
}

#[test]
fn new_documents_keep_appearing_after_a_delete() {
    let mut indexer = Indexer::new();
    indexer.add(1, "a");
    indexer.add(2, "a");
    indexer.refresh();
    indexer.delete(1);
    indexer.add(3, "a");
    let snapshot = indexer.refresh();
    assert_eq!(snapshot.search("a"), [2, 3]);
    assert_eq!(snapshot.documents(), 2);
}
