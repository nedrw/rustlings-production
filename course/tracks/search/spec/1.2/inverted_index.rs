//! What `search/1.2-inverted-index` has to be true about.

use search::index::{Index, Posting};

fn corpus() -> Index {
    let mut index = Index::new();
    index.add(1, "a b a");
    index.add(2, "b c");
    index
}

#[test]
fn an_empty_index_answers_nothing() {
    let index = Index::new();
    assert_eq!(index.len(), 0);
    assert!(index.is_empty());
    assert_eq!(index.vocabulary(), 0);
    assert_eq!(index.avg_length(), 0.0);
    assert!(index.terms().is_empty());
    assert!(index.doc_ids().is_empty());
    assert!(index.postings("a").is_empty());
    assert_eq!(index.doc_length(1), None);
}

#[test]
fn a_term_lists_its_documents_with_every_position() {
    let index = corpus();
    assert_eq!(
        index.postings("a"),
        [Posting {
            doc: 1,
            positions: vec![0, 2]
        }]
    );
    assert_eq!(
        index.postings("b"),
        [
            Posting {
                doc: 1,
                positions: vec![1]
            },
            Posting {
                doc: 2,
                positions: vec![0]
            }
        ]
    );
    assert_eq!(
        index.postings("c"),
        [Posting {
            doc: 2,
            positions: vec![1]
        }]
    );
}

#[test]
fn an_unknown_term_has_an_empty_posting_list() {
    assert!(corpus().postings("zzz").is_empty());
}

#[test]
fn posting_lists_are_sorted_by_document_id_whatever_order_documents_arrive() {
    let mut index = Index::new();
    index.add(9, "x");
    index.add(2, "x");
    index.add(5, "x");
    let docs: Vec<u64> = index
        .postings("x")
        .iter()
        .map(|posting| posting.doc)
        .collect();
    assert_eq!(docs, [2, 5, 9]);
}

#[test]
fn lengths_and_the_average_are_kept() {
    let index = corpus();
    assert_eq!(index.len(), 2);
    assert!(!index.is_empty());
    assert_eq!(index.vocabulary(), 3);
    assert_eq!(index.terms(), ["a", "b", "c"]);
    assert_eq!(index.doc_length(1), Some(3));
    assert_eq!(index.doc_length(2), Some(2));
    assert_eq!(index.doc_length(9), None);
    assert!((index.avg_length() - 2.5).abs() < f64::EPSILON);
    assert_eq!(index.doc_ids(), [1, 2]);
}

#[test]
fn replacing_a_document_removes_its_old_postings() {
    let mut index = corpus();
    index.add(1, "c");
    assert!(index.postings("a").is_empty());
    assert!(index.postings("b").iter().all(|posting| posting.doc != 1));
    assert_eq!(
        index.postings("c"),
        [
            Posting {
                doc: 1,
                positions: vec![0]
            },
            Posting {
                doc: 2,
                positions: vec![1]
            }
        ]
    );
    assert_eq!(index.doc_length(1), Some(1));
    assert_eq!(index.len(), 2);
}

#[test]
fn removing_a_document_drops_its_postings_and_length() {
    let mut index = corpus();
    assert!(index.remove_document(1));
    assert_eq!(index.len(), 1);
    assert!(index.postings("a").is_empty());
    assert_eq!(
        index.postings("b"),
        [Posting {
            doc: 2,
            positions: vec![0],
        }]
    );
    assert_eq!(
        index.postings("c"),
        [Posting {
            doc: 2,
            positions: vec![1],
        }]
    );
    assert_eq!(index.doc_length(1), None);
    assert!(!index.remove_document(1));
}

#[test]
fn insert_posting_builds_a_sorted_list_directly() {
    let mut index = Index::new();
    index.insert_posting("x", 2, vec![0], 1);
    index.insert_posting("x", 1, vec![1], 2);
    let docs: Vec<u64> = index
        .postings("x")
        .iter()
        .map(|posting| posting.doc)
        .collect();
    assert_eq!(docs, [1, 2]);
    assert_eq!(index.doc_length(1), Some(2));
}
