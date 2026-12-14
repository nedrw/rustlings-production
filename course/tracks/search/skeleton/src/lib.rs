//! A small search engine: analysis, an inverted index, queries, ranking, and segments.
//!
//! Every step of this track adds to the library; the binary stays a shell.
//!
//! Nothing here reads a clock: scores are formulas, order is broken by document id, and a test can
//! compute the expected number by hand.

/// The version of the service.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

// The region later scaffolds are allowed to write into (authoring.md §5). A scaffold may only
// *insert* lines inside it, and only *remove* nothing.
// kiln:scaffold:begin
// kiln:scaffold:end

/// One document: its id and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// The document id; unique in one index.
    pub id: u64,
    /// The text to analyze.
    pub text: String,
}

/// One token: a lowercase term and its position in the token stream (from 0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The normalized term.
    pub term: String,
    /// The token's position, starting at 0.
    pub position: usize,
}

/// Analyze `text`: lowercase ASCII alphanumeric runs become terms, with positions from 0.
#[must_use]
pub fn analyze(text: &str) -> Vec<Token> {
    let _ = text;
    todo!("lowercase ASCII alphanumeric runs become terms with positions from 0")
}
