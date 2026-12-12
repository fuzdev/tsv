// TypeScript/JS lexer
//
// Tokenizes TypeScript source code into a stream of tokens.
// Supports TypeScript-specific syntax like type annotations.

mod comments;
mod core;
pub(crate) mod escapes;
pub(crate) mod ident;
mod token;

// Re-export public API
pub(crate) use core::{
    ES_LINE_TERMINATOR_LEADS, ascii_id_run_end, is_ascii_id_start, is_es_line_terminator,
    is_es_line_terminator_at, is_es_whitespace, unicode_escape_len_at,
};
pub(crate) use core::{Lexer, LexerCheckpoint};
pub(crate) use token::{KeywordKind, Token, TokenKind};
pub(crate) use token::{comment_content_start, keyword_at};
