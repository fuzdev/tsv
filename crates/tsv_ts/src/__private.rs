//! Plumbing for the sibling tsv crates — the Svelte embedding (`tsv_svelte`), the
//! bindings' shared format path (`tsv_binding`), and the dev tooling. Not public API:
//! nothing here is covered by semver, and any item may change or go away in any release.

use super::*;
use crate::ast::{
    AstStores, AstView, EscapedNameId, ExprId, Expression, ExpressionKind, FunctionDeclaration,
    ParsedTs, ParsedTsRef, Program, Run, Statement, StatementKind, TSTypeAnnotation,
    TSTypeParameterDeclaration, VariableDeclaration, extra_with_type_annotation,
};
use std::cell::Cell;
use tsv_lang::Span;

/// The write surface: rows pushed, lists built and strings pooled by a host that builds
/// TypeScript of its own around a parsed tree (see the module's contracts).
pub use crate::ast::mint::{
    MintList, MintRow, extend_from_run, flush, open, push, push_item, push_list, push_text,
};
pub use crate::ast::{
    WarmStores, park_stores, park_stores_capped, parked_stores_capacity, take_stores,
    take_stores_sized, with_stores,
};
pub use crate::dialect::{IslandHost, Reading};
pub use crate::imports::{collect_imports, parse_imports_into};
#[cfg(feature = "json")]
pub use crate::imports::{write_imports_json, write_imports_json_string};
pub use crate::parser::{PartialLevel, TopLevelAs};
pub use crate::strip::{strip_into, strip_js_module};

/// The per-document environment shared by every formatting entry point: the
/// source the AST's spans index into, the comment buffer, the view its tree resolves
/// through, the precomputed line breaks and the document-level facts computed
/// beside them.
/// Bundling these keeps the printer constructor — and the
/// `tsv_svelte` embedding call sites — from re-threading the same values. The
/// [`EmbedContext`] and the expression/program being printed vary per call, so
/// they stay separate args.
pub struct PrinterInputs<'a> {
    /// Full source the AST's spans index into.
    pub source: &'a str,
    /// Detached comment buffer for the document.
    pub comments: &'a [ast::Comment],
    /// Resolves the tree's ids, runs and pool text.
    pub view: AstView<'a>,
    /// The document's line-break table with its verdict (`tsv_lang::printing::LineBreaks`):
    /// when every line terminator is a `\n` the printer's three line questions
    /// (`is_same_line` and siblings) read the source bytes and the table is never built;
    /// a document holding a bare `\r` or a U+2028 / U+2029 — which the format path's CR
    /// fold leaves only the latter of — builds the table on its first ask and searches it
    /// as before. A document-level fact like the two flags below: the verdict is one pass
    /// taken at construction, never per island.
    pub line_table: LineTable<'a>,
    /// Whether any comment in this document is owned by a node (`owned_by_node`).
    /// A document-level presence flag that short-circuits the owned-leading-comment
    /// path (`prepend_owned_leading_comment` & siblings), which otherwise runs a byte
    /// gate once per expression node — the highest-frequency comment path — to conclude
    /// "no owned comment" for the ~all documents that have none.
    ///
    /// **Compute this once per document, from the parsed comment list** (e.g.
    /// `comments.iter().any(|c| c.owned_by_node)`), and pass it in. It must NOT be
    /// derived inside `Printer::with_context` or `tsv_svelte`'s `ts_inputs()`: the latter
    /// is called per template `{expr}`, so an `any()` scan there is O(islands × comments)
    /// and regresses `.svelte`. `owned_by_node` is set at parse time (including for
    /// Svelte-embedded TS, parsed eagerly), so the flag is stable before any printing.
    pub has_owned_comments: bool,
    /// The language the printed nodes were parsed in — the document's, or a script's own where
    /// the printer is over one. The printer's paren scan reads the source by it
    /// ([`operand_grammar`]), so it finds the `)` the parser did.
    pub dialect: Dialect,
    /// Whether every string prints with its quotes as written. A Svelte document is read in the
    /// language its first `<script … lang=…>` names, wherever in the text that stands and across
    /// however many strings, so requoting one can change it (`'<script lang=\'ts\'>'`,
    /// `'<script ' + 'lang=\'ts\'>'`): the embedder sets this on a print that follows one whose
    /// output reads as the other language. Asked only of a string whose quotes would swap.
    /// `false` everywhere else.
    pub keeps_string_spelling: bool,
    /// Whether any comment in this document is a `format-ignore` directive.
    /// A document-level presence flag that short-circuits every entry of the
    /// format-ignore seam (`printer/ignore.rs`), which otherwise runs a range binary
    /// search + directive-string match once per top-level statement / member expression /
    /// object property / list member / type head — concluding "no format-ignore" for the
    /// ~all documents that have none.
    ///
    /// **Compute this once per document, from the parsed comment list** (e.g.
    /// `comments.iter().any(|c| is_format_ignore_directive(c.content(source)))`), and pass
    /// it in — never inside `Printer::with_context` or `tsv_svelte`'s `ts_inputs()` (the
    /// per-`{expr}` O(islands × comments) trap the sibling `has_owned_comments` documents).
    pub has_format_ignore: bool,
    /// The comment-free window of the printer embedding this one, when there is one. An
    /// island printer (a template `{expr}`, a directive, a `<script>`) seeds its own
    /// window (`Printer::comment_free_gap`) from it at construction and hands its own back
    /// when it finishes (`with_doc_printer`), so the islands and the embedding printer
    /// read one window between them. Sound because a window is a fact about the comment
    /// ARRAY (`comments`), which the embedding printer shares with every island it
    /// constructs (`tsv_svelte`'s `ts_inputs()` hands over its own array); a printer over
    /// a different array passes `None`, as [`Self::for_document`] does. On a real Svelte
    /// corpus an island's first search was 45% of every search the islands made, and nine
    /// in ten of those lay inside a window already drawn.
    pub comment_free_window: Option<&'a CommentFreeWindow<'a>>,
    /// The embedding printer's answer to whether any comment in `comments` is followed,
    /// past whitespace, by a `)` — the one shape a statement tail can take over
    /// (`Printer::has_paren_closing_comment`) — when there is an embedding printer: `None`
    /// until some printer over the array first asks. Lazy rather than a presence flag like
    /// the two above, because most documents never arm a statement tail; shared rather
    /// than asked per printer, because the scan reads every comment, so an island printer
    /// asking it afresh is the per-`{expr}` O(islands × comments) trap `has_owned_comments`
    /// documents. An island printer seeds its own answer from this cell at construction and
    /// writes its answer back when it finishes (`with_doc_printer`), so the host and its
    /// islands scan at most once between them. The array rule is
    /// [`Self::comment_free_window`]'s: the answer is a fact about (`source`, `comments`),
    /// so a printer over a different array passes `None`, as [`Self::for_document`] does.
    pub has_paren_closing_comment: Option<&'a Cell<Option<bool>>>,
}

impl<'a> PrinterInputs<'a> {
    /// Build the per-document environment, deriving the two presence flags from the
    /// comment list. The one place that scan lives — call it **once per document**
    /// (`tsv_svelte` copies the flags it computed at construction into its per-island
    /// `ts_inputs()`; see the field docs for why the scan must not move there).
    pub fn for_document(
        source: &'a str,
        comments: &'a [ast::Comment],
        view: AstView<'a>,
        line_table: LineTable<'a>,
        dialect: Dialect,
    ) -> Self {
        PrinterInputs {
            source,
            dialect,
            keeps_string_spelling: false,
            comments,
            view,
            line_table,
            has_owned_comments: comments.iter().any(|c| c.owned_by_node),
            has_format_ignore: comments
                .iter()
                .any(|c| is_format_ignore_directive(c.content(source))),
            comment_free_window: None,
            has_paren_closing_comment: None,
        }
    }
}

/// [`parse_or_fallback`] over a document the format path folded
/// (`tsv_lang::printing::normalize_carriage_returns`) — the parse every TypeScript format
/// entry point runs (the CLI, the bindings' `parse_format!`, [`format()`]), its error
/// reported in the caller's own coordinates (`FoldedSource::parse_with`). The fold keeps
/// meaning everywhere in TypeScript, whose line rule ends a line at a `<CR>` already, so
/// this is the folded parse alone; `tsv_svelte::__private::parse_folded` is the sibling that is
/// not.
pub fn parse_folded(folded: &FoldedSource<'_>, reading: Reading) -> Result<ParsedTs> {
    parsed(folded.text().len(), |stores| {
        parse_folded_into(folded, reading, stores)
    })
}

/// [`parse_folded`] into a caller's `stores`.
pub fn parse_folded_into(
    folded: &FoldedSource<'_>,
    reading: Reading,
    stores: &mut AstStores,
) -> Result<Program> {
    parse_for_format(
        stores,
        |stores| stores,
        |stores| folded.parse_with(|text| parse_or_fallback_into(text, reading, stores)),
    )
}

/// Run `parse`, a format's parse into `stores`, whose programs keep the proof of which
/// statements print as their own source (`parser/verbatim.rs`). `ts` is where `stores` keep
/// this crate's.
pub fn parse_for_format<S, T>(
    stores: &mut S,
    ts: impl Fn(&mut S) -> &mut AstStores,
    parse: impl FnOnce(&mut S) -> T,
) -> T {
    if tsv_lang::verbatim_probe::proofs() {
        ts(stores).proving = Some(parser::parse_proving);
    }
    let parsed = parse(stores);
    ts(stores).proving = None;
    parsed
}

/// A warm parse's tree as a reading entry point takes it, read through `stores`.
#[inline]
pub fn parsed_ref<'a>(program: &'a Program, stores: &'a AstStores) -> ParsedTsRef<'a> {
    ParsedTsRef {
        program,
        view: stores.view(),
    }
}

/// A one-shot parse: `parse` over fresh stores sized for a source of `source_len` bytes
/// ([`AstStores::for_source`]), bundled with the tree it built.
fn parsed(
    source_len: usize,
    parse: impl FnOnce(&mut AstStores) -> Result<Program>,
) -> Result<ParsedTs> {
    let mut stores = AstStores::for_source(source_len);
    let program = parse(&mut stores)?;
    Ok(ParsedTs { program, stores })
}

/// [`format_ast_in`] over a document the caller folded ahead of the parse
/// (`tsv_lang::printing::normalize_carriage_returns`) — the format entry points that fold
/// (the CLI, the bindings, [`format()`]). Identical output; the document's line verdict
/// comes from the fold's own pass instead of a second walk of the source.
pub fn format_folded_in<'a>(
    parsed: impl Into<ParsedTsRef<'a>>,
    folded: &FoldedSource<'_>,
    arena: &DocArena,
) -> String {
    let line_breaks = LineBreaks::of_folded(folded, arena.take_line_breaks_scratch());
    format_document_in(parsed.into(), folded.text(), line_breaks, arena)
}

/// Format a program with newline-derived authoring intent **erased** — the
/// intent-erased *canonical* reprint.
///
/// Unlike [`fn@format_ast`], `source` is not required to be CR-free (no debug check): its one
/// consumer, the Svelte compiler's server output, formats a buffer that can carry the
/// component's own line endings. A CR there is NOT folded — a comment or template text
/// holding one reprints it as written.
///
/// [`fn@format_ast`] deliberately preserves authoring intent: an object literal, import
/// list, or call whose source carried a newline after the opening delimiter stays
/// expanded even when it would fit inline, and blank lines between statements are
/// kept. `format_canonical` turns all of that off — constructs collapse when they
/// fit the print width and break only by width, and blank lines are dropped — so
/// two programs that differ only in incidental whitespace reprint to the same
/// string. Comments are preserved (never dropped or merged); only their placement
/// is normalized deterministically (an own-line comment may become a trailing
/// comment of the preceding node). The output is idempotent:
/// `format_canonical(parse(format_canonical(x)))` reproduces its input.
///
/// # Residual: mapped-type multi-line-ness is NOT erased
///
/// One newline-derived read survives canonicalization: a `TSMappedType` whose
/// source breaks right after its `{` still force-breaks, so `Fn<{\n[K in keyof T]: T[K]\n}>`
/// and its inline authoring do **not** reach the same canonical string. It is not yet
/// erased — see `printer::types::composite::build_mapped_type_doc` for what erasing it
/// takes. The output stays idempotent (a force-broken mapped type reprints force-broken);
/// it is only the *authoring-independence* property that has this one hole.
///
/// The residual is unreachable for the current consumer (compiled JS carries no
/// TypeScript types, so a mapped type cannot appear in it). A caller that
/// canonicalizes hand-written TS must account for it.
///
/// This is a cold path used by tooling that needs a canonical form for comparison
/// (e.g. diffing two compilers' output); the [`fn@format_ast`] path is untouched and
/// byte-identical.
pub fn format_canonical<'a>(parsed: impl Into<ParsedTsRef<'a>>, source: &str) -> String {
    let arena = DocArena::for_source(source);
    format_canonical_in(parsed, source, &arena)
}

/// [`format_canonical`] into a caller-provided doc arena (see [`format_ast_in`] for
/// the arena-reuse contract).
pub fn format_canonical_in<'a>(
    parsed: impl Into<ParsedTsRef<'a>>,
    source: &str,
    arena: &DocArena,
) -> String {
    let parsed = parsed.into();
    let line_breaks = LineBreaks::new(source, arena.take_line_breaks_scratch());
    // Deliberately the parser's own list: the nestled-pair merge is prettier's rule, read
    // through prettier's oracle, and this reprint answers to neither — its contract above
    // is that comments are never merged, only relocated.
    format_program_in(
        parsed,
        source,
        parsed.view.comments(parsed.program.comments),
        line_breaks,
        arena,
        true,
    )
}

/// Parse embedded TypeScript at a base offset into the full source
///
/// This is used when parsing embedded TypeScript in Svelte files.
///
/// # Arguments
///
/// * `source` - The TypeScript source code to parse
/// * `base_offset` - Offset in the full source file
/// * `host` - What the host document gives the island: the nesting it has spent around it and
///   the language it is read in ([`IslandHost`]). Every embedded entry point here takes it.
/// * `stores` - The host document's stores, one instance across its islands, which every
///   embedded entry point here appends to
///
/// # Returns
///
/// * `Ok(Program)` - The parsed AST
/// * `Err(Error)` - If parsing fails
///
/// # Errors
///
/// An error is positioned in the host document (`base_offset` included) but carries no
/// point — [`Error::wire_point`] is `None` — until the host fills its context over
/// the whole document ([`Error::with_context`], as `tsv_svelte::__private::parse` does): a
/// context taken over `source`, a slice, would read that position against the wrong
/// text. The same holds for every embedded entry point here that takes a `base_offset`.
///
/// A text that gave a type-argument list up to tsc's comparison and then failed is read
/// once more as acorn-typescript reads it (`parser::parse_retrying_acorn_followers`).
/// Where that re-read fails too, its error is the one reported — Svelte reads every
/// embedded text with acorn-typescript, so it lands where Svelte's does — never the first
/// parse's, which stopped where tsc's reading did.
// The `Parser::parse` method-path form clippy suggests for the bare `parser.parse()`
// closure fails the higher-ranked lifetime check on `with_embedding_parser`'s `f`
// bound (the closure lets the compiler infer it), so allow the closure here.
#[expect(clippy::redundant_closure_for_method_calls)]
pub fn parse_embedded(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
) -> Result<Program> {
    if let Some(parse) = stores.proving {
        return parse(source, base_offset, host, Goal::Module, stores, true);
    }
    with_embedding_parser(
        source,
        base_offset,
        host,
        stores,
        |parser| parser.parse(),
        |_, _| Ok(()),
    )
}

/// Parse embedded TypeScript with grouping parens preserved.
///
/// Like [`parse_embedded`] but keeps `(expr)` as an internal
/// `ParenthesizedExpression` node instead of discarding it. Used for the
/// `{#snippet}`-parameter sub-parse (`function f(PARAMS) {}`), where Svelte
/// parses with acorn's `preserveParens: true` and — unlike every other template
/// expression — skips `remove_parens`, so its public AST keeps the parens. All
/// other embedded parses ([`parse_embedded`], expression/pattern parses)
/// stay paren-free, matching acorn/Svelte.
///
/// The tree is a **wire** shape only: nothing prints or compiles a
/// `ParenthesizedExpression`. The returned `bool` reports whether any pair was
/// wrapped — when it is `true` the caller parses the same source again with
/// [`parse_embedded`] for every other consumer, and when it is `false` the two
/// parses would build the same tree, so this one serves both. It may over-report (a
/// pair a speculative parse built and then abandoned), which costs that second parse
/// and nothing else.
///
/// # Errors
///
/// As [`parse_embedded`]'s: positioned in the host document, with no point until the
/// host fills its context.
pub fn parse_embedded_preserve_parens(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
) -> Result<(Program, bool)> {
    with_embedding_parser(
        source,
        base_offset,
        host,
        stores,
        |parser| {
            parser.preserve_parens = true;
            let program = parser.parse()?;
            Ok((program, parser.preserved_a_paren))
        },
        |_, _| Ok(()),
    )
}

/// Parse a single TypeScript expression and return it with any comments.
///
/// This is used when parsing expressions in contexts where comments need to be
/// preserved (e.g., Svelte expression tags `{/* comment */ expr}`).
///
/// `host_check` is the host grammar's refusal of the parsed expression (`{@render}`
/// takes only a call, `{@const}` no bare second declarator), run as part of the parse so
/// a refusal of tsc's reading of a type-argument follower re-reads the text as
/// acorn-typescript does — see `with_embedding_parser`. `|_, _| Ok(())` refuses nothing.
///
/// The expression must fill `source`. `end` names where `source` ends, for the error a
/// token left after the expression gets (`Expected {end}, found …`): the host's delimiter
/// that bounds the slice — `'}'` for a tag, `')'` for an `{#each}` key — since the document
/// goes on past it, or `end of input` for a source that really ends there.
///
/// # Errors
///
/// As [`parse_embedded`]'s: positioned in the host document, with no point until the
/// host fills its context. A refusal `host_check` returns fails the parse it judged like
/// any other error, so it is reported only where no list was given up to tsc's comparison;
/// otherwise the acorn re-read decides, as at [`parse_embedded`].
pub fn parse_expression(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
    end: &str,
    host_check: &dyn Fn(AstView<'_>, ExprId) -> Result<()>,
) -> Result<(ExprId, Run<ast::Comment>)> {
    with_embedding_parser(
        source,
        base_offset,
        host,
        stores,
        |parser| parser.parse_expression_with_comments(end),
        |view, &(expr, _)| host_check(view, expr),
    )
}

/// An expression island [`parse_expression_to_brace`] found the end of.
#[derive(Clone, Copy, Debug)]
pub struct ClosedIsland {
    /// The island's root.
    pub expr: ExprId,
    /// The offset in the host document of the `}` the island stops at.
    pub close: usize,
    /// The comments the island collected, all of them before `close`.
    pub comments: Run<ast::Comment>,
}

/// Parse the expression island starting at `start` in `source` — the whole host document,
/// not a slice ending at the island's close — and find that close by the parse itself: the
/// island is answered only where the expression stops with the current token a `}`, no
/// token past it read and no lexer error held. `None` for every other island, with nothing
/// reachable pushed and no comment handed over; the host then finds the close its own way
/// and parses the bounded slice, and that path owns every error (so `Expected '}'`, the
/// unclosed-tag error and their positions are unchanged).
///
/// **Every forward byte scan the parse runs may now read past the island's `}`**, into the
/// rest of the document, where a bounded slice ended, and the island's reading must not
/// depend on what it finds there. The contract those scans keep, and the one a new scan
/// must keep: past an unbalanced `}` a scan answers as it does at the end of its input, or
/// else whatever it then finds lies beyond the island, so the bracket it was matching is
/// unclosed inside it, and the reading that answer selects fails before the parse can stop
/// at the `}` — rewound by a speculation, or failing the parse, which falls back. The scans
/// that stop at an unbalanced `}` (`matching_angle_close`, `matching_delimiter_close`,
/// `type_parameters_close`, the return-type scan behind an arrow head) answer as at the end;
/// the one that does not (`matching_paren_close`) can only select a reading that needs a
/// closer the island does not hold. A one-byte follower test reads `}` where the slice read
/// nothing, and each answers both alike.
///
/// That holds while a scan sees the island's brackets where its tokens are. Two kinds of
/// literal could hide them, and both are read whole:
///
/// - **A template literal** is skipped from its backtick to its close with its
///   interpolations scanned as expressions (`parser::skip_trivia_in_grammar`), so a backtick
///   or quote inside an interpolation (`` `${"`"}` ``) ends nothing.
/// - **A regular expression literal** is told from a division by the bytes before its `/`
///   (`tsv_lang::source_scan::OperandAnchor`), and after a `}` by the grammar's reading of
///   the brace (`OPERAND_GRAMMAR`), which stops the scan, as the end of its input would,
///   where it cannot place the brace.
///
/// What is left is the `/` the scans read one way and the parse the other — after a `}`
/// (which the host's own brace scan reads as acorn does, `{function () {} / 2}` ending inside
/// a regex there), a header's `)` or a `for` header's `of` the scans' walk of the region
/// cannot place, a `!` run after anything but an operator on its line (`for (x of!/re/)`,
/// `a ! / 2`), a word, whitespace the scans take for code (a vertical tab, a non-ASCII
/// space): a regex body the scan reads as code, or a division it reads as a regex running
/// over the island's `}`. The parse records every `/` it reads after a token or a gap where
/// the two may part (`Parser::slash_unlike_scans`, over-reporting), and an island holding
/// one is not answered. Every other `/` — a division after a name, a number, a `)` or `]`, a regex
/// after an operator — is read alike by the parse, its lookaheads and the host's scan, so
/// it ends where the host's brace scan ends it. Debug builds parse every island this
/// answers as the bounded slice too and assert the same tree and comments.
// The method-path form clippy suggests fails the higher-ranked lifetime check on
// `with_embedding_parser`'s `f` bound, as at `parse_embedded`.
#[expect(clippy::redundant_closure_for_method_calls)]
#[inline(never)]
pub fn parse_expression_to_brace(
    source: &str,
    start: usize,
    host: IslandHost,
    stores: &mut AstStores,
) -> Option<ClosedIsland> {
    let (expr, close, slash_unlike_scans, comments) = with_embedding_parser(
        &source[start..],
        start,
        host,
        stores,
        |parser| parser.parse_expression_to_brace(),
        |_, _| Ok(()),
    )
    .ok()?;
    if slash_unlike_scans {
        return None;
    }
    #[cfg(all(debug_assertions, feature = "json"))]
    assert_slice_parse_builds_island(source, start, close, host, stores.view(), expr, comments);
    Some(ClosedIsland {
        expr,
        close,
        comments,
    })
}

/// [`parse_expression_to_brace`]'s debug differential: the bounded slice `source[start..close]`,
/// parsed as a host parses it when it has found the close itself, builds the same tree (read
/// as its wire JSON) and collects the same comments as the island did in `view`.
#[cfg(all(debug_assertions, feature = "json"))]
#[expect(clippy::expect_used)]
fn assert_slice_parse_builds_island(
    source: &str,
    start: usize,
    close: usize,
    host: IslandHost,
    view: AstView<'_>,
    expr: ExprId,
    comments: Run<ast::Comment>,
) {
    let wire = |view: AstView<'_>, expr: ExprId| {
        let tables = tsv_lang::WireTables::new(source, WIRE_COORDINATES, tsv_lang::Wire::Span);
        let mut w = tsv_lang::JsonWriter::with_capacity(256);
        let env = EmbedWriter {
            source,
            positions: tables.positions(),
            view,
            comments: CommentMode::Off,
            annotation_comments: CommentMode::Off,
        };
        write_expression_embedded(&mut w, view.expr(expr), env);
        String::from_utf8(w.into_bytes()).expect("the wire is UTF-8")
    };
    #[cfg(feature = "_internal_ast_census")]
    let _ast_census_uncounted = tsv_lang::ast_census_probe::Uncounted::new();
    let mut scratch = AstStores::default();
    let (parsed, parsed_comments) = parse_expression(
        &source[start..close],
        start,
        host,
        &mut scratch,
        "'}'",
        &|_, _| Ok(()),
    )
    .expect("an island parsed to its `}` parses as the slice ending there");
    assert_eq!(
        wire(scratch.view(), parsed),
        wire(view, expr),
        "the island parsed to its `}}` built a tree the slice parse does not: {:?}",
        &source[start..close]
    );
    assert_eq!(
        format!("{:?}", scratch.view().comments(parsed_comments)),
        format!("{:?}", view.comments(comments)),
        "the island parsed to its `}}` collected comments the slice parse does not: {:?}",
        &source[start..close]
    );
}

/// A host's expression island that is exactly one plain name or a `.`-chain of them (`{x}`,
/// `{user.name}`), optionally called with no arguments (`{f()}`, `{a.b?.()}`), pushed onto
/// `stores` as the rows [`parse_expression`] would build for it — or `None`, and nothing
/// pushed, for every other island, which takes that parse.
///
/// Most expression islands in a Svelte template are a name or a short member path
/// (`{count}`, `value={form.email}`), and each would otherwise construct and drop a whole
/// [`parser::Parser`] to read a few tokens. Every `.`-separated segment must be ASCII
/// identifier bytes (`[A-Za-z0-9_$]`), not led by a digit, and not a keyword in the lexer's
/// own table ([`crate::lexer::keyword_at`]), and there are at most
/// [`BARE_NAME_MAX_SEGMENTS`] of them. The one tail the path may carry is an empty argument
/// list, `()` or `?.()`, ending the island. A keyword (`this.x`, `a.class`), a non-ASCII or
/// escaped name, whitespace, a comment, a `?.` outside that tail, or any other token all take
/// the parse, so its reading of every such island — a refusal (`let`), a literal (`true`), an
/// `await` — stays the one answer. The island is at most `u16::MAX` bytes, which bounds every
/// name in it to what an identifier row's `u16` length holds. The rows are pushed in the parse's order: the head, then each property and
/// the member over it, then the call. The bounds keep the island far inside every limit the
/// parse counts (a member link adds a wire level and a spine link, the call its own and an
/// optional call's chain wrap), so an island near the nesting limit takes the parse, which
/// owns every depth answer. It collects no comment, since it holds none.
///
/// Debug builds parse every island this answers into scratch stores as well and assert the
/// parse built the same tree.
pub fn parse_bare_name_expression(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
) -> Option<ExprId> {
    let bytes = source.as_bytes();
    if bytes.len() > usize::from(u16::MAX) || !bare_name_fits_nesting(host.nesting) {
        return None;
    }
    let path_end = bare_name_path_end(bytes, 0)?;
    let call = if path_end == bytes.len() {
        None
    } else {
        match empty_call_tail(&bytes[path_end..]) {
            Some((optional, len)) if path_end + len == bytes.len() => Some(optional),
            _ => return None,
        }
    };
    let expr = push_bare_island(bytes, base_offset, path_end, call, stores);
    #[cfg(debug_assertions)]
    assert_parse_builds_tree(source, base_offset, host, stores.view(), expr);
    Some(expr)
}

/// Which islands [`parse_bare_name_closed`] answers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BareIsland {
    /// A name path, called with no arguments or not.
    Any,
    /// Only a name path called with no arguments — a host that refuses every other shape
    /// (`{@render}`) pushes nothing for one.
    Call,
}

/// [`parse_bare_name_expression`] for an island whose extent is not yet known: the island
/// starting at `start` in `source` (the whole document), answered only when the byte right
/// after it is `close` — so a host can skip finding its delimiter for the common island
/// (`{count}`). Returns the pushed root and the offset of that `close` byte; `None`, with
/// nothing pushed, for every other island, `shape` included.
pub fn parse_bare_name_closed(
    source: &str,
    start: usize,
    close: u8,
    shape: BareIsland,
    host: IslandHost,
    stores: &mut AstStores,
) -> Option<(ExprId, usize)> {
    let bytes = source.as_bytes();
    if !bare_name_fits_nesting(host.nesting) {
        return None;
    }
    let path_end = bare_name_path_end(bytes, start)?;
    let rest = &bytes[path_end..];
    let (call, end) = if shape == BareIsland::Any && rest.first() == Some(&close) {
        (None, path_end)
    } else {
        let (optional, len) = empty_call_tail(rest)?;
        (Some(optional), path_end + len)
    };
    if bytes.get(end) != Some(&close) || end - start > usize::from(u16::MAX) {
        return None;
    }
    let island = &bytes[start..end];
    let expr = push_bare_island(island, start, path_end - start, call, stores);
    #[cfg(debug_assertions)]
    assert_parse_builds_tree(&source[start..end], start, host, stores.view(), expr);
    Some((expr, end))
}

/// A Svelte block pattern that is one plain name, `name` sitting at `base_offset` — the
/// `item` of `{#each xs as item}`, a `{:then value}`, a `{@const x = …}` — pushed onto `stores`
/// as the `Identifier` row [`parse_pattern`] builds for it, or `None`, and
/// nothing pushed, for every other pattern, which takes that parse.
///
/// The host has already read `name` as the whole binding (an identifier, its extent bounded),
/// so what is left is the bare islands' own rule ([`parse_bare_name_expression`]): ASCII
/// identifier bytes not led by a digit, not a keyword in the lexer's table, at most `u16::MAX`
/// bytes, at a nesting far inside the limit. A name that fails it — non-ASCII, or a word in
/// the lexer's table (`async`, `as`, `undefined`, `number`, …) — is refused at the first byte
/// that fails, and takes the parse, which owns every answer for it. A contextual word outside
/// that table (`of`, `type`, `get`) is a plain name to the parse too, and is pushed here.
///
/// Debug builds parse every name this answers into scratch stores as well and assert the parse
/// built the same tree and collected no comment.
#[inline]
pub fn parse_bare_pattern_name(
    name: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
) -> Option<ExprId> {
    let bytes = name.as_bytes();
    if !bare_name_fits_nesting(host.nesting)
        || bytes.len() > usize::from(u16::MAX)
        || !bytes.first().is_some_and(|&b| lexer::is_ascii_id_start(b))
        || lexer::ascii_id_run_end(bytes, 0) != bytes.len()
        || lexer::keyword_at(bytes, 0, bytes.len()).is_some()
    {
        return None;
    }
    let expr = push_bare_name(bytes, base_offset, stores);
    #[cfg(debug_assertions)]
    assert_pattern_parse_builds_tree(name, base_offset, host, stores.view(), expr);
    Some(expr)
}

/// The most `.`-separated segments a bare island's path holds; a longer path takes the
/// parse.
const BARE_NAME_MAX_SEGMENTS: u32 = 8;

/// Whether an island at `host_nesting` is far enough inside the nesting limit for a bare
/// island's rows ([`parse_bare_name_expression`]).
#[inline]
fn bare_name_fits_nesting(host_nesting: u32) -> bool {
    host_nesting + 10 + BARE_NAME_MAX_SEGMENTS < tsv_lang::NESTING_LIMIT
}

/// Where the name path at `start` ends — the first byte past its last segment, which is no
/// `.` that a further segment follows — or `None` when no path starts there or a segment
/// fails the bare island's rule ([`parse_bare_name_expression`]). Stops at the first byte
/// no path holds, so an island that is not one (`{() => f(x)}`) is refused there, never
/// scanned to its end.
#[inline]
fn bare_name_path_end(bytes: &[u8], mut start: usize) -> Option<usize> {
    let mut segments = 0;
    loop {
        if !bytes
            .get(start)
            .is_some_and(|&b| lexer::is_ascii_id_start(b))
        {
            return None;
        }
        let end = lexer::ascii_id_run_end(bytes, start);
        if lexer::keyword_at(bytes, start, end - start).is_some() {
            return None;
        }
        segments += 1;
        match bytes.get(end) {
            Some(b'.') if segments < BARE_NAME_MAX_SEGMENTS => start = end + 1,
            _ => return Some(end),
        }
    }
}

/// The empty argument list leading `tail` — `()`, or `?.()` (whether it is optional), with
/// its length — or `None`.
#[inline]
fn empty_call_tail(tail: &[u8]) -> Option<(bool, usize)> {
    if tail.starts_with(b"()") {
        Some((false, 2))
    } else if tail.starts_with(b"?.()") {
        Some((true, 4))
    } else {
        None
    }
}

/// Push the rows of a bare island `bytes` sitting at `base_offset` — its name path, the
/// first `path_len` bytes, then the empty call (`Some(optional)`) the rest spells — and
/// return the outermost.
fn push_bare_island(
    bytes: &[u8],
    base_offset: usize,
    path_len: usize,
    call: Option<bool>,
    stores: &mut AstStores,
) -> ExprId {
    let path = push_bare_name(&bytes[..path_len], base_offset, stores);
    let Some(optional) = call else {
        return path;
    };
    let start = base_offset as u32;
    push(
        stores,
        Expression {
            span: Span::new(start, start + bytes.len() as u32),
            kind: ExpressionKind::CallExpression(ast::CallExpression {
                callee: path,
                type_args: None,
                arguments: Run::EMPTY,
                optional,
            }),
        },
    )
}

/// Push the rows of the name path `bytes` (checked by [`bare_name_path_end`]),
/// sitting at `base_offset`, and return the outermost.
#[inline]
fn push_bare_name(bytes: &[u8], base_offset: usize, stores: &mut AstStores) -> ExprId {
    let start = base_offset as u32;
    let push_name = |stores: &mut AstStores, from: u32, len: usize| {
        let span = Span::new(from, from + len as u32);
        let name = push(
            stores,
            Expression::from_identifier(ast::Identifier::simple(
                ast::IdentName::from_span(span),
                span,
            )),
        );
        (name, span.end)
    };
    let mut segments = bytes.split(|&b| b == b'.');
    let head_len = segments.next().map_or(0, <[u8]>::len);
    let (mut expr, mut end) = push_name(stores, start, head_len);
    for segment in segments {
        let (property, property_end) = push_name(stores, end + 1, segment.len());
        expr = push(
            stores,
            Expression {
                span: Span::new(start, property_end),
                kind: ExpressionKind::MemberExpression(ast::MemberExpression {
                    object: expr,
                    property,
                    computed: false,
                    optional: false,
                }),
            },
        );
        end = property_end;
    }
    expr
}

/// The row of `id` in `view` with its children resolved, so the bare islands' trees in two
/// stores compare ([`assert_parse_builds_tree`], [`assert_pattern_parse_builds_tree`]).
#[cfg(debug_assertions)]
fn bare_tree(view: AstView<'_>, id: ExprId) -> String {
    let row = view.expr(id);
    match row.kind {
        ExpressionKind::MemberExpression(member) => format!(
            "Member({:?}, {:?}, {:?}, {}, {})",
            row.span,
            member.computed,
            member.optional,
            bare_tree(view, member.object),
            bare_tree(view, member.property)
        ),
        ExpressionKind::CallExpression(call) => format!(
            "Call({:?}, {:?}, {:?}, {}, {})",
            row.span,
            call.optional,
            call.type_args.is_some(),
            call.arguments.len(),
            bare_tree(view, call.callee)
        ),
        _ => format!("{row:?}"),
    }
}

/// The bare islands' debug differential ([`parse_bare_name_expression`],
/// [`parse_bare_name_closed`]): the parse of `source` builds the tree rooted at `expr` in
/// `view`.
#[cfg(debug_assertions)]
#[expect(clippy::expect_used)]
fn assert_parse_builds_tree(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    view: AstView<'_>,
    expr: ExprId,
) {
    #[cfg(feature = "_internal_ast_census")]
    let _ast_census_uncounted = tsv_lang::ast_census_probe::Uncounted::new();
    let mut scratch = AstStores::default();
    let (parsed, _) = parse_expression(
        source,
        base_offset,
        host,
        &mut scratch,
        "end of input",
        &|_, _| Ok(()),
    )
    .expect("a bare name island parses");
    assert_eq!(
        bare_tree(scratch.view(), parsed),
        bare_tree(view, expr),
        "the bare-name island built a tree the parse does not: {source:?}"
    );
}

/// [`parse_bare_pattern_name`]'s debug differential: the pattern parse of `name` builds the
/// tree rooted at `expr` in `view`, and collects no comment.
#[cfg(debug_assertions)]
#[expect(clippy::expect_used)]
fn assert_pattern_parse_builds_tree(
    name: &str,
    base_offset: usize,
    host: IslandHost,
    view: AstView<'_>,
    expr: ExprId,
) {
    #[cfg(feature = "_internal_ast_census")]
    let _ast_census_uncounted = tsv_lang::ast_census_probe::Uncounted::new();
    let mut scratch = AstStores::default();
    let (parsed, comments) =
        parse_pattern(name, base_offset, host, &mut scratch).expect("a bare pattern name parses");
    assert!(
        comments.is_empty(),
        "a bare pattern name holds no comment: {name:?}"
    );
    assert_eq!(
        bare_tree(scratch.view(), parsed),
        bare_tree(view, expr),
        "the bare pattern name built a tree the pattern parse does not: {name:?}"
    );
}

/// Parse a binding pattern — an expression converted to a pattern — and return it with
/// the comments it collected.
///
/// The expression-to-pattern conversion:
/// - ObjectExpression → ObjectPattern
/// - ArrayExpression → ArrayPattern
/// - SpreadElement → RestElement
/// - AssignmentExpression → AssignmentPattern
/// - Identifier → Identifier (unchanged)
///
/// Used for the Svelte block and tag patterns — `{#each xs as {a, b}}`,
/// `{@const {a, b} = expr}`, `{:then [a]}` — whose caller bounds the slice to the bare
/// pattern (a name or a matched bracket, as Svelte's `read_pattern` does) and reads any
/// `: T` itself with [`parse_type_annotation_partial`], attaching it through
/// [`attach_pattern_type_annotation`]. The pattern must fill the whole slice.
///
/// # Arguments
///
/// * `source` - The source code of the pattern
/// * `base_offset` - Offset in the full source file
///
/// # Returns
///
/// * `Ok((pattern, comments))` - The parsed pattern (ObjectPattern, ArrayPattern, …) and
///   the comments this sub-parse consumed — a caller that drops them drops the comment
///   outright (see [`parse_type_annotation_partial`])
/// * `Err(Error)` - If parsing or conversion fails
///
/// # Errors
///
/// As [`parse_embedded`]'s: positioned in the host document, with no point until the
/// host fills its context.
pub fn parse_pattern(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
) -> Result<(ExprId, Run<ast::Comment>)> {
    with_embedding_parser(
        source,
        base_offset,
        host,
        stores,
        |parser| {
            let expr = parser.parse_expression_unbounded()?;
            let pattern = parser.expression_to_svelte_pattern(expr)?;
            // The pattern must fill the whole slice the caller bounded. Without this a trailing
            // token is silently dropped, losing content. The slice is the pattern itself (a name
            // or a matched bracket), so its end is the pattern's, not a delimiter's.
            parser.expect_end_of_input("end of pattern")?;
            Ok((pattern, parser.take_comments()))
        },
        |_, _| Ok(()),
    )
}

/// A name's text copied into `stores`, as the escaped-name row an `IdentName` carries — for a
/// host-built name a span of the source cannot spell, such as a directive name holding a byte
/// the wire must escape.
pub fn push_escaped_name(stores: &mut AstStores, name: &str) -> EscapedNameId {
    let text = stores.text.push(name);
    stores.push_escaped_name(text)
}

/// The `FunctionDeclaration` `program`'s first statement is, borrowed from `stores` — for a
/// host that keeps parts of it (a `{#snippet}` head's wrapper, whose parameters and type
/// parameters the block takes).
///
/// The row borrows `stores` (`'s`), so a host that appends to them copies the fields it keeps
/// out first.
pub fn first_function_declaration<'s>(
    stores: &'s AstStores,
    program: &Program,
) -> Option<&'s FunctionDeclaration> {
    let view = stores.view();
    let &first = view.stmt_list(program.body).first()?;
    match view.stmt(first).kind {
        StatementKind::FunctionDeclaration(func) => Some(view.fn_decl(func)),
        _ => None,
    }
}

/// Whether `address` lies inside the rows of one of the stores `view` reads: the store-range
/// guard a reader keying nodes by address (the experimental typechecker's address map) asserts
/// on every address it keys. A node reached through the view, or a field inside one, always
/// lies in a store; a copy of a `Copy` row on the stack never does, and keying one would key
/// a slot another node can reuse. The tree's root, a `Program` held beside the stores, is no
/// store's row, so a caller excepts it. Read-only, and present in every build, so a
/// `debug_assert!` over it type-checks in release.
#[inline]
pub fn holds_address(view: AstView<'_>, address: usize) -> bool {
    view.stores().holds_address(address)
}

/// Attach a `: T` annotation to a **Svelte block-position** binding pattern
/// (`{#each xs as p: T}`, `{:then p: T}`, `{:catch p: T}`, `{@const p: T = v}`).
///
/// Returns the annotated pattern's id, a new row: `pattern` stays the bare binding, so
/// the caller keeps the returned id.
///
/// **The span stays on the bare pattern**, for every kind. For a destructuring pattern
/// the wire writer widens the emitted `end` to `type_annotation.end` (a `max`, so a
/// signature parameter, whose span already covers its annotation, is unaffected); an
/// annotated identifier's wire `end` stays at the name. That is the canonical parser's
/// byte range: Svelte's `read_pattern` (`1-parse/read/context.js`) patches
/// `expression.end = typeAnnotation.end` on a destructure alone, and returns an
/// identifier with its own `end`. An ordinary TypeScript binding identifier differs: its
/// span takes the annotation in.
///
/// `loc` follows the emitted `start`/`end`, as on every node (one definition — see
/// `docs/architecture.md` §`loc`), so a destructure's runs over the annotation too. Svelte's own
/// `loc` does not: its patch never touches `expression.loc`, which keeps the bare
/// pattern's — one of the canonical `loc` quirks tsv does not reproduce.
///
/// A kind with no place to put the annotation must never silently swallow it: a
/// dropped node is an **invisible** node — it vanishes from the wire AST, prints
/// nowhere (real content loss on a format round-trip), and is unreachable to every
/// consumer that reasons about TypeScript by walking the tree. So the fallback
/// **errors** rather than dropping.
pub fn attach_pattern_type_annotation(
    stores: &mut AstStores,
    pattern: ExprId,
    mut ta: TSTypeAnnotation,
) -> Result<ExprId> {
    // Re-anchor the annotation at the BINDING's end, which is where Svelte starts it:
    // `read_type_annotation` takes `const start = parser.index` *before* its
    // `allow_whitespace()`, so whatever the author put between the binding and the `:`
    // belongs to the annotation's span.
    //
    // This is a **Svelte-only** convention and it lives here, at the attach point only
    // Svelte's block-pattern reader calls, precisely because the shared type parser must NOT do it:
    // acorn-typescript anchors its own `TSTypeAnnotation` at the colon
    // (`function f(a : number)` opens the node at the `:`), and `parse_type_annotation`
    // matches it there for every ordinary TS position.
    //
    // The two anchors coincide whenever the colon is glued to the binding — which is every
    // fixture in the tree and essentially all real code — so this line is load-bearing only
    // on the spellings that separate them. `pattern` is still the bare binding here: the
    // caller parses the annotation separately and attaches it after.
    let node = stores.exprs.get(pattern);
    let span = node.span;
    ta.span.start = node.span().end;
    // The annotated binding replaces the bare one as a new row (the row itself is never
    // edited), built from the bare one's fields.
    let kind = match &node.kind {
        ExpressionKind::Identifier(id) => {
            let extra = extra_with_type_annotation(&mut stores.payloads, id.extra, ta);
            ExpressionKind::Identifier(ast::Identifier {
                escaped_name: id.escaped_name,
                name_len: id.name_len,
                name_plain_ascii: id.name_plain_ascii,
                optional: id.optional,
                extra: Some(extra),
                span: id.span,
            })
        }
        ExpressionKind::ObjectPattern(pattern) => {
            let extra = extra_with_type_annotation(&mut stores.payloads, pattern.extra, ta);
            ExpressionKind::ObjectPattern(ast::ObjectPattern {
                properties: pattern.properties,
                optional: pattern.optional,
                extra: Some(extra),
            })
        }
        ExpressionKind::ArrayPattern(pattern) => {
            let extra = extra_with_type_annotation(&mut stores.payloads, pattern.extra, ta);
            ExpressionKind::ArrayPattern(ast::ArrayPattern {
                elements: pattern.elements,
                optional: pattern.optional,
                extra: Some(extra),
            })
        }
        // The Svelte block grammar admits an identifier or a destructuring
        // pattern, so nothing else is reachable — and no other `Expression`
        // variant has an annotation slot to hold it. Reject rather than drop.
        _ => {
            return Err(Error::lex(
                "type annotation is not valid on this binding pattern",
                span.start as usize,
            ));
        }
    };
    #[cfg(feature = "_internal_ast_census")]
    {
        tsv_lang::ast_census_probe::mint::<Expression>(1);
        tsv_lang::ast_census_probe::dead::<Expression>(
            tsv_lang::ast_census_probe::Dead::Superseded,
            1,
        );
    }
    Ok(stores.exprs.push(Expression { span, kind }))
}

/// The read counterpart of [`attach_pattern_type_annotation`] — the annotation a binding
/// pattern carries, or `None`.
///
/// One definition of "which binding kinds carry an annotation": an `Identifier`, an
/// `ObjectPattern` and an `ArrayPattern` each hold it in their binding extras, each behind
/// its own variant's accessor, and no other root has one. Callers wanting the binding's
/// **end** take [`pattern_binding_end`] rather than reading `span.end` themselves.
///
/// Its **span** also marks the boundary between the two acorn parses Svelte's
/// `read_pattern` runs — the pattern, then `read_type_annotation` for the `: T` — so the
/// annotation is its own comment island. That is why the wire writer and the Svelte
/// parser both ask *this* function rather than matching the three kinds again; a block
/// pattern's root is always an identifier or a destructure, so no other root can carry one.
pub fn pattern_type_annotation<'a>(
    view: AstView<'a>,
    pattern: &'a Expression,
) -> Option<&'a TSTypeAnnotation> {
    match &pattern.kind {
        ExpressionKind::Identifier(id) => id.type_annotation(view),
        ExpressionKind::ObjectPattern(obj) => obj.type_annotation(view),
        ExpressionKind::ArrayPattern(arr) => arr.type_annotation(view),
        _ => None,
    }
}

/// Where a binding pattern **ends** — past its `: T` when it has one.
///
/// Not the same as `pattern.span().end`: a block pattern's span stops at the bare pattern
/// and the annotation hangs off as a sibling (see [`attach_pattern_type_annotation`] for
/// why the span cannot encode both), so the bare end is the binding's end only in the
/// un-annotated case. Anything scanning the gap *after* a binding — a printer looking for
/// the init's leading comments, a comment-attach window splitting a declarator — must
/// anchor here, or it starts inside the annotation and claims text some other emitter has
/// already taken. That double claim is a real bug class, not a hypothetical: the printer
/// and the wire attach each read the bare end, and each duplicated an annotation's comment
/// (once onto a `{@const}` init, once inside an `ArrayPattern`'s brackets). One function so
/// the two cannot answer it differently again.
pub fn pattern_binding_end(view: AstView<'_>, pattern: &Expression) -> u32 {
    let bare_end = pattern.span().end;
    pattern_type_annotation(view, pattern).map_or(bare_end, |t| t.span.end)
}

/// Parse a type annotation (`: Type`) and return it with the comments it collected.
///
/// Used in Svelte block contexts where patterns may have type annotations
/// after simple identifiers (e.g., `{#each items as x: number}`).
/// The source must start with `:`.
///
/// The comments come back for the same reason [`parse_pattern`]'s do: this is
/// a **sub-parse of the host document**, so a comment it consumes exists nowhere else. A
/// caller that drops them drops the comment outright — it never reaches the root `comments`
/// array, so the print-once ledger cannot see it either (a comment that was never
/// registered never existed, as far as the ledger knows).
///
/// ⚠️ No "where parsing stopped" position is returned, deliberately: the lexer's one-token
/// lookahead has already skipped the trailing trivia by then, so that position is *past* a
/// trailing comment and using it as a consumed extent silently eats one — which is exactly
/// how `{#each xs as x: T /* c */}` came to be accepted where canonical Svelte rejects it.
/// The annotation's own `span.end` is the consumed extent; take it from the returned node.
///
/// # Errors
///
/// As [`parse_embedded`]'s: positioned in the host document, with no point until the
/// host fills its context.
pub fn parse_type_annotation_partial(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
) -> Result<(TSTypeAnnotation, Run<ast::Comment>)> {
    with_embedding_parser(
        source,
        base_offset,
        host,
        stores,
        |parser| {
            let ta = parser.parse_type_annotation()?;
            Ok((ta, parser.take_comments()))
        },
        |_, _| Ok(()),
    )
}

/// Parse a partial expression from a source that runs on past it, and return it with
/// any collected comments.
///
/// `level` says whether a top-level comma ends the parse — the host's separator, as in
/// `{#each items as pattern, index}` — or is the comma operator, as in a bare sequence
/// head `{#await a, b then v}` ([`PartialLevel`]). A comma inside an object, an array or
/// a call is the expression's under both.
///
/// `top_level_as` says whether a top-level `as` is this parse's or the host grammar's —
/// see [`TopLevelAs`]. It is not a formality: a head that gives the keyword away owes the
/// assertion run its own reader, and one that passes the wrong policy either swallows its
/// binding or rejects every assertion in the head. `satisfies` is never in question.
///
/// `host_check` judges the expression and where the parse stopped — whether the head
/// continues there as its grammar requires (`as`, `then`, `, index`, the tag's end) —
/// as part of the parse, as [`parse_expression`]'s does.
///
/// # Errors
///
/// As [`parse_embedded`]'s: positioned in the host document, with no point until the
/// host fills its context. A refusal `host_check` returns fails the parse it judged like
/// any other error, so it is reported only where no list was given up to tsc's comparison;
/// otherwise the acorn re-read decides, as at [`parse_embedded`].
pub fn parse_expression_partial(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
    top_level_as: TopLevelAs,
    level: PartialLevel,
    host_check: &dyn Fn(AstView<'_>, ExprId, usize) -> Result<()>,
) -> Result<(ExprId, usize, Run<ast::Comment>)> {
    with_embedding_parser(
        source,
        base_offset,
        host,
        stores,
        |parser| {
            let (expr, end_pos) = parser.parse_expression_partial(top_level_as, level)?;
            Ok((expr, end_pos, parser.take_comments()))
        },
        |view, &(expr, end_pos, _)| host_check(view, expr, end_pos),
    )
}

/// How far the assignment expression at the start of `source` reaches when every
/// top-level `as` starting before the absolute offset `host_as_from` is TypeScript's and
/// every later one the host's: its semantic end and the position the parse stopped at,
/// both absolute — or an error if no expression parses there.
///
/// The probe behind Svelte's `{#each}` head split, beside [`parse_type_extent`]: the
/// separator walk reads the head's assertion run a type at a time, and where the run ends
/// on a complete type this asks whether the expression goes on past it
/// (`{#each xs as A[] ?? [] as item}`, whose binding is the `as` that ends the
/// expression).
///
/// Read-only for the same reason as [`parse_type_extent`]: the node and the comments the
/// probe collected are dropped, since the caller re-reads the head with the real iterable
/// and binding parses.
///
/// # Errors
///
/// As [`parse_embedded`]'s: positioned in the host document, with no point until the
/// host fills its context.
pub fn parse_expression_extent(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
    host_as_from: usize,
) -> Result<(usize, usize)> {
    // the parse exists for its extent: every row it builds is discarded
    #[cfg(feature = "_internal_ast_census")]
    let _ast_census_rewind = tsv_lang::ast_census_probe::RewindOnDrop::new();
    with_embedding_parser(
        source,
        base_offset,
        host,
        stores,
        |parser| parser.expression_extent(host_as_from),
        |_, _| Ok(()),
    )
}

/// How far a **bare** type (no leading `:`) reaches from the start of `source`, as an
/// absolute offset — or an error if no type parses there.
///
/// The probe behind Svelte's `{#each}` head split, where `as` is both TypeScript's
/// assertion operator and the block's binding separator: walking the run one type at a
/// time is what tells the two apart, and a failure here is the answer "the `as` before
/// this is Svelte's" (`{#each xs as A[] as { a = 1 }}` — a default value is a pattern,
/// never a type).
///
/// Deliberately hands back a position and nothing else. The node is dropped, and so are
/// the comments the probe collected: the region is re-read by the real iterable and
/// binding parses, so returning either would register every comment in the head twice.
///
/// # Errors
///
/// As [`parse_embedded`]'s: positioned in the host document, with no point until the
/// host fills its context.
// The method-path form clippy suggests fails the higher-ranked lifetime check on
// `with_embedding_parser`'s `f` bound — same reason as [`parse_embedded`]'s closure.
#[expect(clippy::redundant_closure_for_method_calls)]
pub fn parse_type_extent(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
) -> Result<usize> {
    // the parse exists for its end offset: every row it builds is discarded
    #[cfg(feature = "_internal_ast_census")]
    let _ast_census_rewind = tsv_lang::ast_census_probe::RewindOnDrop::new();
    with_embedding_parser(
        source,
        base_offset,
        host,
        stores,
        |parser| parser.type_extent(),
        |_, _| Ok(()),
    )
}

/// Parse a single statement and return it with any collected comments.
///
/// Used by embedders whose host syntax wraps a statement — e.g. Svelte's
/// `{const …}` / `{let …}` tags, which are a `VariableDeclaration` (no trailing
/// `;`). The statement's `span().end` is the byte offset just past it.
///
/// `host_check` judges the statement — the declaration tags' "a declaration, every
/// `const` initialized, nothing after it" — as part of the parse, as
/// [`parse_expression`]'s does.
///
/// # Errors
///
/// As [`parse_embedded`]'s: positioned in the host document, with no point until the
/// host fills its context. A refusal `host_check` returns fails the parse it judged like
/// any other error, so it is reported only where no list was given up to tsc's comparison;
/// otherwise the acorn re-read decides, as at [`parse_embedded`].
pub fn parse_statement(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    stores: &mut AstStores,
    host_check: &dyn Fn(AstView<'_>, &Statement) -> Result<()>,
) -> Result<(Statement, Run<ast::Comment>)> {
    with_embedding_parser(
        source,
        base_offset,
        host,
        stores,
        |parser| {
            let stmt = parser.parse_statement()?;
            Ok((stmt, parser.take_comments()))
        },
        |view, (stmt, _)| host_check(view, stmt),
    )
}

/// A variable declaration's **terminator gap**: from the end of its last declarator to the
/// end of the declaration itself — everything the declaration's own doc does not print.
///
/// One definition because two crates claim this range, and which of them does depends on
/// where the declaration sits. In a statement list `tsv_ts` claims it, around the `;` it
/// emits (`Printer::push_statement_semicolon`); in a Svelte `{const …}` / `{let …}` tag the
/// HOST claims it, before a `;` of its own, because [`build_variable_declaration_doc`]
/// emits no terminator there at all. An anchor the two spelled differently would drop a
/// comment or print it twice, so neither spells it itself.
///
/// The `;` the span may reach past is deliberately **included**: no comment can start at a
/// `;`, so the byte costs a reader nothing and the range needs no second look at the source
/// to find the terminator.
///
/// A declaration with no declarators — which the grammar does not admit — yields the empty
/// span at the declaration's end, so a caller emits its bare terminator through the same
/// path rather than a defensive arm of its own.
pub fn declaration_terminator_gap(view: AstView<'_>, decl: &VariableDeclaration) -> Span {
    Span {
        start: view
            .declarators(decl.declarations)
            .last()
            .map_or(decl.span.end, |last| last.span.end),
        end: decl.span.end,
    }
}

/// Build a DocId for a variable declaration in the caller's arena.
///
/// The declaration alone — **no terminator and no terminator gap**. The embedder that
/// calls this (Svelte's `{const …}` / `{let …}` tags) closes with `}`, and what may stand
/// between the declaration and that `}` is its own grammar's question, not this crate's:
/// a statement's `;` gap trails a same-line block *after* the `;` and defers a `//` past
/// it, both of which put a comment where the host's closer cannot follow it. So the host
/// owns the gap and the `;` together. Set `inputs.comments` to `&[]` when no comments
/// need to be preserved.
pub fn build_variable_declaration_doc(
    arena: &DocArena,
    decl: &VariableDeclaration,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
) -> DocId {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.build_embedded_variable_declaration_doc(decl)
    })
}

/// Build a DocId for a TypeScript expression with comments in the caller's arena.
///
/// Set `inputs.comments` to `&[]` when no comments need to be preserved.
pub fn build_expression_doc(
    arena: &DocArena,
    expression: &Expression,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
) -> DocId {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.build_root_expression_doc(expression)
    })
}

/// [`build_expression_doc`] with a pair the printer keeps around the node at `paren_target` —
/// the identifier a host's own syntax would misread bare ([`leading_let_span`]). The pair is
/// the one a statement head keeps around a leading `let` (`(let)[0];`), placed by the same
/// builder seam, so a node the printer rebuilds (a member chain's base) still takes it.
pub fn build_expression_doc_with_paren_target(
    arena: &DocArena,
    expression: &Expression,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
    paren_target: Span,
) -> DocId {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.with_expr_stmt_paren_target(Some(paren_target), || {
            printer.build_root_expression_doc(expression)
        })
    })
}

/// [`build_expression_doc`] for a value its host reads up to an `as` assertion that ENDS it
/// — a Svelte `{#each}` head with no `as` binding, which Svelte reads by rewinding to such an
/// assertion, so `{#each () => xs as A}` binds `A`. The value keeps a pair around the
/// assertion it would print last, or around the frozen node whose verbatim bytes would end
/// on one (`Printer::mark_trailing_as_assertion_pair`), so the host reads it as written.
pub fn build_expression_doc_keeping_trailing_as_pair(
    arena: &DocArena,
    expression: &Expression,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
) -> DocId {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.mark_trailing_as_assertion_pair(expression);
        printer.build_root_expression_doc(expression)
    })
}

/// The span of the identifier `let` when it is the first token `expression` prints — its
/// leftmost leaf through members, calls, operators and casts (`let`, `let.a`, `let[0]`,
/// `` let`t` ``, `let as A`, `let!`, `let + 1`), the walk the printer's own statement-head
/// rule reads — and `None` otherwise.
///
/// An embedder asks it where its own syntax reads a leading `let` another way: a Svelte
/// expression tag that opens on the word is a declaration tag (`{let a = 1}`), so the tag
/// `{(let).a}` keeps a pair, which [`build_expression_doc_with_paren_target`] prints. An
/// escaped spelling (`\u006cet`) is the name `let` too, and prints decoded.
#[must_use]
pub fn leading_let_span(view: AstView<'_>, source: &str, expression: &Expression) -> Option<Span> {
    match &printer::leftmost_no_lookahead(view, expression).kind {
        ExpressionKind::Identifier(id) if id.name(source, view) == "let" => Some(id.span),
        _ => None,
    }
}

/// Build the docs of a **bare** comma list's operands — a Svelte function binding's
/// `bind:value={get, set}`, which the host prints without the sequence's pair and with
/// its own separators — in the caller's arena.
///
/// Every operand is built by ONE printer, after the comma-list region rules have marked
/// the list as a sequence's own printer marks it: between an operand holding a `<` / `<<`
/// and a later one holding a `>` that may close the type-argument region the `<` opens,
/// the pairs the printer would otherwise decide inside an operand print as the author wrote
/// them, and an operand the author wrapped in a pair the rules keep — around a comparison
/// (`(a < b), c > (d, e)`), or around an assignment operand (`(x = a < b), c > (d, e)`),
/// which a sequence prints in its style's pair — is built inside it. An operand built on a
/// printer of its own sees no list, so a pair it adds or strips there (`(v) =>`,
/// `typeof c`, `(a < b)`) turns the two comparisons into one generic call.
///
/// `build(i)` answers whether this call builds operand `i`; where it answers `false` the
/// slot is `None` and the host builds that operand itself (a frozen operand, one printed
/// as its own source bytes). The marks read only the tree and the source, so an operand
/// the host builds is still counted in the list.
pub fn build_bare_sequence_operand_docs(
    view: AstView<'_>,
    arena: &DocArena,
    sequence: &ast::SequenceExpression,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
    mut build: impl FnMut(usize) -> bool,
) -> Vec<Option<DocId>> {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.mark_relational_sibling_authored_pairs(
            view.expr_list(sequence.expressions)
                .iter()
                .copied()
                .map(Some),
        );
        view.expr_list(sequence.expressions)
            .iter()
            .enumerate()
            .map(|(i, expr)| {
                build(i).then(|| {
                    let expr = view.expr(*expr);
                    printer
                        .build_bare_list_operand(expr, || printer.build_root_expression_doc(expr))
                })
            })
            .collect()
    })
}

/// Whether the comma list `elements` holds a `<` and, behind it, a `>` that may close the type
/// arguments the `<` opens (`[(a < b), c > (d, e)]`) — the list whose pairs follow the source,
/// by rules one printer applies over all of it. An embedder that prints a list's elements itself
/// hands the whole list to [`build_expression_doc`] where this answers `true`.
#[must_use]
pub fn list_may_read_as_type_arguments(
    view: AstView<'_>,
    source: &str,
    elements: &[Option<ExprId>],
) -> bool {
    let elements = elements.iter().map(|element| view.opt_expr(*element));
    printer::comma_list_region(view, source, elements).is_some()
}

/// The comment-broken layout of a Svelte **block binding pattern** (`{#each … as P}`,
/// `{#await … then P}`, `{:then P}`, `{:catch P}`), in the caller's arena — `Some` exactly when
/// a comment in `pattern` breaks its TypeScript twin (`const P = x`) open: then the twin's
/// expanded object or array pattern, `: T` tail included. `None` for every other pattern, whose
/// layout is the host's own.
pub fn build_block_pattern_broken_doc(
    arena: &DocArena,
    pattern: &Expression,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
) -> Option<DocId> {
    // The gate may build a default value's doc to ask whether it breaks, so it runs in a
    // printer of its own: the doc the host keeps is built fresh.
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.block_pattern_comment_breaks(pattern)
    })
    .then(|| {
        with_doc_printer(arena, inputs, embed, |printer| {
            printer.build_block_pattern_broken_doc(pattern)
        })
    })
}

/// Where `expression`'s doc STARTS PRINTING — its span start advanced past every grouping
/// paren on its left spine that this crate's printer strips.
///
/// The start twin of [`Expression::printed_end`], for a host whose own syntax opens a gap
/// **before** the expression and must decide a layout from what that gap holds. A comment the
/// author wrote inside a stripped shell (`{#if ( // c⏎a).b}`) sits *inside* the expression's
/// span, yet the printer hoists it ahead of the node and prints it exactly where a comment in
/// the host's gap would land — so a host that bounds its scan at `span().start` cannot see it
/// and answers one layout question two ways by authoring. Bound it here instead.
///
/// Unlike `printed_end` this cannot be a pure AST query: whether a pair is stripped or
/// RETAINED depends on the parenthesization rules and on what the pair holds, which is why it
/// takes the printer's inputs. A retained pair prints its own parens and keeps its comments
/// inside them, and this returns the span start unchanged there — correctly, since such a run
/// never reaches the host's gap.
///
/// ⚠️ **Layout questions only.** The hoisted run is printed by the expression's own doc, so a
/// host that also widened its *emitter* scan to here would print it twice.
pub fn expression_printed_start(
    arena: &DocArena,
    expression: &Expression,
    inputs: &PrinterInputs<'_>,
) -> u32 {
    // The walk's own first answer, asked before a printer is built: a spine whose first byte
    // is not a `(` has no shell, and the expression prints from its own start.
    if printer::left_spine_has_no_shell(inputs.source, expression) {
        return expression.span().start;
    }
    with_doc_printer(arena, inputs, EmbedContext::default(), |printer| {
        printer.left_spine_printed_start(expression)
    })
}

/// Build a DocId for an expression the host is printing as an **assignment value**, in
/// the caller's arena — `build_expression_doc` plus the position mark
/// (`Printer::mark_assignment_value`).
///
/// The one position-keyed layout rule a host would otherwise miss: an *inlining* logical
/// chain (`a ?? b ?? [1]`) whose earlier operators need a home takes prettier's
/// `samePrecedenceSubExpression` arm, `group([head, indent(rest)])`, and reaches it only
/// where the value's parent is one of prettier's `shouldIndentIfInlining` nodes. tsv_svelte's
/// `{@const}` tag is exactly that parent — prettier-plugin-svelte prints the tag's body as an
/// AssignmentExpression, one of those nodes — while `{const}`/`{let}` get the mark for free through
/// [`build_variable_declaration_doc`]. Without it the two sibling tags disagree on one shape.
///
/// The value is also marked as the operand of prettier's member call-object clause
/// (`Printer::mark_member_call_tail_operand`), the position an assignment's value holds: a
/// member read off a call with arguments (`a.b(c).d`) prints that last lookup unbroken, so
/// the value breaks after the host's operator and inside the call's arguments rather than
/// before the `.d`.
///
/// Three obligations on the caller, none of which the type system states:
///
/// - `expression` must be the value of a real assignment position in the host's syntax, not
///   merely a value the host places after an `=`-like token. The mark is what tells the chain
///   builder the enclosing layout has *withheld* its break-after-operator for this value; a
///   host that breaks after its own operator anyway would stack a second indent.
/// - `embed.mode` should be `LayoutMode::Standalone`. An Embedded root already takes
///   continuation indent from the root question itself, so the mark is inert there — passing
///   Embedded is not wrong, but it is not what this seam is for.
/// - Nothing else is marked: the target is keyed by `expression`'s own span and the printer
///   is fresh per call, so a nested binary (a ternary's test, an operand's own sub-chain)
///   reads `false` exactly as it does inside a `<script>`.
///
/// `value_gap_start` is the host's layout verdict for a **curried arrow chain**, the one
/// value whose shape depends on it. `Some(start)`: the host leaves the break after its
/// operator to the value AND hands it the operator→value gap `[start, value start)` — the
/// host prints no comment in that gap, the value prints them all — so the chain takes the
/// assignment-RHS shape and owns that break itself (`=⏎(a) =>⏎(b) =>`, the heads at one
/// indent), a comment run in the gap leading its first head behind the break. `None`: the
/// host has placed the value itself — it broke after its operator for a comment in the gap,
/// or keeps a commented value on the operator's line — and the chain takes the default
/// shape. A chain whose heads force the break ([`curried_chain_breaks_after_operator`]) owns
/// no break of its own either way: the host breaks after its operator for it, and on `Some`
/// the gap's run leads the first head below that break, as the `<script>` declarator
/// prints it.
pub fn build_assignment_value_expression_doc(
    arena: &DocArena,
    expression: &Expression,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
    value_gap_start: Option<u32>,
) -> DocId {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.build_assignment_value_root_doc(expression, value_gap_start)
    })
}

/// The whole `" =" …` right-hand side of a host's assignment seam — operator, the
/// operator→value comment run, and the value — for a **curried arrow chain** whose gap
/// stacks it under the break the comment forces, exactly as a `<script>` declarator does:
/// a `//` on the operator's line (kept there), or an indentable block leading the value.
/// The chain's heads then stand at one indent under the operator, as with no comment,
/// whether the chain breaks for width or because its heads force it. `None` for every other
/// value and gap, and the host keeps its own layout.
///
/// `operator_pos` is the `=`'s byte offset; the gap runs from past it to the value. On
/// `Some` the returned doc prints every comment in that gap, so the host must print none
/// of them. `build_suffix` (the host's trailing run) is handed the value's doc, only on
/// `Some` — the run may have to flush what the value defers to its end — and its doc is
/// placed after the value inside the indent the value stands at; the host's closer follows
/// the returned doc directly, one level out.
pub fn build_stacked_curried_chain_rhs_doc(
    arena: &DocArena,
    expression: &Expression,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
    operator_pos: u32,
    build_suffix: impl Fn(DocId) -> DocId,
) -> Option<DocId> {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.build_stacked_curried_chain_rhs_doc(expression, operator_pos, build_suffix)
    })
}

/// The whole `" =" …` right-hand side of a host's assignment seam whose operator→value gap
/// holds a block run the author broke AFTER (`= /* c */⏎value`) — the `<script>`
/// declarator's broke-after arm (`Printer::broke_after_operator_rhs_doc`), so the two hosts
/// cannot answer one comment two ways: a value that fits behind the run collapses onto the
/// operator's line (`= /* c */ value`), one that does not keeps the run on its own line with
/// the value below it. `None` for every other gap (an empty one, a line comment, a run glued
/// through to the value, a run holding an own-line comment before a value with no hard
/// break), and the host keeps its own layout.
///
/// `operator_pos` is the `=`'s byte offset; the gap runs from past it to the value's start.
/// `build_value` builds the value WITHOUT the gap's run — on `Some` the returned doc prints
/// that run, so the host must print none of it — but with any comment the value owns, which
/// the run leaves to it. It is called at most once, and its doc is discarded on `None`.
pub fn build_broke_after_operator_rhs_doc(
    arena: &DocArena,
    expression: &Expression,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
    operator_pos: u32,
    build_value: impl FnOnce() -> DocId,
) -> Option<DocId> {
    with_doc_printer(arena, inputs, embed, |printer| {
        let rhs = printer.broke_after_operator_rhs_doc(
            operator_pos + 1,
            expression.span().start,
            build_value,
        )?;
        Some(arena.concat(&[arena.text(" ="), rhs]))
    })
}

/// Whether `expression` is a curried arrow chain (an arrow whose body is another arrow) —
/// the value that can take the operator→value gap's comment run in behind the break after
/// its operator ([`build_assignment_value_expression_doc`]'s `value_gap_start`), whether
/// the chain owns that break or its heads force it
/// ([`curried_chain_breaks_after_operator`]).
pub fn is_curried_arrow_chain(view: AstView<'_>, expression: &Expression) -> bool {
    printer::is_curried_arrow_chain(view, expression)
}

/// Whether `expression` is a curried arrow chain whose heads force the break after the
/// operator of the assignment it is the value of — prettier's `shouldBreakChain` read at
/// its `chooseLayout` site (`chain-tail-arrow-chain`): a head with type parameters, a
/// return type over parameters, or a non-identifier parameter. The host owes such a value a
/// mandatory break after its operator; the heads then stack under it.
pub fn curried_chain_breaks_after_operator(view: AstView<'_>, expression: &Expression) -> bool {
    printer::is_curried_arrow_chain_that_breaks(view, expression)
}

/// Build a DocId for a single comment (`/* … */` / `// …`) in the caller's arena,
/// through the same rendering the standalone TS printer uses.
///
/// A multi-line block comment reindents to context and propagates its break via a
/// `MultilineText` node, identically to an owned leading comment
/// (`prepend_owned_leading_comment`). `tsv_svelte` uses it for a *non-owned* leading
/// comment in a directive-value gap (`bind:value={/* c⏎*/ (a > b)}`): a discarded
/// grouping `(` leaves the comment positional rather than owned, so the gap emits it —
/// and a multi-line block there must force the same expansion the bare (owned)
/// authoring takes, which the gap's plain source-span emitter cannot. `EmbedContext`
/// is irrelevant to comment rendering, so it is not exposed (a default is used).
pub fn build_comment_doc(
    arena: &DocArena,
    comment: &ast::Comment,
    inputs: &PrinterInputs<'_>,
) -> DocId {
    with_doc_printer(arena, inputs, EmbedContext::default(), |printer| {
        printer.build_comment_doc(comment)
    })
}

/// Build a DocId for a function parameter list (`(…)`) with comments, in the caller's arena.
///
/// Routes each parameter through the same comment-aware, `FunctionParameter`-context
/// printer a real function signature uses, so interior comments (`{ a = /* c */ 1 }`),
/// boundary comments (`a /* c */, b`), the single-pattern hug, and nesting-depth
/// expansion all match a standalone parameter list. `params_start` / `trailing_comments_end`
/// are the source positions of the `(` and `)` (for leading / dangling / trailing comment
/// lookup). Emits no group of its own — the caller's surrounding group controls breaking.
/// Used by `tsv_svelte` for `{#snippet}` parameters.
pub fn build_function_params_doc(
    arena: &DocArena,
    params: &[Expression],
    params_start: Option<u32>,
    trailing_comments_end: Option<u32>,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
) -> DocId {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.build_params_doc_with_comments(params, params_start, trailing_comments_end)
    })
}

/// Build a DocId for a type-parameter declaration (`<…>`) with comments, in the caller's arena.
///
/// Routes the generics through the same comment-aware, width-wrapping type-parameter printer a
/// real function/class signature uses, so constraints (`<T extends X>`), defaults (`<T = X>`),
/// modifiers (`<const T>`), interior comments (`<T /* c */>`), and per-param wrapping of a long
/// generic list all match a standalone declaration. The emitted doc includes its own group and
/// the surrounding `<` / `>`, breaking independently of the parameter list. Used by `tsv_svelte`
/// for `{#snippet}` generics.
pub fn build_type_parameters_doc(
    arena: &DocArena,
    type_parameters: &TSTypeParameterDeclaration,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
) -> DocId {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.build_type_parameter_declaration_doc_wrapping(type_parameters)
    })
}

/// Build a DocId for a type annotation (`: T`) with comments, in the caller's arena.
///
/// Routes the annotation through the same comment-aware printer a real declaration
/// uses, so a comment between the `:` and the type keeps its place. Used by
/// `tsv_svelte` for a **destructuring** block binding pattern
/// (`{#each xs as { a }: T}`, `{:then { a }: T}`), whose braces the Svelte printer
/// builds itself (its own comment-preserving path) and which therefore has to
/// append the annotation tail explicitly — an identifier binding gets it for free
/// from the TypeScript pattern printer.
pub fn build_type_annotation_doc(
    arena: &DocArena,
    annotation: &TSTypeAnnotation,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
) -> DocId {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.build_type_annotation_doc_public(annotation)
    })
}

/// Build a DocId for a TypeScript program in the caller's arena.
///
/// Returns a DocId that can be rendered with the arena.
/// Used when embedding TypeScript in other formats like Svelte's `<script>`.
///
/// `line_table` must be the host document's whole-source line table (spans are absolute,
/// so a table over an island slice is wrong); `comments` stay **island-local** (taken from
/// `program`), which is load-bearing rather than incidental — `push_program_trailing_comments`
/// scans to `source.len()` and the statement walk opens at byte 0, so an array holding the
/// host's template comments would emit every one of them into this `<script>`. That is why
/// this island builds its own environment instead of borrowing the host's `ts_inputs()`
/// like every template island, and therefore why it applies the comment-view merge
/// (`tsv_lang::merge_nestled_block_comments`) a second time. The two agree by construction:
/// the merge is a function of the source bytes, and an island's comments are a contiguous
/// run of the host's — the print-once ledger, which the host registers from ITS merge,
/// grades that agreement on every Svelte fixture.
///
/// `keeps_string_spelling` is [`PrinterInputs::keeps_string_spelling`].
pub fn build_program_doc(
    arena: &DocArena,
    program: &Program,
    view: AstView<'_>,
    source: &str,
    line_table: LineTable<'_>,
    embed: EmbedContext,
    keeps_string_spelling: bool,
) -> DocId {
    with_program_printer(arena, program, view, source, line_table, embed, |printer| {
        printer.keeps_string_spelling = keeps_string_spelling;
        printer.build_program_doc(program)
    })
}

/// [`build_program_doc`] without the program's trailing newline, or `None` when the program
/// prints nothing (every statement a dropped `;`, no comment).
///
/// For an embedder that places the body between delimiters of its own, inside its own
/// document's doc rather than rendering it separately: a `<script>` nested in Svelte markup,
/// whose closing tag takes the line break the program would otherwise end with. The body
/// renders at whatever indentation the host's doc gives it, so verbatim text — a template
/// literal's quasis, a non-indentable block comment's interior, a `prettier-ignore` slice —
/// keeps its columns while every break the printer owns is indented. The contract is
/// [`build_program_doc`]'s: `source` is the whole host document, the program was parsed at
/// host-absolute offsets ([`parse_embedded`]), and `line_table` is the host's.
///
/// The program comes WITH its stores, as a [`ParsedTs`]: a nested body is parsed into stores
/// of its own, never the host document's, and taking the pair whole makes reading it through
/// the host's view a type error rather than a wrong read.
pub fn build_program_body_doc(
    arena: &DocArena,
    parsed: &ParsedTs,
    source: &str,
    line_table: LineTable<'_>,
    embed: EmbedContext,
    keeps_string_spelling: bool,
) -> Option<DocId> {
    let program = &parsed.program;
    let (body, has_output) = with_program_printer(
        arena,
        program,
        parsed.view(),
        source,
        line_table,
        embed,
        |printer| {
            printer.keeps_string_spelling = keeps_string_spelling;
            printer.build_program_body_doc(program)
        },
    );
    has_output.then_some(body)
}

pub use crate::printer::AssignmentLayout;

/// How an embedding host lays out its own `target = value` seam: the assignment printer's
/// layout choice (prettier's `chooseLayout`), asked of the host's target and value so the
/// host cannot drift from it — tsv_svelte's `{@const}` tag, which prettier-plugin-svelte
/// formats as an `AssignmentExpression`. `left_doc` is the host's printed target, built in
/// `arena`.
pub fn host_assignment_layout(
    arena: &DocArena,
    target: &Expression,
    value: &Expression,
    left_doc: DocId,
    inputs: &PrinterInputs<'_>,
    embed: EmbedContext,
) -> AssignmentLayout {
    with_doc_printer(arena, inputs, embed, |printer| {
        printer.host_assignment_layout(target, value, left_doc)
    })
}

/// Whether `expression`, printed at a position that adds no pair of its own, ENDS on the
/// closing `>` of an instantiation expression's type argument list — `f<T>`, or a node
/// whose rightmost printed child does (`-f<T>`, `a ?? f<T>`, `c ? a : f<T>`,
/// `() => f<T>`, `await f<T>`).
///
/// An embedder asks it where its own syntax puts a WORD right after the expression:
/// acorn-typescript, the parser Svelte hands a block head to, reads a type argument list
/// only where the next token cannot start an expression on the same line, so a bare
/// `{#each f<T> as item}` is the comparison `f < T > as` and does not parse. `tsv_svelte`
/// wraps an `{#each}` head and a shorthand `{#await}` head in a pair when this answers
/// `true`, the block-head twin of the pair the left of `as` / `satisfies` keeps.
#[must_use]
pub fn prints_ending_on_instantiation_close(view: AstView<'_>, expression: &Expression) -> bool {
    printer::ends_with_instantiation_close(view, expression, false)
}

/// Where the regex literal `expression` PRINTS FIRST begins — when its first printed byte,
/// at a position that adds no pair of its own, is a regex literal's opening `/` (`/a/.test(s)`,
/// `(/a/) ? b : c` once the author's pair is stripped); `None` when a kept pair or any other
/// token comes first.
///
/// An embedder asks it where its own syntax reads a leading `/` another way: Svelte reads
/// `{/` in text position as a block close, so `{/a/.test(s)}` does not parse. `tsv_svelte`
/// wraps such a tag's expression in a pair, the text-position twin of the pair
/// [`prints_ending_on_instantiation_close`] answers for a block head.
#[must_use]
pub fn leading_regex_start(view: AstView<'_>, expression: &Expression) -> Option<u32> {
    printer::leading_regex_start(view, expression)
}

/// The span of the decorated class `expression` PRINTS FIRST, or `None` when a kept pair or any
/// other token comes first — [`leading_regex_start`]'s question for a class's `@`.
///
/// An embedder asks it where its own syntax reads a leading `@` another way: Svelte reads `{@`
/// as a tag's opener, so `{@dec class {}.a}` does not parse. `tsv_svelte` keeps the class's pair
/// there through [`build_expression_doc_with_paren_target`].
#[must_use]
pub fn leading_decorated_class_span(view: AstView<'_>, expression: &Expression) -> Option<Span> {
    printer::leading_decorated_class(view, expression).map(Expression::span)
}

/// The TypeScript grammar's answers to the operand ends a raw byte scan cannot read
/// (whether a `>` closes a type-argument list, whether a `)` or an `of` precedes an operand, and
/// the grammar's reading of a `}`), each read off one forward walk of the scan's region that
/// the scan keeps in its `ScanWalk`.
///
/// The raw scans that find where an expression ENDS before this crate's parser reads it
/// (the arrow-head lookahead, the function-type lookahead and the printer's paren scan)
/// take it, so each reads a `/` the way that parser will. A `}` is read by a walk of the
/// scan's region that keeps the grammar's frames (`{} / 2` divides, `if (c) {}⏎/re/` opens
/// a regex), and a `}` the walk cannot place stops the scan as the end of its input would,
/// so no answer depends on what follows the region. A Svelte island's scan reads the `}`
/// as acorn does instead ([`ACORN_ISLAND_GRAMMAR`]), since acorn settles where it ends.
pub const OPERAND_GRAMMAR: tsv_lang::source_scan::OperandGrammar =
    tsv_lang::source_scan::OperandGrammar {
        closes_type_arguments: parser::closes_type_arguments,
        precedes_operand: parser::precedes_operand::<true>,
        closes_braced_operand: parser::closes_braced_operand_in_grammar::<true>,
        start: tsv_lang::source_scan::ScanStart::Expression,
    };

/// [`OPERAND_GRAMMAR`] plus acorn's reading of a `}` — the grammar for a scan that finds
/// where a Svelte island ends.
///
/// Svelte hands each island's expression to acorn as a parse of its own, so the island
/// ends where acorn's tokenizer says it does: a `/` after an object literal's `}`, or after
/// a function or class body acorn takes for an expression's, divides, and the scan must not
/// read a regex there and run past the island's own `}`. The `}` question is answered by a
/// walk that keeps acorn's token contexts, which are a tokenizer's heuristic and not the
/// grammar's reading (`parser/expression_braced_operand.rs`) — which is why only a scan
/// whose region acorn will parse takes this grammar. It scans a whole expression
/// (`ScanStart::Expression`); a template literal's interpolations are scanned as their own
/// kind by the scan itself.
pub const ACORN_ISLAND_GRAMMAR: tsv_lang::source_scan::OperandGrammar =
    tsv_lang::source_scan::OperandGrammar {
        closes_braced_operand: parser::closes_braced_operand::<true>,
        start: tsv_lang::source_scan::ScanStart::Expression,
        ..OPERAND_GRAMMAR
    };

/// [`OPERAND_GRAMMAR`] for text written in JS, which has no type arguments: every `>` is
/// an operator, and the walk that reads a `)`, an `of` and a `}` takes no `<` for a list's.
const JS_OPERAND_GRAMMAR: tsv_lang::source_scan::OperandGrammar =
    tsv_lang::source_scan::OperandGrammar {
        precedes_operand: parser::precedes_operand::<false>,
        closes_braced_operand: parser::closes_braced_operand_in_grammar::<false>,
        start: tsv_lang::source_scan::ScanStart::Expression,
        ..tsv_lang::source_scan::OperandGrammar::BYTES_ONLY
    };

/// [`ACORN_ISLAND_GRAMMAR`] for an island written in JS, as [`JS_OPERAND_GRAMMAR`] is
/// [`OPERAND_GRAMMAR`]'s.
const JS_ACORN_ISLAND_GRAMMAR: tsv_lang::source_scan::OperandGrammar =
    tsv_lang::source_scan::OperandGrammar {
        closes_braced_operand: parser::closes_braced_operand::<false>,
        ..JS_OPERAND_GRAMMAR
    };

/// The operand grammar of a raw scan over text written in `dialect`, where this crate's parser
/// is the only reader: [`OPERAND_GRAMMAR`], or its JS form.
///
/// A scan takes the grammar from what holds its text — the parser, or the printer — so the two
/// read a `/` alike. A scan over type syntax takes [`OPERAND_GRAMMAR`] itself: a type is
/// TypeScript wherever one is read.
#[inline]
#[must_use]
pub fn operand_grammar(dialect: Dialect) -> &'static tsv_lang::source_scan::OperandGrammar {
    match dialect {
        Dialect::Js => &JS_OPERAND_GRAMMAR,
        Dialect::Ts => &OPERAND_GRAMMAR,
    }
}

/// [`operand_grammar`] for a scan that finds where a Svelte island written in `dialect` ends:
/// [`ACORN_ISLAND_GRAMMAR`], or its JS form.
#[inline]
#[must_use]
pub fn acorn_island_grammar(dialect: Dialect) -> &'static tsv_lang::source_scan::OperandGrammar {
    match dialect {
        Dialect::Js => &JS_ACORN_ISLAND_GRAMMAR,
        Dialect::Ts => &ACORN_ISLAND_GRAMMAR,
    }
}

// The ECMAScript identifier grammar, for embedders that read an identifier out of
// their OWN syntax rather than through this crate's lexer: a `{#snippet}` name and
// an `{#each}` index are JS identifiers that Svelte reads with acorn's
// `isIdentifierStart` / `isIdentifierChar`, so tsv_svelte must ask the same
// question. Exported rather than re-derived — `char::is_alphabetic` /
// `is_alphanumeric` is not this class in either direction (U+2118 is `ID_Start`
// and not alphabetic; U+00B2 is alphanumeric and not `ID_Continue`).
pub use crate::lexer::ident::{is_id_continue, is_id_start};

#[cfg(feature = "json")]
pub use crate::ast::convert::{
    CommentAttach, CommentMode, EmbedWriter, IslandComments, write_expression_embedded,
    write_identifier_expression_with_character, write_pattern_embedded, write_program_embedded,
    write_variable_declaration_embedded,
};
/// The embedded writers' tape twins — the same entry points in the writer's tape copy, writing
/// into a `tsv_lang::tape::TapeWriter` — which `tsv_svelte`'s tape copy composes.
#[cfg(feature = "_tape")]
pub use crate::ast::convert::{
    write_expression_embedded_tape, write_identifier_expression_with_character_tape,
    write_pattern_embedded_tape, write_program_embedded_tape,
    write_variable_declaration_embedded_tape,
};

/// Format a TypeScript AST back to source code — the hidden, AST-taking primitive beneath [`format()`], which
/// is the public one-shot (parse and format a `&str`). Unlike [`format()`] it does no fold.
///
/// `source` must hold **no carriage return**: the printers split lines on `\n` alone, so a
/// `\r` would reach the output verbatim and the same document could format two ways on two
/// passes. Parse a CR-folded text (`tsv_lang::printing::normalize_carriage_returns`, via
/// `parse_folded`) and format it with `format_folded_in`, or call [`format()`], which
/// does both. Debug builds assert it.
///
/// # Arguments
///
/// * `program` - The TypeScript AST to format
///
/// # Returns
///
/// The formatted TypeScript source code as a String
///
/// # Example
///
/// ```
/// # fn main() -> tsv_ts::Result<()> {
/// let source = "const x=42;";
/// let ast = tsv_ts::__private::parse(source)?;
/// let formatted = tsv_ts::__private::format_ast(&ast, source);
/// assert_eq!(formatted, "const x = 42;\n");
/// # Ok(())
/// # }
/// ```
pub fn format_ast<'a>(parsed: impl Into<ParsedTsRef<'a>>, source: &str) -> String {
    let arena = DocArena::for_source(source);
    format_ast_in(parsed, source, &arena)
}

/// Format into a caller-provided doc arena.
///
/// The same precondition on `source` as [`fn@format_ast`]: no carriage return.
///
/// Identical output to [`fn@format_ast`], but the doc IR is built into `arena` instead
/// of a freshly allocated one, so a driver that formats many files can reuse one
/// arena across them (`arena.reset()` between files retains the buffers). Nothing
/// borrowed from `arena` escapes — the result is an owned `String` — so the
/// caller may reset and reuse it the moment this returns.
pub fn format_ast_in<'a>(
    parsed: impl Into<ParsedTsRef<'a>>,
    source: &str,
    arena: &DocArena,
) -> String {
    let line_breaks = LineBreaks::new(source, arena.take_line_breaks_scratch());
    format_document_in(parsed.into(), source, line_breaks, arena)
}

/// Parse TypeScript source code into an internal AST
///
/// # Arguments
///
/// * `source` - The TypeScript source code to parse
///
/// # Returns
///
/// * `Ok(ParsedTs)` - The parsed AST and its stores
/// * `Err(Error)` - If parsing fails
///
/// # Example
///
/// ```
/// # fn main() -> tsv_ts::Result<()> {
/// let ast = tsv_ts::__private::parse("const x = 42;")?;
/// # Ok(())
/// # }
/// ```
pub fn parse(source: &str) -> Result<ParsedTs> {
    parsed(source.len(), |stores| parse_into(source, stores))
}

/// [`parse`] into a caller's `stores`, for a warm path that keeps them across documents.
pub fn parse_into(source: &str, stores: &mut AstStores) -> Result<Program> {
    parse_as_into(source, Reading::default(), stores)
}

/// Parse TypeScript source against an explicit [`Goal`] (`Script` vs `Module`).
///
/// [`parse`] is the `Goal::Module` form (the default, correct for Svelte
/// `<script>` and ~all real TS), and [`parse_as`] takes the language too. Pass `Goal::Script` to
/// parse a standalone script, where `await` is an ordinary identifier and top-level
/// `import`/`export` declarations, `import.meta`, and top-level `await` expressions are syntax
/// errors — a TypeScript namespace body holds `import`/`export` at either goal, since tsc decides
/// module-ness from top-level statements alone. The goal carries no strictness of its own past
/// `Module`: a script is sloppy unless its directive prologue holds a `"use strict"`, so the
/// strict-mode rules the parser enforces parse only under a directive-free `Script`. Which
/// constructs those are is enumerated once, on the flag that gates them (`Parser::strict`).
pub fn parse_with_goal(source: &str, goal: Goal) -> Result<ParsedTs> {
    parse_as(source, Reading::ts(Some(goal)))
}

/// Parse a source as `reading` names it, at one settled goal: an unnamed one is
/// [`Goal::Module`], with no retry. In [`Dialect::Js`] a `<` behind an operand is a comparison,
/// so `f(a < b, c > (d))` passes two comparisons where TypeScript reads a generic call.
pub fn parse_as(source: &str, reading: Reading) -> Result<ParsedTs> {
    parsed(source.len(), |stores| {
        parse_as_into(source, reading, stores)
    })
}

/// [`parse_as`] into a caller's `stores`.
pub fn parse_as_into(source: &str, reading: Reading, stores: &mut AstStores) -> Result<Program> {
    Error::ensure_source_fits(source)?;
    let goal = reading.goal.unwrap_or_default();
    parser::parse_typescript_with_goal(source, goal, reading.dialect, stores)
        .map_err(|e| e.with_context(source, WIRE_COORDINATES))
}

/// How many type nodes `stores` holds, for a debug check to ask whether a parse added any.
#[cfg(debug_assertions)]
pub fn type_count(stores: &AstStores) -> usize {
    stores.tys.len()
}

/// Parse a source at the goal `reading` names, or — when it names none — at `Module`
/// with a `Script` retry, both attempts in its language.
///
/// The **format** path's parse, and the type strip's ([`strip_into`]). A named goal is
/// exact, the same parse [`parse_as`] runs. An unnamed one means the caller never named a
/// source type (`tsv format <path>`, an editor's `format_typescript(source)`): the bare-name
/// tier of the crate docs' [Goals](crate#goals), which also states which error is reported
/// when both attempts fail ([`Error::is_goal_gated`] marks a goal gate). Pinned by
/// `tests/format_fallback_error_attribution.rs`.
///
/// **A module attempt the depth limit refused takes no retry** ([`ErrorKind::TooDeep`]):
/// the limit is no verdict on the grammar, and the script grammar reads every construct the
/// module one accepts as the same tree but `await`, which it reads as a name — so a script
/// attempt could only succeed by reading the source differently
/// (`await <T>a` as `await < T > a`) — a reading chosen by the limit rather than by the
/// source, which the same text one level shallower would never have been given.
///
/// [`parse`] and [`parse_as`] have no fallback: a parse hands back an AST
/// whose `sourceType` is a claim about which grammar produced it, and a retry would
/// make that claim depend on the input. Formatting exposes neither the AST nor the
/// source type, and the printer never reads the goal, so the retry changes no output
/// for anything the module grammar already accepts — the strip's reason too: it hands
/// back JS text, and no verdict of its walk reads the goal. The retry parses into the same
/// stores with no reset between the two attempts, so a script's high-water is the failed
/// module attempt plus the script parse — an error-path cost only.
pub fn parse_or_fallback(source: &str, reading: Reading) -> Result<ParsedTs> {
    parsed(source.len(), |stores| {
        parse_or_fallback_into(source, reading, stores)
    })
}

/// [`parse_or_fallback`] into a caller's `stores`. A script retry appends after
/// the failed module attempt's rows, which nothing names.
pub fn parse_or_fallback_into(
    source: &str,
    reading: Reading,
    stores: &mut AstStores,
) -> Result<Program> {
    if reading.goal.is_some() {
        return parse_as_into(source, reading, stores);
    }
    let mut at = |goal| {
        let reading = Reading {
            goal: Some(goal),
            ..reading
        };
        parse_as_into(source, reading, stores)
    };
    at(Goal::Module).or_else(|module_error| {
        if module_error.kind() == ErrorKind::TooDeep {
            return Err(module_error);
        }
        at(Goal::Script).map_err(|script_error| {
            // A goal gate proves the source a module; past that, the further error is
            // the file's own and a tie keeps the module's. The one positionless error a
            // TypeScript parse raises (`SourceTooLarge`) is raised by both attempts alike, so
            // the comparison never sees a `None` against a `Some`.
            if !script_error.is_goal_gated() && script_error.position() > module_error.position() {
                script_error
            } else {
                module_error
            }
        })
    })
}

/// Convert internal AST to compact JSON wire bytes with character-based positions
///
/// The span-only wire every binding ships, and `tsv parse`'s default: each node carries
/// `start` / `end` as UTF-16 offsets and no `loc`. Line/column is a pure function of those
/// offsets plus the source, so a consumer holding the source loses nothing — it derives
/// `loc` on demand (the npm packages' `{locations: true}`), and emission skips the line
/// table entirely, mirroring acorn's own `locations: false`.
///
/// The **sole emission path** for its wire: emits the wire JSON directly during a single
/// walk of the internal AST (the writer in `ast/convert/write/`), never materializing a
/// typed public tree or an intermediate `Value`, and fuses the byte→UTF-16 offset
/// translation into that walk: the writer receives the byte→UTF-16 map via
/// `WirePositions` and emits final char-space positions directly, so no post-conversion
/// translation walk runs. For ASCII sources the map is empty and emission is byte-space
/// passthrough. Returning bytes lets a consumer that never needs `&str` skip the
/// O(output) UTF-8 validation `convert_ast_json_string` pays (the output is several times
/// the source).
#[cfg(feature = "json")]
pub fn convert_ast_json_bytes<'a>(parsed: impl Into<ParsedTsRef<'a>>, source: &str) -> Vec<u8> {
    ast::convert::write_program_bytes(parsed.into(), source, tsv_lang::Wire::Span)
}

/// The span-only wire's TAPE (`docs/tape_format.md`), written directly into `sink` by the
/// wire writer's tape copy — the same walk as [`convert_ast_json_bytes`], its strings
/// true-offset refs. Finish it with `sink.finish_words()` / `sink.finish_bytes()`, which refuse
/// a tape the writer left inconsistent.
#[cfg(feature = "_tape")]
pub fn write_tape<'a>(
    parsed: impl Into<ParsedTsRef<'a>>,
    source: &str,
    sink: &mut tsv_lang::tape::TapeSink,
) {
    ast::convert::write_program_tape(parsed.into(), source, sink);
}

/// The TAPE of an embedded expression island written under `env` — the tape twin of
/// `write_expression_embedded`, its comment attach included (a template island's shape) — for
/// the tape gates, which grade the comment emitter through it apart from a Svelte host.
#[cfg(feature = "_tape")]
pub fn write_expression_island_tape(
    expr: &Expression,
    env: EmbedWriter<'_>,
    sink: &mut tsv_lang::tape::TapeSink,
) {
    ast::convert::write_expression_island_tape(expr, env, sink);
}

/// Convert internal AST to compact JSON wire bytes **with** per-node `loc`.
///
/// The `convert_ast_json_bytes` wire plus a `loc` on every node — the line (1-based) and
/// column (0-based, UTF-16 code units) of its own `start` / `end` under ECMAScript's line
/// terminators (CR, LF, CRLF, LS, PS), which is acorn's. `tsv parse --locations` writes it.
#[cfg(feature = "locations")]
pub fn convert_ast_json_bytes_with_locations<'a>(
    parsed: impl Into<ParsedTsRef<'a>>,
    source: &str,
) -> Vec<u8> {
    ast::convert::write_program_bytes(parsed.into(), source, tsv_lang::Wire::Loc)
}

/// The `String` form of `convert_ast_json_bytes` for `&str` boundaries (`parse_to_json`):
/// same wire bytes plus one UTF-8 validation of the output. Byte-oriented consumers should
/// prefer the bytes variant.
///
/// There is no `_with_locations` `String` twin: `parse_to_json_with` validates the
/// loc-bearing bytes itself.
#[cfg(feature = "json")]
#[expect(clippy::expect_used)]
pub fn convert_ast_json_string<'a>(parsed: impl Into<ParsedTsRef<'a>>, source: &str) -> String {
    String::from_utf8(convert_ast_json_bytes(parsed, source))
        .expect("writer emits valid UTF-8 (source slices + ASCII fragments)")
}

/// Parse a standalone module with grouping parens preserved.
///
/// Like [`parse`] but keeps `(expr)` as a `ParenthesizedExpression` node (acorn's
/// `preserveParens: true`), so the paren structure is
/// present in the AST and its wire JSON. The binding audit uses this to reparse
/// formatted output and see which parenthesized subtree a glued comment binds to
/// — a re-binding is invisible in the paren-free public AST.
///
/// ⚠️ The tree is for the **wire** (`convert_ast_json_*`) and for walks that read it,
/// never for [`crate::format()`] or any other printer entry point: a `ParenthesizedExpression`
/// answers no paren question about its position, so the printer refuses one in a debug
/// build and prints its contents bare in a release one — dropping every pair the
/// position needs (`(x + y) * 2` → `x + y * 2`). Format the [`parse`] tree instead.
pub fn parse_preserve_parens(source: &str, dialect: Dialect) -> Result<ParsedTs> {
    parsed(source.len(), |stores| {
        Error::ensure_source_fits(source)?;
        parser::parse_typescript_preserve_parens(source, dialect, stores)
            .map_err(|e| e.with_context(source, WIRE_COORDINATES))
    })
}

/// Whether a block comment's content (delimiters excluded) is a JSDoc type cast —
/// the `/**`-form comment carrying `@type`/`@satisfies` that binds forward to the
/// `(` it precedes (prettier's `isTypeCastComment`).
///
/// Exposed for the binding audit, which classifies a glued comment's anchor rule
/// by whether it is a cast (its parens are expected — the audit looks *inside*
/// them) or an ordinary glued/annotation comment (its next token is what it binds).
pub fn is_jsdoc_type_cast_comment(content: &str) -> bool {
    parser::is_jsdoc_type_cast_comment(content)
}
