//! probe = "search/incremental-index@apply"
//! title = "Readers see a snapshot; writers stage until refresh; tombstones keep deletes dead"
//! hint = "Stage adds and deletes; `snapshot` is a cloned value from the last refresh; `refresh` applies adds (clearing a tombstone for a re-added id) and then tombstones the staged deletes."
//!
//! Step `search/1.5-incremental-index` splits the writer from the reader: staged work is
//! invisible until `refresh`, an old snapshot never changes, and a deleted document stays dead
//! across refreshes. This probe keeps that shape with a tiny term-to-documents index.
//!
//! ## What you write
//!
//! * [`Snapshot::search`] / [`Snapshot::documents`] — the live documents for a term (deleted ids
//!   excluded, ascending) and the count of live documents;
//! * [`Indexer::add`] / [`Indexer::delete`] — stage work; nothing visible yet;
//! * [`Indexer::snapshot`] — the committed state as an immutable value;
//! * [`Indexer::refresh`] — apply staged adds (a re-added id leaves the tombstone set) and then
//!   staged deletes, and answer the new snapshot.
//!
//! ## What the tests ask
//!
//! A fresh indexer shows nothing; a staged document is invisible until refresh; an old snapshot
//! does not change when the writer moves on; a delete waits for refresh and stays dead across
//! later refreshes; new documents keep appearing after a delete; and re-adding a deleted id
//! revives it.

use std::collections::{BTreeMap, BTreeSet};

/// The terms of `text`: lowercase ASCII alphanumeric runs, in order (repeats kept).
#[must_use]
pub fn terms(text: &str) -> Vec<String> {
    let mut terms = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if character.is_ascii_alphanumeric() {
            current.push(character.to_ascii_lowercase());
        } else if !current.is_empty() {
            terms.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        terms.push(current);
    }
    terms
}

/// What a reader sees: the state as of the last refresh.
#[allow(dead_code)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    postings: BTreeMap<String, Vec<u64>>,
    docs: BTreeSet<u64>,
    deleted: BTreeSet<u64>,
}

impl Snapshot {
    /// The live document ids whose posting list contains `term`, ascending.
    #[must_use]
    pub fn search(&self, term: &str) -> Vec<u64> {
        self.postings
            .get(term)
            .map(|docs| {
                docs.iter()
                    .copied()
                    .filter(|doc| !self.deleted.contains(doc))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// How many live documents the snapshot has.
    #[must_use]
    pub fn documents(&self) -> usize {
        self.docs
            .iter()
            .filter(|doc| !self.deleted.contains(doc))
            .count()
    }
}

/// The writer: staged adds and deletes become visible on [`Indexer::refresh`].
#[allow(dead_code)]
#[derive(Debug, Default)]
pub struct Indexer {
    postings: BTreeMap<String, Vec<u64>>,
    docs: BTreeSet<u64>,
    deleted: BTreeSet<u64>,
    staged_adds: Vec<(u64, String)>,
    staged_deletes: BTreeSet<u64>,
}

impl Indexer {
    /// A writer with nothing committed and nothing staged.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stage a document; it is invisible until the next `refresh`.
    pub fn add(&mut self, doc: u64, text: &str) {
        self.staged_adds.push((doc, text.to_owned()));
    }

    /// Stage a deletion; it does not hide the document until the next `refresh`.
    pub fn delete(&mut self, doc: u64) {
        self.staged_deletes.insert(doc);
    }

    /// What a reader sees right now: the committed state as a value.
    #[must_use]
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            postings: self.postings.clone(),
            docs: self.docs.clone(),
            deleted: self.deleted.clone(),
        }
    }

    /// Make the staged work visible and answer the new snapshot.
    pub fn refresh(&mut self) -> Snapshot {
        let adds = std::mem::take(&mut self.staged_adds);
        for (doc, text) in adds {
            for list in self.postings.values_mut() {
                list.retain(|known| *known != doc);
            }
            self.postings.retain(|_, list| !list.is_empty());
            let mut terms = terms(&text);
            terms.sort();
            terms.dedup();
            for term in terms {
                let list = self.postings.entry(term).or_default();
                let at = list.partition_point(|known| *known < doc);
                list.insert(at, doc);
            }
            self.docs.insert(doc);
            self.deleted.remove(&doc);
        }
        let deletes = std::mem::take(&mut self.staged_deletes);
        self.deleted.extend(deletes);
        self.snapshot()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_indexer_shows_nothing() {
        let indexer = Indexer::new();
        let snapshot = indexer.snapshot();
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
        assert_eq!(after.search("b"), [1]);
        assert_eq!(after.documents(), 1);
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
        assert_eq!(indexer.snapshot().search("a"), [1]);
        let after = indexer.refresh();
        assert!(after.search("a").is_empty());
        assert_eq!(after.documents(), 0);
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

    #[test]
    fn re_adding_a_deleted_id_revives_it_and_replaces_its_terms() {
        let mut indexer = Indexer::new();
        indexer.add(1, "a");
        indexer.refresh();
        indexer.delete(1);
        indexer.refresh();
        indexer.add(1, "b");
        let revived = indexer.refresh();
        assert!(revived.search("a").is_empty());
        assert_eq!(revived.search("b"), [1]);
        assert_eq!(revived.documents(), 1);
    }
}
