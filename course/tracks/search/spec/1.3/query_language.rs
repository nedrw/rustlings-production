//! What `search/1.3-query-language` has to be true about.

use search::index::Index;
use search::query::{Query, execute, parse};

fn index() -> Index {
    let mut index = Index::new();
    index.add(1, "a b c");
    index.add(2, "a c b");
    index.add(3, "b c");
    index
}

#[test]
fn a_bare_word_parses_to_a_term() {
    assert_eq!(
        parse("rust").expect("parse"),
        Query::Term("rust".to_owned())
    );
    assert_eq!(
        parse("Rust").expect("parse"),
        Query::Term("rust".to_owned())
    );
}

#[test]
fn precedence_is_not_then_and_then_or() {
    assert_eq!(
        parse("a or b and c").expect("parse"),
        Query::Or(
            Box::new(Query::Term("a".to_owned())),
            Box::new(Query::And(
                Box::new(Query::Term("b".to_owned())),
                Box::new(Query::Term("c".to_owned()))
            ))
        )
    );
    assert_eq!(
        parse("not a and b").expect("parse"),
        Query::And(
            Box::new(Query::Not(Box::new(Query::Term("a".to_owned())))),
            Box::new(Query::Term("b".to_owned()))
        )
    );
    assert_eq!(
        parse("a and b and c").expect("parse"),
        Query::And(
            Box::new(Query::And(
                Box::new(Query::Term("a".to_owned())),
                Box::new(Query::Term("b".to_owned()))
            )),
            Box::new(Query::Term("c".to_owned()))
        )
    );
}

#[test]
fn a_quoted_phrase_is_one_primary() {
    assert_eq!(
        parse("\"a b\"").expect("parse"),
        Query::Phrase(vec!["a".to_owned(), "b".to_owned()])
    );
    assert_eq!(
        parse("x or \"a b\"").expect("parse"),
        Query::Or(
            Box::new(Query::Term("x".to_owned())),
            Box::new(Query::Phrase(vec!["a".to_owned(), "b".to_owned()]))
        )
    );
}

#[test]
fn syntax_errors_name_their_byte_offset() {
    let bad_char = parse("a & b").expect_err("a `&` is not a query token");
    assert_eq!(bad_char.offset, 2);
    assert!(
        bad_char.message.contains("unexpected character"),
        "{bad_char}"
    );

    let unclosed = parse("\"a b").expect_err("an unclosed phrase");
    assert_eq!(unclosed.offset, 0);
    assert!(unclosed.message.contains("unterminated"), "{unclosed}");

    let empty_phrase = parse("\"\"").expect_err("an empty phrase");
    assert_eq!(empty_phrase.offset, 0);

    let missing = parse("a and").expect_err("no operand after and");
    assert_eq!(missing.offset, 5);
    assert!(missing.message.contains("expected a term"), "{missing}");

    let implicit = parse("a b").expect_err("two terms without an operator");
    assert_eq!(implicit.offset, 2);
    assert!(implicit.message.contains("expected `and`"), "{implicit}");

    let bare_operator = parse("and b").expect_err("an operator in operand position");
    assert_eq!(bare_operator.offset, 0);
}

#[test]
fn boolean_execution_matches_the_parsed_structure() {
    let index = index();
    assert_eq!(execute(&index, &parse("a").expect("parse")), [1, 2]);
    assert_eq!(execute(&index, &parse("a and b").expect("parse")), [1, 2]);
    assert_eq!(execute(&index, &parse("a and c").expect("parse")), [1, 2]);
    assert_eq!(
        execute(&index, &parse("a and b or c").expect("parse")),
        [1, 2, 3],
        "name=3 matches `c`, not `a and b`"
    );
    assert_eq!(execute(&index, &parse("b or c").expect("parse")), [1, 2, 3]);
    assert_eq!(execute(&index, &parse("not a").expect("parse")), [3]);
    assert!(execute(&index, &parse("a and not b").expect("parse")).is_empty());
    assert!(execute(&index, &parse("zzz").expect("parse")).is_empty());
}

#[test]
fn phrase_execution_needs_consecutive_positions_in_order() {
    let index = index();
    assert_eq!(execute(&index, &parse("\"a b\"").expect("parse")), [1]);
    assert_eq!(execute(&index, &parse("\"b c\"").expect("parse")), [1, 3]);
    assert_eq!(execute(&index, &parse("\"a c\"").expect("parse")), [2]);
    assert_eq!(execute(&index, &parse("\"a b c\"").expect("parse")), [1]);
    assert!(execute(&index, &parse("\"c a\"").expect("parse")).is_empty());
}
