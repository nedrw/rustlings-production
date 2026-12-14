//! What `search/1.1-analysis` has to be true about.

use search::{Token, analyze};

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
                position: 0
            },
            Token {
                term: "world".to_owned(),
                position: 1
            }
        ]
    );
}

#[test]
fn case_is_folded_to_lowercase() {
    assert_eq!(terms("Rust RUST rUsT"), ["rust", "rust", "rust"]);
}

#[test]
fn positions_follow_the_token_stream_not_the_bytes() {
    let tokens = analyze("a1 b, c");
    let positions: Vec<usize> = tokens.iter().map(|token| token.position).collect();
    assert_eq!(positions, [0, 1, 2]);
    assert_eq!(terms("a1 b, c"), ["a1", "b", "c"]);
}

#[test]
fn non_alphanumeric_characters_are_separators() {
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
