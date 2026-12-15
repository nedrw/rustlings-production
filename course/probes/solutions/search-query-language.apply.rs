//! probe = "search/query-language@apply"
//! title = "Precedence, phrases, and a syntax error that names its byte offset"
//! hint = "`not` binds tightest, then `and`, then `or`, all left-associative; a phrase needs consecutive positions in order; every error carries the byte offset where parsing stopped."
//!
//! Step `search/1.3-query-language` parses terms, quoted phrases and the three Boolean operators,
//! then evaluates the tree against an inverted index. This probe keeps the analysis helper and
//! asks for one function that parses and executes a query.
//!
//! ## What you write
//!
//! [`search`] — parse `query` and answer the matching document ids, ascending:
//!
//! * words and operators are case-insensitive; a quoted phrase splits into lowercase words;
//! * precedence is `not`, then `and`, then `or`, left-associative;
//! * a phrase matches when its words occur at consecutive positions in order;
//! * `not` is every document in `docs` minus the inner query's matches;
//! * a syntax error carries the byte offset where parsing stopped.
//!
//! ## What the tests ask
//!
//! Precedence is not, then and, then or; a phrase needs consecutive positions in order; `not` is
//! relative to the documents; syntax errors name their byte offset; and an unknown term matches
//! nothing.

/// A syntax error and the byte offset it was found at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Byte offset in the query text.
    pub offset: usize,
    /// What was wrong.
    pub message: String,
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

/// Parse `query` and answer the document ids in `docs` that match it, ascending.
///
/// # Errors
///
/// [`ParseError`] with the byte offset of the unexpected character or the missing operand.
pub fn search(docs: &[(u64, &str)], query: &str) -> Result<Vec<u64>, ParseError> {
    use std::collections::{BTreeMap, BTreeSet};

    type Postings = BTreeMap<String, BTreeMap<u64, Vec<usize>>>;

    fn build_index(docs: &[(u64, &str)]) -> Postings {
        let mut index: Postings = BTreeMap::new();
        for (doc, text) in docs {
            for (term, position) in tokens(text) {
                index
                    .entry(term)
                    .or_default()
                    .entry(*doc)
                    .or_default()
                    .push(position);
            }
        }
        index
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Query {
        Term(String),
        Phrase(Vec<String>),
        And(Box<Query>, Box<Query>),
        Or(Box<Query>, Box<Query>),
        Not(Box<Query>),
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Piece {
        Word(String, usize),
        Phrase(Vec<String>, usize),
    }

    fn lex(text: &str) -> Result<Vec<Piece>, ParseError> {
        let mut pieces = Vec::new();
        let bytes = text.as_bytes();
        let mut index = 0usize;
        while index < bytes.len() {
            let byte = bytes.get(index).copied().unwrap_or(b' ');
            if byte.is_ascii_whitespace() {
                index = index.saturating_add(1);
                continue;
            }
            if byte == b'"' {
                let start = index;
                index = index.saturating_add(1);
                let mut words = Vec::new();
                let mut current = String::new();
                let mut closed = false;
                while index < bytes.len() {
                    let byte = bytes.get(index).copied().unwrap_or(b' ');
                    if byte == b'"' {
                        if !current.is_empty() {
                            words.push(std::mem::take(&mut current));
                        }
                        closed = true;
                        index = index.saturating_add(1);
                        break;
                    }
                    if byte.is_ascii_alphanumeric() {
                        current.push((byte as char).to_ascii_lowercase());
                    } else if byte.is_ascii_whitespace() {
                        if !current.is_empty() {
                            words.push(std::mem::take(&mut current));
                        }
                    } else {
                        return Err(ParseError {
                            offset: index,
                            message: format!("unexpected character `{}` in a phrase", byte as char),
                        });
                    }
                    index = index.saturating_add(1);
                }
                if !closed {
                    return Err(ParseError {
                        offset: start,
                        message: "unterminated phrase".to_owned(),
                    });
                }
                if words.is_empty() {
                    return Err(ParseError {
                        offset: start,
                        message: "an empty phrase matches nothing".to_owned(),
                    });
                }
                pieces.push(Piece::Phrase(words, start));
                continue;
            }
            if byte.is_ascii_alphanumeric() {
                let start = index;
                let mut word = String::new();
                while index < bytes.len() {
                    let byte = bytes.get(index).copied().unwrap_or(b' ');
                    if byte.is_ascii_alphanumeric() {
                        word.push((byte as char).to_ascii_lowercase());
                        index = index.saturating_add(1);
                    } else {
                        break;
                    }
                }
                pieces.push(Piece::Word(word, start));
                continue;
            }
            return Err(ParseError {
                offset: index,
                message: format!("unexpected character `{}`", byte as char),
            });
        }
        Ok(pieces)
    }

    struct Parser {
        pieces: Vec<Piece>,
        cursor: usize,
        end: usize,
    }

    impl Parser {
        fn peek_operator(&self, operator: &str) -> bool {
            matches!(
                self.pieces.get(self.cursor),
                Some(Piece::Word(word, _)) if word == operator
            )
        }

        fn offset_here(&self) -> usize {
            self.pieces
                .get(self.cursor)
                .map_or(self.end, |piece| match piece {
                    Piece::Word(_, offset) | Piece::Phrase(_, offset) => *offset,
                })
        }

        fn parse_or(&mut self) -> Result<Query, ParseError> {
            let mut left = self.parse_and()?;
            while self.peek_operator("or") {
                self.cursor = self.cursor.saturating_add(1);
                let right = self.parse_and()?;
                left = Query::Or(Box::new(left), Box::new(right));
            }
            Ok(left)
        }

        fn parse_and(&mut self) -> Result<Query, ParseError> {
            let mut left = self.parse_not()?;
            while self.peek_operator("and") {
                self.cursor = self.cursor.saturating_add(1);
                let right = self.parse_not()?;
                left = Query::And(Box::new(left), Box::new(right));
            }
            Ok(left)
        }

        fn parse_not(&mut self) -> Result<Query, ParseError> {
            if self.peek_operator("not") {
                self.cursor = self.cursor.saturating_add(1);
                let inner = self.parse_not()?;
                return Ok(Query::Not(Box::new(inner)));
            }
            self.parse_primary()
        }

        fn parse_primary(&mut self) -> Result<Query, ParseError> {
            let offset = self.offset_here();
            let Some(piece) = self.pieces.get(self.cursor).cloned() else {
                return Err(ParseError {
                    offset,
                    message: "expected a term or a phrase".to_owned(),
                });
            };
            match piece {
                Piece::Phrase(words, _) => {
                    self.cursor = self.cursor.saturating_add(1);
                    Ok(Query::Phrase(words))
                }
                Piece::Word(word, _) => {
                    if matches!(word.as_str(), "and" | "or" | "not") {
                        return Err(ParseError {
                            offset,
                            message: format!("`{word}` is an operator here, not a term"),
                        });
                    }
                    self.cursor = self.cursor.saturating_add(1);
                    Ok(Query::Term(word))
                }
            }
        }
    }

    fn parse(text: &str) -> Result<Query, ParseError> {
        let pieces = lex(text)?;
        let mut parser = Parser {
            pieces,
            cursor: 0,
            end: text.len(),
        };
        if parser.pieces.is_empty() {
            return Err(ParseError {
                offset: 0,
                message: "an empty query matches nothing".to_owned(),
            });
        }
        let query = parser.parse_or()?;
        if parser.cursor < parser.pieces.len() {
            return Err(ParseError {
                offset: parser.offset_here(),
                message: "expected `and`, `or` or the end of the query".to_owned(),
            });
        }
        Ok(query)
    }

    fn phrase_matches(index: &Postings, words: &[String]) -> BTreeSet<u64> {
        let mut docs = BTreeSet::new();
        let Some((first, rest)) = words.split_first() else {
            return docs;
        };
        let Some(first_map) = index.get(first) else {
            return docs;
        };
        for (&doc, positions) in first_map {
            'starts: for &start in positions {
                for (offset, word) in rest.iter().enumerate() {
                    let wanted = start.saturating_add(offset).saturating_add(1);
                    let Some(found) = index.get(word).and_then(|map| map.get(&doc)) else {
                        continue 'starts;
                    };
                    if !found.contains(&wanted) {
                        continue 'starts;
                    }
                }
                docs.insert(doc);
                break;
            }
        }
        docs
    }

    fn evaluate(query: &Query, index: &Postings, all: &BTreeSet<u64>) -> BTreeSet<u64> {
        match query {
            Query::Term(term) => index
                .get(term)
                .map(|map| map.keys().copied().collect())
                .unwrap_or_default(),
            Query::Phrase(words) => phrase_matches(index, words),
            Query::And(left, right) => evaluate(left, index, all)
                .intersection(&evaluate(right, index, all))
                .copied()
                .collect(),
            Query::Or(left, right) => evaluate(left, index, all)
                .union(&evaluate(right, index, all))
                .copied()
                .collect(),
            Query::Not(inner) => all
                .difference(&evaluate(inner, index, all))
                .copied()
                .collect(),
        }
    }

    let parsed = parse(query)?;
    let index = build_index(docs);
    let all: BTreeSet<u64> = docs.iter().map(|(doc, _)| *doc).collect();
    Ok(evaluate(&parsed, &index, &all).into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCS: &[(u64, &str)] = &[(1, "a b c"), (2, "a c b"), (3, "b c")];
    const SMALL: &[(u64, &str)] = &[(1, "a"), (2, "b"), (3, "b c")];

    #[test]
    fn precedence_is_not_then_and_then_or() {
        assert_eq!(search(SMALL, "a or b and c").expect("parse"), [1, 3]);
        assert_eq!(search(SMALL, "a and b or c").expect("parse"), [3]);
    }

    #[test]
    fn boolean_execution_matches_the_parsed_structure() {
        assert_eq!(search(DOCS, "a").expect("parse"), [1, 2]);
        assert_eq!(search(DOCS, "a and b").expect("parse"), [1, 2]);
        assert_eq!(search(DOCS, "a and c").expect("parse"), [1, 2]);
        assert_eq!(search(DOCS, "not a").expect("parse"), [3]);
        assert!(search(DOCS, "a and not b").expect("parse").is_empty());
        assert!(search(DOCS, "zzz").expect("parse").is_empty());
    }

    #[test]
    fn phrase_execution_needs_consecutive_positions_in_order() {
        assert_eq!(search(DOCS, "\"a b\"").expect("parse"), [1]);
        assert_eq!(search(DOCS, "\"b c\"").expect("parse"), [1, 3]);
        assert_eq!(search(DOCS, "\"a c\"").expect("parse"), [2]);
        assert!(search(DOCS, "\"c a\"").expect("parse").is_empty());
    }

    #[test]
    fn syntax_errors_name_their_byte_offset() {
        let docs = &[(1, "a")];
        let bad_char = search(docs, "a & b").expect_err("a `&` is not a query token");
        assert_eq!(bad_char.offset, 2);
        assert!(
            bad_char.message.contains("unexpected character"),
            "{bad_char:?}"
        );

        let unclosed = search(docs, "\"a b").expect_err("an unclosed phrase");
        assert_eq!(unclosed.offset, 0);
        assert!(unclosed.message.contains("unterminated"), "{unclosed:?}");

        let empty_phrase = search(docs, "\"\"").expect_err("an empty phrase");
        assert_eq!(empty_phrase.offset, 0);

        let missing = search(docs, "a and").expect_err("no operand after and");
        assert_eq!(missing.offset, 5);
        assert!(missing.message.contains("expected a term"), "{missing:?}");

        let implicit = search(docs, "a b").expect_err("two terms without an operator");
        assert_eq!(implicit.offset, 2);
        assert!(implicit.message.contains("expected `and`"), "{implicit:?}");

        let bare_operator = search(docs, "and b").expect_err("an operator in operand position");
        assert_eq!(bare_operator.offset, 0);
    }
}
