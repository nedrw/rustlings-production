//! probe = "search/analysis@apply"
//! title = "Lowercase runs of letters and digits, with a position that counts tokens"
//! hint = "Split on every non-alphanumeric ASCII character (underscore included), fold case, and number the tokens from 0 in order."
//!
//! Step `search/1.1-analysis` turns text into the terms a lookup uses: ASCII alphanumeric runs
//! become lowercase terms, everything else separates, and a position is a token index rather than
//! a byte offset.
//!
//! ## What you write
//!
//! [`analyze`] — return every token in order, with its `term` and `position` (starting at 0).
//!
//! ## What the tests ask
//!
//! Punctuation splits words and positions count tokens; case folds; underscores and hyphens
//! separate; digits stay in a term; and empty or punctuation-only text produces nothing.

/// One token: a lowercase term and its position in the token stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The normalized term.
    pub term: String,
    /// The token's position, starting at 0.
    pub position: usize,
}

/// Analyze `text`: lowercase ASCII alphanumeric runs with positions from 0.
#[must_use]
pub fn analyze(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if character.is_ascii_alphanumeric() {
            current.push(character.to_ascii_lowercase());
        } else if !current.is_empty() {
            let position = tokens.len();
            tokens.push(Token {
                term: std::mem::take(&mut current),
                position,
            });
        }
    }
    if !current.is_empty() {
        let position = tokens.len();
        tokens.push(Token {
            term: current,
            position,
        });
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(text: &str) -> Vec<String> {
        analyze(text).into_iter().map(|token| token.term).collect()
    }

    #[test]
    fn punctuation_splits_words_and_positions_count_tokens() {
        assert_eq!(
            analyze("Hello, World!"),
            [
                Token {
                    term: "hello".to_owned(),
                    position: 0,
                },
                Token {
                    term: "world".to_owned(),
                    position: 1,
                },
            ]
        );
    }

    #[test]
    fn case_is_folded_to_lowercase() {
        assert_eq!(terms("Rust RUST rUsT"), ["rust", "rust", "rust"]);
    }

    #[test]
    fn positions_follow_the_token_stream_not_the_bytes() {
        let positions: Vec<usize> = analyze("a1 b, c")
            .iter()
            .map(|token| token.position)
            .collect();
        assert_eq!(positions, [0, 1, 2]);
        assert_eq!(terms("a1 b, c"), ["a1", "b", "c"]);
    }

    #[test]
    fn underscores_and_hyphens_are_separators() {
        assert_eq!(terms("foo-bar_baz"), ["foo", "bar", "baz"]);
        assert_eq!(terms("x / y"), ["x", "y"]);
    }

    #[test]
    fn digits_are_part_of_a_term() {
        assert_eq!(terms("x1 42"), ["x1", "42"]);
    }

    #[test]
    fn empty_and_punctuation_only_text_produce_no_tokens() {
        assert!(analyze("").is_empty());
        assert!(analyze(" ... --- !!! ").is_empty());
    }
}
