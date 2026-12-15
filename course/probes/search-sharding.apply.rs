//! probe = "search/sharding@apply"
//! title = "The key picks the shard, a query fans out to all of them, and top-k merges the corpus"
//! hint = "Hash the document id deterministically (zero shards means one); route adds by that shard; search every shard and merge the ids; score the merged corpus and truncate to the limit."
//!
//! Step `search/1.7-sharding` splits one index across shards: a document's shard comes from its
//! id, a term query asks every shard and merges the ids, and `top` ranks the merged corpus. This
//! probe provides [`tokens`] and [`rank`] so the exercise is routing, fan-out and merging.
//!
//! ## What you write
//!
//! * [`shard_of`] — a deterministic hash of `doc` modulo `shards`, with zero treated as one;
//! * [`Sharded::new`] / [`Sharded::shard_count`] — at least one shard;
//! * [`Sharded::add`] — route the document by its id, replacing an earlier copy of the same id,
//!   and answer the shard;
//! * [`Sharded::search`] — ask every shard for the term and answer the merged ids, ascending and
//!   unique;
//! * [`Sharded::top`] — rank the merged corpus with [`rank`] and truncate to `limit`.
//!
//! ## What the tests ask
//!
//! `shard_of` is deterministic, in range, and spreads 100 ids over four shards; `add` routes by id
//! and answers the shard; a search fans out to every shard and merges the ids; `top` matches
//! [`rank`] over the merged corpus; and an empty query or zero limit ranks nothing.

use std::collections::BTreeMap;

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
pub fn tokens(text: &str) -> Vec<String> {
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

/// BM25 over `docs`; given so the exercise stays about routing and merging.
#[must_use]
pub fn rank(docs: &[(u64, &str)], query: &[&str]) -> Vec<Hit> {
    if docs.is_empty() || query.is_empty() {
        return Vec::new();
    }
    let texts: Vec<(u64, Vec<String>)> = docs
        .iter()
        .map(|(doc, text)| (*doc, tokens(text)))
        .collect();
    let total: usize = texts.iter().map(|(_, terms)| terms.len()).sum();
    let average = (total as f64 / texts.len() as f64).max(f64::EPSILON);
    let mut scores: BTreeMap<u64, f64> = BTreeMap::new();
    for term in query {
        let term = term.to_lowercase();
        let df = texts
            .iter()
            .filter(|(_, terms)| terms.contains(&term))
            .count() as f64;
        if df == 0.0 {
            continue;
        }
        let idf = (1.0 + (texts.len() as f64 - df + 0.5) / (df + 0.5)).ln();
        for (doc, terms) in &texts {
            let tf = terms.iter().filter(|word| **word == term).count() as f64;
            if tf == 0.0 {
                continue;
            }
            let length = terms.len() as f64;
            let denominator = tf + K1 * (1.0 - B + B * length / average);
            if denominator > 0.0 {
                *scores.entry(*doc).or_insert(0.0) += idf * (tf * (K1 + 1.0)) / denominator;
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

/// The shard a document id belongs to (`shards` is treated as at least 1).
#[must_use]
pub fn shard_of(doc: u64, shards: u64) -> u64 {
    let _ = (doc, shards);
    todo!("deterministic hash of the document id modulo max(shards, 1)")
}

/// A set of shards.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct Sharded {
    shards: Vec<Vec<(u64, String)>>,
}

impl Sharded {
    /// `shards` empty shards (at least one).
    #[must_use]
    pub fn new(shards: u64) -> Self {
        let _ = shards;
        todo!("make at least one shard")
    }

    /// How many shards there are.
    #[must_use]
    pub fn shard_count(&self) -> usize {
        todo!("count the shards")
    }

    /// Add a document to the shard its id maps to; answer that shard.
    pub fn add(&mut self, doc: u64, text: &str) -> u64 {
        let _ = (doc, text);
        todo!("route the document by its id and answer the shard")
    }

    /// Ask every shard for `term` and merge the document ids, ascending.
    #[must_use]
    pub fn search(&self, term: &str) -> Vec<u64> {
        let _ = term;
        todo!("search every shard and merge the ids")
    }

    /// The top `limit` documents for `query` over all shards.
    #[must_use]
    pub fn top(&self, query: &[&str], limit: usize) -> Vec<Hit> {
        let _ = (query, limit);
        todo!("rank the merged corpus and truncate to limit")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn shard_of_is_deterministic_and_in_range() {
        for doc in 0..50u64 {
            let shard = shard_of(doc, 4);
            assert!(shard < 4, "{doc} mapped to {shard}");
            assert_eq!(shard, shard_of(doc, 4));
        }
        assert_eq!(shard_of(7, 0), 0, "zero shards is treated as one");
    }

    #[test]
    fn documents_spread_over_the_shards() {
        let shards: BTreeSet<u64> = (0..100u64).map(|doc| shard_of(doc, 4)).collect();
        assert_eq!(shards.len(), 4, "{shards:?}");
    }

    #[test]
    fn add_routes_a_document_by_its_id_and_answers_the_shard() {
        let mut sharded = Sharded::new(3);
        assert_eq!(sharded.shard_count(), 3);
        let shard = sharded.add(10, "a b");
        assert_eq!(shard, shard_of(10, 3));
        assert_eq!(sharded.search("a"), [10]);
        assert_eq!(sharded.search("b"), [10]);
    }

    #[test]
    fn a_search_fans_out_to_every_shard_and_merges_the_ids() {
        let mut sharded = Sharded::new(4);
        for doc in 1..=10u64 {
            sharded.add(doc, "common term");
        }
        assert_eq!(sharded.search("common"), (1..=10).collect::<Vec<u64>>());
        sharded.add(42, "only42");
        assert_eq!(sharded.search("only42"), [42]);
        assert!(sharded.search("missing").is_empty());
    }

    #[test]
    fn top_matches_rank_over_the_merged_corpus() {
        let docs = [(1u64, "a b"), (2, "a a b"), (7, "c"), (8, "a")];
        let mut sharded = Sharded::new(3);
        for (doc, text) in docs {
            sharded.add(doc, text);
        }
        let mut expected = rank(&docs, &["a"]);
        expected.truncate(2);
        assert_eq!(sharded.top(&["a"], 2), expected);
        assert_eq!(sharded.shard_count(), 3);
    }

    #[test]
    fn an_empty_query_or_zero_limit_ranks_nothing() {
        let mut sharded = Sharded::new(2);
        sharded.add(1, "a");
        assert!(sharded.top(&[], 5).is_empty());
        assert!(sharded.top(&["a"], 0).is_empty());
    }
}
