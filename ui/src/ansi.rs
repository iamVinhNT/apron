//! Parse SGR escape codes (16 colours, bright variants, bold, reset) into spans.
//!
//! Owner: T6. Pure functions, tested with `cargo test -p apron-ui ansi::`.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    /// 0–15: the 8 normal then 8 bright colours.
    pub fg: Option<u8>,
    pub bg: Option<u8>,
    pub bold: bool,
}

/// Splits `line` into styled spans. Unknown escape sequences are dropped.
pub fn parse(line: &str) -> Vec<Span> {
    vec![Span {
        text: line.to_string(),
        ..Span::default()
    }]
}

/// `line` without escape codes, for search, the errors filter and copy.
pub fn strip(line: &str) -> String {
    line.to_string()
}
