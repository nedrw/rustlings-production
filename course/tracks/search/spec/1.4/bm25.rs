//! What `search/1.4-bm25` has to be true about.

use search::index::Index;
use search::rank::{B, Hit, K1, bm25, idf};

fn corpus() -> Index {
    let mut index = Index::new();
    index.add(1, "a b");
    index.add(2, "a a b");
    index.add(3, "c");
    index
}

#[test]
fn idf_is_the_bm25_formula() {
    assert!((idf(1, 2) - 2.0_f64.ln()).abs() < 1e-12);
    assert!((idf(2, 3) - 1.6_f64.ln()).abs() < 1e-12);
}

#[test]
fn a_hand_computable_score_matches_the_formula() {
    let index = corpus();
    let hits = bm25(&index, &["a".to_owned()], K1, B);
    assert_eq!(hits.len(), 2);
    let idf_a = 1.6_f64.ln();
    let doc1 = idf_a; // tf 1, dl 2, avg 2: numerator = 1*2.2, denominator = 1 + 1.2
    let doc2 = idf_a * (2.0 * 2.2) / (2.0 + 1.2 * (0.25 + 0.75 * 1.5));
    assert!((hits[0].score - doc2).abs() < 1e-9, "{:?}", hits[0]);
    assert!((hits[1].score - doc1).abs() < 1e-9, "{:?}", hits[1]);
    assert_eq!(hits[0].doc, 2);
    assert_eq!(hits[1].doc, 1);
}

#[test]
fn equal_scores_are_broken_by_document_id() {
    let mut index = Index::new();
    index.add(5, "a");
    index.add(2, "a");
    let hits = bm25(&index, &["a".to_owned()], K1, B);
    assert_eq!(
        hits,
        [
            Hit {
                doc: 2,
                score: hits[0].score
            },
            Hit {
                doc: 5,
                score: hits[0].score
            }
        ]
    );
}

#[test]
fn term_frequency_helps_but_saturates() {
    let mut index = Index::new();
    index.add(1, "a");
    index.add(2, "a a a a a a a a a a");
    index.add(3, "b c d e f g h i j k");
    let hits = bm25(&index, &["a".to_owned()], K1, B);
    assert_eq!(hits[0].doc, 2);
    assert!(hits[0].score > hits[1].score);
    assert!(
        hits[0].score < hits[1].score * 10.0,
        "saturation should keep ten occurrences below ten times one: {:?}",
        hits
    );
}

#[test]
fn a_longer_document_with_the_same_term_scores_lower_unless_b_is_zero() {
    let mut index = Index::new();
    index.add(1, "a");
    index.add(2, "a b");
    let normal = bm25(&index, &["a".to_owned()], K1, B);
    assert_eq!(normal[0].doc, 1, "the shorter document wins with b = {B}");
    let flat = bm25(&index, &["a".to_owned()], K1, 0.0);
    assert!((flat[0].score - flat[1].score).abs() < 1e-12);
    assert!((flat[0].score - 1.2_f64.ln()).abs() < 1e-9);
}

#[test]
fn unknown_terms_empty_queries_and_empty_indexes_rank_nothing() {
    let index = corpus();
    assert!(bm25(&index, &["zzz".to_owned()], K1, B).is_empty());
    assert!(bm25(&index, &[], K1, B).is_empty());
    assert!(bm25(&Index::new(), &["a".to_owned()], K1, B).is_empty());
}
