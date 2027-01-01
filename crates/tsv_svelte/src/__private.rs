//! Plumbing for the sibling tsv crates — the bindings' shared format path (`tsv_binding`)
//! and the dev tooling. Not public API: nothing here is covered by semver, and any item
//! may change or go away in any release.

use super::*;

use crate::ast::{ParsedSvelteRef, SvelteStores, SvelteView};
/// A document's stores, their per-thread parking through the slots `tsv_ts` and `tsv_css`
/// own, and the slot a caller owns.
pub use crate::ast::{WarmStores, park_stores, take_stores, with_stores};
/// The Svelte-shaped HTML answers `tsv_svelte_compile` and `tsv_debug` read — the crate's own
/// `html` module, where each item's doc says where it departs from the spec.
pub use crate::html::{is_mathml_element, is_svg_element, preserves_whitespace};
use crate::language::DocumentLanguage;
/// The Svelte compiler's collapsible-whitespace class and a text's edge run, which
/// `tsv_debug`'s audits read — the crate's own `whitespace` module.
pub use crate::whitespace::{is_collapsible_ws_char, text_edge_ws};
use tsv_ts::Dialect;
use tsv_ts::ast::AstStores;

/// Parse a document the format path folded (`tsv_lang::printing::normalize_carriage_returns`)
/// — the parse every Svelte format entry point runs: the CLI, the bindings' `parse_format!`
/// and [`format()`]. A parse error is reported in the caller's own coordinates
/// (`FoldedSource::parse_with`).
///
/// **The one place the fold could change meaning, refused.** Svelte's template reader ends
/// an in-tag `//` comment (`<div // c⏎class="x">`) at the next `\n` alone, so a lone `<CR>`
/// inside one is comment text — and folding it to `<LF>` would end the comment there, turning
/// the rest of its line into markup (a real `class` attribute above, or a parse of a document
/// whose own bytes do not parse). A `<CR>` with only whitespace after it in the comment (a
/// doubled `<CR><CR><LF>` ending) ends it where the fold does, and is let through. Everywhere else the fold keeps meaning (acorn ends a line at
/// a `<CR>` too; HTML normalizes it in text and attribute values; a block comment only changes
/// its own bytes). So when the fold rewrote a lone `<CR>`
/// (`FoldedSource::folded_lone_cr`), the author's own bytes are parsed first: their parse
/// error is this one (exactly what `parse` reports for them), and an in-tag `//` comment
/// holding a lone `<CR>` is refused ([`Error::refusal`], at the `<CR>` but no syntax
/// error — the document is valid Svelte). A `<CR><LF>` is one line break in both readings,
/// and a document the fold rewrote no lone `<CR>` in pays nothing.
pub fn parse_folded(folded: &tsv_lang::printing::FoldedSource<'_>) -> Result<ParsedSvelte> {
    parsed(|stores| parse_folded_into(folded, stores))
}

/// [`parse_folded`] into a caller's `stores`.
pub fn parse_folded_into(
    folded: &tsv_lang::printing::FoldedSource<'_>,
    stores: &mut SvelteStores,
) -> Result<Root> {
    if folded.folded_lone_cr() {
        refuse_lone_cr_in_tag_line_comment(folded.original())?;
    }
    tsv_ts::__private::parse_for_format(
        stores,
        |stores| &mut stores.ts,
        |stores| folded.parse_with(|text| parse_into(text, stores)),
    )
}

/// A warm parse's tree as a reading entry point takes it, read through `stores`.
#[inline]
pub fn parsed_ref<'a>(root: &'a Root, stores: &'a SvelteStores) -> ParsedSvelteRef<'a> {
    ParsedSvelteRef {
        root,
        view: stores.view(),
    }
}

/// Run `f` over the document's template view and its TypeScript half, held apart, so a host
/// can read the template (the own and CSS halves) while it writes TypeScript rows of its own
/// (`tsv_ts::__private`'s write surface) and keep the template's references across its
/// pushes. The TypeScript half is moved out of `stores` for the call and moved back after it
/// on every exit — a value `f` returns, an `Err` it carries, a panic it unwinds with (resumed
/// once the half is back).
///
/// For the call, an empty `AstStores` stands in for the half the view would read, so a read
/// of the TypeScript half through the view inside `f` (`view.ts().expr(id)` of a template
/// expression's id) misses loudly, in the stores' shared cold path, and never reads a wrong
/// row: read the TypeScript rows through the `&mut AstStores` `f` is handed
/// (`stores.view()`). The ids `f` mints there are the document's, read through `stores`'
/// view once the call returns, and like every id of the document they die with its stores.
///
/// Unlike `tsv_ts`'s parked-stores entry points, where a panic leaves the slot empty, a panic
/// here still puts the half back — with whatever frames `f` left open, so the next parse into
/// these stores asserts in a debug build until they are reset (parking resets them). `f` may
/// also replace the half whole (`*ts = AstStores::new()`), which drops every TypeScript id the
/// document's parse minted.
pub fn with_ts_stores<R>(
    stores: &mut SvelteStores,
    f: impl FnOnce(SvelteView<'_>, &mut AstStores) -> R,
) -> R {
    let mut ts = std::mem::replace(&mut stores.ts, Box::new(AstStores::new()));
    // the closure borrows the view and the half apart, so neither borrow outlives the call
    let result =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(stores.view(), &mut ts)));
    stores.ts = ts;
    match result {
        Ok(value) => value,
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

/// A one-shot parse: `parse` over fresh stores, bundled with the tree it built.
fn parsed(parse: impl FnOnce(&mut SvelteStores) -> Result<Root>) -> Result<ParsedSvelte> {
    let mut stores = SvelteStores::new();
    let root = parse(&mut stores)?;
    Ok(ParsedSvelte { root, stores })
}

/// [`format_ast_in`] over a document the caller folded ahead of the parse
/// (`tsv_lang::printing::normalize_carriage_returns`) — the format entry points that fold
/// (the CLI, the bindings, [`format()`]). Identical output; the document's line verdict
/// comes from the fold's own pass instead of a second walk of the source.
pub fn format_folded_in<'a>(
    parsed: impl Into<ParsedSvelteRef<'a>>,
    folded: &tsv_lang::printing::FoldedSource<'_>,
    arena: &tsv_lang::doc::arena::DocArena,
) -> String {
    printer::format_svelte_folded_in(parsed.into(), folded, arena)
}

/// Format a Svelte AST back to source code — the hidden, AST-taking primitive beneath [`format()`], which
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
/// * `parsed` - The parsed document (a `&ParsedSvelte`, or a `ParsedSvelteRef` from a warm parse)
/// * `source` - The original source code (for blank line preservation and escape sequences)
///
/// # Returns
///
/// The formatted Svelte source code as a String
///
/// # Example
///
/// ```
/// # fn main() -> tsv_svelte::Result<()> {
/// let source = "<div>Hello</div>";
/// let ast = tsv_svelte::__private::parse(source)?;
/// let formatted = tsv_svelte::__private::format_ast(&ast, source);
/// # Ok(())
/// # }
/// ```
pub fn format_ast<'a>(parsed: impl Into<ParsedSvelteRef<'a>>, source: &str) -> String {
    printer::format_svelte(parsed.into(), source)
}

/// Format into a caller-provided doc arena.
///
/// The same precondition on `source` as [`fn@format_ast`]: no carriage return.
///
/// Identical output to [`fn@format_ast`], but the doc IR is built into `arena` instead
/// of a freshly allocated one, so a driver that formats many files can reuse one
/// arena across them (`arena.reset()` between files retains the buffers). Nothing
/// borrowed from `arena` escapes — the result is an owned `String`. Embedded
/// `<style>` blocks share this same arena (the CSS renders to its own string but
/// builds its doc nodes into the host arena, not a second per-block one).
pub fn format_ast_in<'a>(
    parsed: impl Into<ParsedSvelteRef<'a>>,
    source: &str,
    arena: &tsv_lang::doc::arena::DocArena,
) -> String {
    printer::format_svelte_in(parsed.into(), source, arena)
}

/// Parse Svelte source code into an internal AST
///
/// # Arguments
///
/// * `source` - The Svelte component source code to parse
///
/// The whole tree — the template's lists and strings, the embedded TS `<script>`/`{expr}`
/// ASTs and the top-level `<style>`'s stylesheet — lives in the returned stores.
///
/// # Returns
///
/// * `Ok(ParsedSvelte)` - The parsed AST and its stores
/// * `Err(Error)` - If parsing fails
///
/// # Example
///
/// ```
/// # fn main() -> tsv_svelte::Result<()> {
/// let ast = tsv_svelte::__private::parse("<div>Hello</div>")?;
/// # Ok(())
/// # }
/// ```
pub fn parse(source: &str) -> Result<ParsedSvelte> {
    parsed(|stores| parse_into(source, stores))
}

/// [`parse`] into a caller's `stores`, for a warm path that keeps them across documents.
pub fn parse_into(source: &str, stores: &mut SvelteStores) -> Result<Root> {
    parse_in_dialect_into(source, None, stores)
}

/// [`parse`] of a document whose language is settled: a respelling of one already parsed, which
/// the language of the original is handed on to rather than read off its new text.
pub(crate) fn parse_in_dialect(source: &str, dialect: Dialect) -> Result<ParsedSvelte> {
    parsed(|stores| parse_in_dialect_into(source, Some(dialect), stores))
}

/// Parse `source` in `dialect`, or in the one it names where there is none to hand on.
fn parse_in_dialect_into(
    source: &str,
    dialect: Option<Dialect>,
    stores: &mut SvelteStores,
) -> Result<Root> {
    Error::ensure_source_fits(source)?;
    let language = dialect.map_or_else(|| DocumentLanguage::of(source), DocumentLanguage::settled);
    parser::parse_svelte(source, language, stores)
        .map_err(|e| e.with_context(source, WIRE_COORDINATES))
}

/// [`crate::parse_imports`] into a caller's `stores`, for a warm path that keeps them across
/// documents.
///
/// # Errors
///
/// As [`crate::parse_imports`].
pub fn parse_imports_into(source: &str, stores: &mut SvelteStores) -> Result<Imports> {
    let root = parse_into(source, stores)?;
    let mut scripts = [root.instance.as_ref(), root.module.as_ref()];
    scripts.sort_by_key(|script| script.map(|script| script.span.start));
    let programs: smallvec::SmallVec<[&tsv_ts::ast::Program; 2]> = scripts
        .into_iter()
        .flatten()
        .map(|script| &script.content)
        .collect();
    Ok(tsv_ts::__private::collect_imports(
        &programs,
        stores.view().ts(),
        source,
    ))
}

/// Convert internal AST to compact JSON wire bytes with character-based positions
///
/// The span-only wire every binding ships, and `tsv parse`'s default: the Svelte parser's
/// JSON shape with every line/column object dropped — every `loc` and the `name_loc` on
/// elements/attributes/directives — keeping only `start`/`end` offsets. All are derivable
/// from those offsets plus the source, so a consumer that has the source loses nothing (a
/// name's exact span is reconstructed from its node's offsets plus the source); nothing
/// queries the line table. Mirrors acorn's `locations: false`.
///
/// The **sole emission path** for its wire: emits the wire JSON directly during a
/// single walk of the *internal* Svelte AST — no typed public tree, no intermediate
/// `Value` for the output. A **writer-mode conversion** (`ast/convert/write.rs`) fuses
/// byte→UTF-16 offset translation into the walk: the whole document — the
/// Svelte spine (elements, blocks, tags, directives, attributes), embedded template
/// expressions and `<script>` content via `tsv_ts`'s embedded writers, `<style>`
/// children via `tsv_css`'s `write_css_children` — emits final char-space positions
/// directly (`start`, `end`). Comment-bearing islands (template expressions
/// with comments, comment-carrying `<script>`s) run acorn's attach **online** off this
/// same emit's node opens and closes (`ast/convert/comment_attachment.rs` declares each
/// island's window), so each node emits its own `leadingComments` / `trailingComments` at
/// its close — no second pass and no per-node map. The bytes are valid UTF-8 by
/// construction (every emitted byte is a source slice or ASCII fragment), and
/// byte-oriented consumers skip the O(output) validation a `String` requires.
///
/// # Example
///
/// ```
/// # fn main() -> tsv_svelte::Result<()> {
/// let source = "<div>Hello</div>";
/// let ast = tsv_svelte::__private::parse(source)?;
/// let wire = tsv_svelte::__private::convert_ast_json_bytes(&ast, source);
/// # Ok(())
/// # }
/// ```
#[cfg(feature = "json")]
pub fn convert_ast_json_bytes<'a>(parsed: impl Into<ParsedSvelteRef<'a>>, source: &str) -> Vec<u8> {
    ast::convert::write_root_bytes(parsed.into(), source, tsv_lang::Wire::Span)
}

/// The span-only wire's TAPE (`docs/tape_format.md`), written directly into `sink` by the
/// wire writer's tape copy — the same walk as [`convert_ast_json_bytes`], every embedded
/// `<script>`, template expression and `<style>` written by `tsv_ts`'s and `tsv_css`'s tape
/// copies into the one document, its strings true-offset refs into the source less a leading
/// byte-order mark. Finish it with `sink.finish_words()` / `sink.finish_bytes()`, which refuse a
/// tape the writer left inconsistent.
#[cfg(feature = "_tape")]
pub fn write_tape<'a>(
    parsed: impl Into<ParsedSvelteRef<'a>>,
    source: &str,
    sink: &mut tsv_lang::tape::TapeSink,
) {
    ast::convert::write_root_tape(parsed.into(), source, sink);
}

/// The `convert_ast_json_bytes` wire plus a `loc` on every object carrying `start`/`end`
/// (a superset of Svelte's, which gives `loc` to acorn-parsed nodes only) and the
/// `name_loc` on elements/attributes/directives — line (1-based) and column (0-based,
/// UTF-16 code units) under `\n` alone, the one line rule for a Svelte document and
/// everything embedded in it. `tsv parse --locations` writes it.
#[cfg(feature = "locations")]
pub fn convert_ast_json_bytes_with_locations<'a>(
    parsed: impl Into<ParsedSvelteRef<'a>>,
    source: &str,
) -> Vec<u8> {
    ast::convert::write_root_bytes(parsed.into(), source, tsv_lang::Wire::Loc)
}

/// The `String` form of `convert_ast_json_bytes` for `&str` boundaries (`parse_to_json`):
/// same wire bytes plus one UTF-8 validation of the output. Byte-oriented consumers should
/// prefer the bytes variant.
///
/// There is no `_with_locations` `String` twin: `parse_to_json_with` validates the
/// loc-bearing bytes itself.
#[cfg(feature = "json")]
#[expect(clippy::expect_used)]
pub fn convert_ast_json_string<'a>(parsed: impl Into<ParsedSvelteRef<'a>>, source: &str) -> String {
    String::from_utf8(convert_ast_json_bytes(parsed, source))
        .expect("writer emits valid UTF-8 (source slices + ASCII fragments)")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{ExpressionTag, FragmentNode};

    /// The document's top-level expression tag: `{x}` of `{x}`.
    fn first_tag(parsed: &ParsedSvelte) -> ExpressionTag {
        let nodes = parsed.view().nodes(parsed.root.fragment.nodes);
        match nodes.first() {
            Some(FragmentNode::ExpressionTag(tag)) => *tag,
            _ => panic!("the document opens with an expression tag"),
        }
    }

    /// The address of the TypeScript half's box: the half `with_ts_stores` must put back.
    fn half_address(stores: &SvelteStores) -> usize {
        (&raw const *stores.ts).addr()
    }

    /// An `Ok` exit puts the half back, and a row minted inside reads through the document's
    /// view afterwards, beside the parse's own.
    #[test]
    fn with_ts_stores_puts_the_half_back_after_ok() {
        let mut parsed = parse("{alpha}").expect("parses");
        let tag = first_tag(&parsed);
        let before = half_address(&parsed.stores);
        let minted = with_ts_stores(&mut parsed.stores, |view, ts| {
            // the template half reads through the view while the TypeScript half is written
            assert_eq!(view.nodes(parsed.root.fragment.nodes).len(), 1);
            let row = *ts.view().expr(tag.expression);
            tsv_ts::__private::push(ts, row)
        });
        assert_eq!(half_address(&parsed.stores), before);
        let ts = parsed.stores.view().ts();
        assert_eq!(ts.expr(minted).span, ts.expr(tag.expression).span);
        assert_ne!(minted, tag.expression);
    }

    /// An `Err` the closure returns puts the half back too, with the rows minted before it.
    #[test]
    fn with_ts_stores_puts_the_half_back_after_err() {
        let mut parsed = parse("{alpha}").expect("parses");
        let tag = first_tag(&parsed);
        let before = half_address(&parsed.stores);
        let mut minted = None;
        let result: std::result::Result<(), &str> = with_ts_stores(&mut parsed.stores, |_, ts| {
            let row = *ts.view().expr(tag.expression);
            minted = Some(tsv_ts::__private::push(ts, row));
            Err("stopped")?;
            Ok(())
        });
        assert_eq!(result, Err("stopped"));
        assert_eq!(half_address(&parsed.stores), before);
        let minted = minted.expect("minted before the error");
        let ts = parsed.stores.view().ts();
        assert_eq!(ts.expr(minted).span, ts.expr(tag.expression).span);
    }

    /// A panic inside the closure unwinds through, and the half is back once it is caught.
    #[test]
    fn with_ts_stores_puts_the_half_back_after_a_panic() {
        let mut parsed = parse("{alpha}").expect("parses");
        let tag = first_tag(&parsed);
        let before = half_address(&parsed.stores);
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_ts_stores(&mut parsed.stores, |_, _| panic!("boom"));
        }));
        assert!(unwound.is_err());
        assert_eq!(half_address(&parsed.stores), before);
        let _ = parsed.stores.view().ts().expr(tag.expression);
    }

    /// A read of the TypeScript half through the view inside the closure misses loudly: the
    /// stand-in holds no row.
    #[test]
    #[should_panic(expected = "store ")]
    fn a_read_of_the_half_through_the_view_inside_misses() {
        let mut parsed = parse("{alpha}").expect("parses");
        let tag = first_tag(&parsed);
        with_ts_stores(&mut parsed.stores, |view, _| {
            let _ = view.ts().expr(tag.expression);
        });
    }
}
