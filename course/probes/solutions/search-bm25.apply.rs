//! probe = "search/bm25@apply"
//! title = "A hand-computable score, a length bias, and a tie-break by document id"
//! hint = "idf = ln(1 + (N - df + 0.5) / (df + 0.5)); each term adds idf * tf * (k1 + 1) / (tf + k1 * (1 - b + b * dl / avgdl)); sort score descending then id ascending."
//!
//! Step `search/1.4-bm25` turns the matching set into an order with one formula: term frequency
//! saturated by `k1`, inverse document frequency across the corpus, and a length penalty `b`.
//! This probe keeps the analysis helper and asks for [`idf`] and [`rank`].
//!
//! ## What you write
//!
//! * [`idf`] — `ln(1 + (documents - df + 0.5) / (df + 0.5))`;
//! * [`rank`] — score every document matching any query term with BM25(`k1`, `b`), drop documents
//!   that match none, and order by score descending then document id ascending. An empty query
//!   or an empty document list ranks nothing.
//!
//! ## What the tests ask
//!
//! `idf` is the BM25 formula; a hand-computed score matches; equal scores break by document id;
//! term frequency helps but saturates; a longer document scores lower unless `b = 0`; and unknown
//! terms, empty queries and empty corpora rank nothing.

/// Default term-frequency saturation.
pub const K1: f64 = 1.2;
/// Default length-normalization weight.
pub const B: f64 = 0.75;

/// One ranked hit.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// The document id.
    pub doc: u64,
    /// Its score under the formula.
    pub score: f64,
}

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

/// The BM25 inverse document frequency: a term in `df` of `documents` documents.
#[must_use]
pub fn idf(df: u64, documents: u64) -> f64 {
    let df = df as f64;
    let documents = documents as f64;
    (1.0 + (documents - df + 0.5) / (df + 0.5)).ln()
}

/// Score and rank the documents matching `query` with BM25(`k1`, `b`).
#[must_use]
pub fn rank(docs: &[(u64, &str)], query: &[&str], k1: f64, b: f64) -> Vec<Hit> {
    if docs.is_empty() || query.is_empty() {
        return Vec::new();
    }
    let texts: Vec<(u64, Vec<String>)> =
        docs.iter().map(|(doc, text)| (*doc, terms(text))).collect();
    let total: usize = texts.iter().map(|(_, tokens)| tokens.len()).sum();
    let average = (total as f64 / texts.len() as f64).max(f64::EPSILON);
    let mut scores: std::collections::BTreeMap<u64, f64> = std::collections::BTreeMap::new();
    for term in query {
        let term = term.to_lowercase();
        let df = texts
            .iter()
            .filter(|(_, tokens)| tokens.contains(&term))
            .count() as u64;
        if df == 0 {
            continue;
        }
        let idf = idf(df, texts.len() as u64);
        for (doc, tokens) in &texts {
            let tf = tokens.iter().filter(|word| **word == term).count() as f64;
            if tf == 0.0 {
                continue;
            }
            let length = tokens.len() as f64;
            let denominator = tf + k1 * (1.0 - b + b * length / average);
            if denominator > 0.0 {
                *scores.entry(*doc).or_insert(0.0) += idf * (tf * (k1 + 1.0)) / denominator;
            }
        }
    }
    let mut hits: Vec<Hit> = scores
        .into_iter()
        .map(|(doc, score)| Hit { doc, score })
        .collect();
    hits.sort_by(|left, right| {
        right
            .score
            .total_cmp(&left.score)
            .then_with(|| left.doc.cmp(&right.doc))
    });
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score_of(hits: &[Hit], doc: u64) -> f64 {
        hits.iter()
            .find(|hit| hit.doc == doc)
            .map_or(f64::NAN, |hit| hit.score)
    }

    #[test]
    fn idf_is_the_bm25_formula() {
        assert!((idf(1, 2) - 2.0_f64.ln()).abs() < 1e-12);
        assert!((idf(2, 3) - 1.6_f64.ln()).abs() < 1e-12);
    }

    #[test]
    fn a_hand_computable_score_matches_the_formula() {
        let docs = [(1u64, "a b"), (2, "a a b"), (3, "c")];
        let hits = rank(&docs, &["a"], K1, B);
        assert_eq!(hits.len(), 2);
        let idf_a = 1.6_f64.ln();
        let doc1 = idf_a;
        let doc2 = idf_a * (2.0 * (K1 + 1.0)) / (2.0 + K1 * (1.0 - B + B * 3.0 / 2.0));
        assert!((hits[0].score - doc2).abs() < 1e-9, "{:?}", hits[0]);
        assert!((hits[1].score - doc1).abs() < 1e-9, "{:?}", hits[1]);
        assert_eq!(hits[0].doc, 2);
        assert_eq!(hits[1].doc, 1);
    }

    #[test]
    fn equal_scores_are_broken_by_document_id() {
        let docs = [(5u64, "a"), (2, "a")];
        let hits = rank(&docs, &["a"], K1, B);
        let docs: Vec<u64> = hits.iter().map(|hit| hit.doc).collect();
        assert_eq!(docs, [2, 5]);
        assert!((hits[0].score - hits[1].score).abs() < 1e-12);
    }

    #[test]
    fn term_frequency_helps_but_saturates() {
        let docs = [
            (1u64, "a"),
            (2, "a a a a a a a a a a"),
            (3, "b c d e f g h i j k"),
        ];
        let hits = rank(&docs, &["a"], K1, B);
        assert_eq!(hits[0].doc, 2);
        assert!(hits[0].score > hits[1].score);
        assert!(
            hits[0].score < hits[1].score * 10.0,
            "ten occurrences must stay well below ten times one: {hits:?}"
        );
    }

    #[test]
    fn a_longer_document_scores_lower_unless_b_is_zero() {
        let docs = [(1u64, "a"), (2, "a b")];
        let normal = rank(&docs, &["a"], K1, B);
        assert_eq!(normal[0].doc, 1, "the shorter document wins with b = {B}");
        let flat = rank(&docs, &["a"], K1, 0.0);
        assert!((score_of(&flat, 1) - score_of(&flat, 2)).abs() < 1e-12);
        assert!((score_of(&flat, 1) - 1.2_f64.ln()).abs() < 1e-9);
    }

    #[test]
    fn unknown_terms_and_empty_inputs_rank_nothing() {
        let docs = [(1u64, "a b")];
        assert!(rank(&docs, &["zzz"], K1, B).is_empty());
        assert!(rank(&docs, &[], K1, B).is_empty());
        assert!(rank(&[], &["a"], K1, B).is_empty());
    }
}
