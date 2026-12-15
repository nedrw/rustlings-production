//! What `search/1.7-sharding` has to be true about.

use std::collections::BTreeSet;

use search::index::Index;
use search::rank::{B, K1, bm25};
use search::shard::{Sharded, shard_of};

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
fn zero_shards_is_one_shard() {
    let sharded = Sharded::new(0);
    assert_eq!(sharded.shard_count(), 1);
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
fn top_matches_bm25_over_the_merged_corpus() {
    let mut sharded = Sharded::new(3);
    let mut single = Index::new();
    let docs = [(1u64, "a b"), (2, "a a b"), (7, "c"), (8, "a")];
    for (doc, text) in docs {
        sharded.add(doc, text);
        single.add(doc, text);
    }
    let query = ["a".to_owned()];
    let mut expected = bm25(&single, &query, K1, B);
    expected.truncate(2);
    assert_eq!(sharded.top(&query, 2), expected);
    assert_eq!(sharded.shard_count(), 3);
}

#[test]
fn an_empty_query_or_zero_limit_ranks_nothing() {
    let mut sharded = Sharded::new(2);
    sharded.add(1, "a");
    assert!(sharded.top(&[], 5).is_empty());
    assert!(sharded.top(&["a".to_owned()], 0).is_empty());
}
