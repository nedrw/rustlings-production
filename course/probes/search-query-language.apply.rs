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
    let _ = (docs, query);
    todo!("parse the query and evaluate it against the documents; errors carry their offset")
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
