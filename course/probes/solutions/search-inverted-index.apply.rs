//! probe = "search/inverted-index@apply"
//! title = "Each term knows its documents and every position, sorted by document id"
//! hint = "Group the tokens by term; keep each term's documents sorted by id, keep the positions in order, and let a later document with the same id replace the earlier one."
//!
//! Step `search/1.2-inverted-index` flips the per-document token stream into the map a lookup
//! reads: term to posting list. This probe keeps the analysis helper and asks for [`build`].
//!
//! ## What you write
//!
//! [`build`] — build the inverted index from `(document id, text)` pairs:
//!
//! * analyze each text with [`tokens`];
//! * a term maps to postings sorted by document id;
//! * a posting holds every position of the term in that document, in order;
//! * adding the same document id again replaces the postings it had before.
//!
//! ## What the tests ask
//!
//! An empty input builds nothing; positions come back in order; posting lists sort by document
//! id whatever order documents arrive; a repeated document id replaces its old terms; and an
//! unknown term answers an empty list.

use std::collections::BTreeMap;

/// One document's entry for one term.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posting {
    /// The document id.
    pub doc: u64,
    /// The positions the term appears at, in order.
    pub positions: Vec<usize>,
}

/// The tokens of `text`: lowercase ASCII alphanumeric runs with positions from 0.
#[must_use]
pub fn tokens(text: &str) -> Vec<(String, usize)> {
    let mut tokens: Vec<(String, usize)> = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if character.is_ascii_alphanumeric() {
            current.push(character.to_ascii_lowercase());
        } else if !current.is_empty() {
            let position = tokens.len();
            tokens.push((std::mem::take(&mut current), position));
        }
    }
    if !current.is_empty() {
        let position = tokens.len();
        tokens.push((current, position));
    }
    tokens
}

/// The posting list for `term`, empty when the term is unknown.
#[must_use]
pub fn postings(index: &BTreeMap<String, Vec<Posting>>, term: &str) -> Vec<Posting> {
    index.get(term).cloned().unwrap_or_default()
}

/// Build the inverted index for `docs`.
#[must_use]
pub fn build(docs: &[(u64, &str)]) -> BTreeMap<String, Vec<Posting>> {
    let mut index: BTreeMap<String, Vec<Posting>> = BTreeMap::new();
    for (doc, text) in docs {
        for list in index.values_mut() {
            list.retain(|posting| posting.doc != *doc);
        }
        index.retain(|_, list| !list.is_empty());
        for (term, position) in tokens(text) {
            let list = index.entry(term).or_default();
            match list.iter_mut().find(|posting| posting.doc == *doc) {
                Some(posting) => posting.positions.push(position),
                None => {
                    let at = list.partition_point(|posting| posting.doc < *doc);
                    list.insert(
                        at,
                        Posting {
                            doc: *doc,
                            positions: vec![position],
                        },
                    );
                }
            }
        }
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_input_builds_nothing() {
        let index = build(&[]);
        assert!(index.is_empty());
        assert!(postings(&index, "a").is_empty());
    }

    #[test]
    fn a_term_lists_its_documents_with_every_position() {
        let index = build(&[(1, "a b a"), (2, "b c")]);
        assert_eq!(
            postings(&index, "a"),
            [Posting {
                doc: 1,
                positions: vec![0, 2],
            }]
        );
        assert_eq!(
            postings(&index, "b"),
            [
                Posting {
                    doc: 1,
                    positions: vec![1],
                },
                Posting {
                    doc: 2,
                    positions: vec![0],
                },
            ]
        );
        assert_eq!(
            postings(&index, "c"),
            [Posting {
                doc: 2,
                positions: vec![1],
            }]
        );
    }

    #[test]
    fn posting_lists_sort_by_document_id_whatever_order_documents_arrive() {
        let index = build(&[(9, "x"), (2, "x"), (5, "x")]);
        let docs: Vec<u64> = postings(&index, "x")
            .iter()
            .map(|posting| posting.doc)
            .collect();
        assert_eq!(docs, [2, 5, 9]);
    }

    #[test]
    fn a_repeated_document_id_replaces_its_old_terms() {
        let index = build(&[(1, "a b a"), (2, "b c"), (1, "c")]);
        assert!(postings(&index, "a").is_empty());
        assert!(postings(&index, "b").iter().all(|posting| posting.doc != 1));
        let docs: Vec<u64> = postings(&index, "c")
            .iter()
            .map(|posting| posting.doc)
            .collect();
        assert_eq!(docs, [1, 2]);
    }

    #[test]
    fn an_unknown_term_answers_an_empty_list() {
        let index = build(&[(1, "a")]);
        assert!(postings(&index, "zzz").is_empty());
    }
}
