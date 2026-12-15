//! What `search/1.6-segment-merge` has to be true about.

use search::index::{Index, Posting};
use search::segment::{MAX_SEGMENTS, Segments};

fn segment(docs: &[(u64, &str)]) -> Index {
    let mut index = Index::new();
    for (doc, text) in docs {
        index.add(*doc, text);
    }
    index
}

#[test]
fn empty_segments_search_nothing_and_need_no_merge() {
    let mut segments = Segments::new();
    assert!(segments.is_empty());
    assert_eq!(segments.len(), 0);
    assert!(!segments.needs_merge());
    assert!(segments.search("a").is_empty());
    assert_eq!(segments.merge(), 0);
    assert_eq!(segments.len(), 0);
}

#[test]
fn a_search_asks_every_segment_and_merges_the_ids() {
    let mut segments = Segments::new();
    segments.push(segment(&[(1, "a b"), (3, "a")]));
    segments.push(segment(&[(2, "a")]));
    assert_eq!(segments.len(), 2);
    assert_eq!(segments.search("a"), [1, 2, 3]);
    assert_eq!(segments.search("b"), [1]);
    assert!(segments.search("zzz").is_empty());
}

#[test]
fn the_merge_threshold_is_max_segments() {
    assert_eq!(MAX_SEGMENTS, 4);
    let mut segments = Segments::new();
    for doc in 0..MAX_SEGMENTS {
        segments.push(segment(&[(doc as u64, "a")]));
    }
    assert!(!segments.needs_merge(), "four segments are allowed");
    segments.push(segment(&[(99, "a")]));
    assert!(segments.needs_merge(), "the fifth asks for a merge");
}

#[test]
fn merge_folds_every_segment_into_one_and_preserves_the_answers() {
    let mut segments = Segments::new();
    segments.push(segment(&[(1, "a b"), (4, "a")]));
    segments.push(segment(&[(2, "a"), (3, "b")]));
    segments.push(segment(&[(5, "a b")]));
    let before_a = segments.search("a");
    let before_b = segments.search("b");

    assert_eq!(segments.merge(), 3);
    assert_eq!(segments.len(), 1);
    assert!(!segments.needs_merge());
    assert_eq!(segments.search("a"), before_a);
    assert_eq!(segments.search("b"), before_b);
}

#[test]
fn merge_preserves_positions_and_document_lengths() {
    let mut segments = Segments::new();
    segments.push(segment(&[(1, "a b a"), (4, "a b")]));
    segments.push(segment(&[(2, "a a"), (3, "b a")]));
    assert_eq!(segments.merge(), 2);
    let merged = &segments.segments()[0];
    assert_eq!(
        merged.postings("a"),
        [
            Posting {
                doc: 1,
                positions: vec![0, 2],
            },
            Posting {
                doc: 2,
                positions: vec![0, 1],
            },
            Posting {
                doc: 3,
                positions: vec![1],
            },
            Posting {
                doc: 4,
                positions: vec![0],
            },
        ]
    );
    assert_eq!(
        merged.postings("b"),
        [
            Posting {
                doc: 1,
                positions: vec![1],
            },
            Posting {
                doc: 3,
                positions: vec![0],
            },
            Posting {
                doc: 4,
                positions: vec![1],
            },
        ]
    );
    assert_eq!(merged.doc_length(1), Some(3));
    assert_eq!(merged.doc_length(2), Some(2));
    assert_eq!(merged.doc_length(3), Some(2));
    assert_eq!(merged.doc_length(4), Some(2));
}

#[test]
fn a_document_present_in_two_segments_is_taken_from_the_latest() {
    let mut segments = Segments::new();
    segments.push(segment(&[(1, "a b a")]));
    segments.push(segment(&[(1, "c a")]));
    assert_eq!(segments.merge(), 2);
    let merged = &segments.segments()[0];
    assert_eq!(
        merged.postings("a"),
        [Posting {
            doc: 1,
            positions: vec![1],
        }]
    );
    assert!(merged.postings("b").is_empty());
    assert_eq!(merged.doc_length(1), Some(2));
    assert!(segments.search("b").is_empty());
    assert_eq!(segments.search("c"), [1]);
}

#[test]
fn merging_one_or_zero_segments_is_a_no_op() {
    let mut empty = Segments::new();
    assert_eq!(empty.merge(), 0);
    let mut one = Segments::new();
    one.push(segment(&[(1, "a")]));
    assert_eq!(one.merge(), 0);
    assert_eq!(one.len(), 1);
    assert_eq!(one.search("a"), [1]);
}

#[test]
fn the_design_page_names_the_segment_merge_and_its_cost() {
    let text = std::fs::read_to_string("docs/segments.md")
        .expect("docs/segments.md ships with the step — it is the design page");
    for heading in [
        "## The segment",
        "## The merge policy",
        "## Compaction or merge",
    ] {
        assert!(text.contains(heading), "the design page has no `{heading}`");
    }
    for term in [
        "segment",
        "merge",
        "compaction",
        "tombstone",
        "write amplification",
    ] {
        assert!(
            text.contains(term),
            "the design page does not mention `{term}`"
        );
    }
}
