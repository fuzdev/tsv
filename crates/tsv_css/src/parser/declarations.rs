use super::CssParser;
use super::decl_scan::{DeclarationHead, ScannedDeclaration};
use crate::ast::*;
use crate::lexer::{TokenKind, read_ident_continuation};
use tsv_lang::store::flush_run;
use tsv_lang::{Error, Span};

/// Check if we're looking at the start of a nested rule (selector) rather than a declaration.
///
/// Nested rules can start with:
/// - `&` (nesting selector)
/// - `.` (class selector)
/// - `#` (ID selector)
/// - `*` (universal selector)
/// - `:` (pseudo-class/element)
/// - `[` (attribute selector)
/// - `>`, `+`, `~`, `||` (leading combinator - CSS Nesting relative selectors)
/// - Identifier (type selector - but could also be a property name)
///
/// For identifiers, we need to look ahead: if next non-whitespace/comment token is `:`, it's a declaration.
/// Custom-property identifiers (`--*`) are always declarations and bypass the lookahead.
pub(crate) fn is_nested_rule_start(parser: &CssParser<'_>) -> Result<bool, Error> {
    match parser.current_kind() {
        // Unambiguous selector start tokens
        TokenKind::Ampersand
        | TokenKind::Dot
        | TokenKind::Hash
        | TokenKind::Asterisk
        | TokenKind::Colon
        | TokenKind::LeftBracket
        // Keyframe selector stop (`0%`, `50%`): a `<percentage>`-led block child is
        // always a keyframe rule, never a declaration (a property name is an
        // identifier or `--custom`), so it starts a rule wherever this is consulted.
        | TokenKind::Percentage
        // Leading combinators (CSS Nesting relative selectors: `> .child {}`, `+ .sibling {}`,
        // the column combinator's `|| td {}`)
        | TokenKind::GreaterThan
        | TokenKind::Plus
        | TokenKind::Tilde
        | TokenKind::ColumnCombinator => Ok(true),

        // Ambiguous: identifier could be type selector (nested rule) or property name (declaration)
        // Look ahead to check if next non-whitespace/comment token is `:` (declaration) or not (nested rule)
        TokenKind::Identifier => {
            // CSS Custom Properties (`--foo`) are always declarations. CSS Variables
            // Module Level 1 §2.1 defines their value as `<declaration-value>`, which
            // permits any token sequence with balanced `()` / `[]` / `{}` — including
            // a top-level `{...}` block. Without this short-circuit, `--foo: { ... }`
            // would misclassify as a type-selector + pseudo-class.
            if parser.current_identifier_is_custom_property() {
                return Ok(false);
            }
            // Look ahead past whitespace and comments: a `:` there may still be a declaration
            // (`color: red`) or a nested rule with a pseudo-class (`span:hover { }`), told apart
            // by a deeper scan; anything else (`div {`, `a.b`, `a#b`, `a[b]`) opens a rule.
            super::decl_scan::identifier_child_is_rule(parser)
        }

        _ => Ok(false),
    }
}

/// The scratch list a parsed rule is pushed onto: [`parse_rule`] pushes its own row, so the
/// rule is built in place rather than returned by value and copied into the list.
#[derive(Clone, Copy)]
pub(crate) enum RuleSink {
    /// The stylesheet's top-level `node_scratch`.
    Node,
    /// A block's `block_child_scratch`.
    Child,
}

/// Parse a CSS rule: `selector { property: value; }`, and push it onto `sink`'s list.
///
/// When `nested` is true, the selector list allows leading combinators (CSS Nesting relative selectors).
/// For example: `> .child {}`, `+ .sibling {}`, `~ .general {}`
pub(crate) fn parse_rule(
    parser: &mut CssParser<'_>,
    nested: bool,
    sink: RuleSink,
) -> Result<(), Error> {
    // two wire levels: the `Rule` and its `Block` (the depth limit's count)
    parser.nested(2, |p| parse_rule_body(p, nested, sink))
}

/// [`parse_rule`] inside its depth levels.
fn parse_rule_body(parser: &mut CssParser<'_>, nested: bool, sink: RuleSink) -> Result<(), Error> {
    // Ahead of the capture: this offset becomes the rule's AND its prelude's `start`, both
    // of which sit past a boundary whitespace run in `parseCss` (see
    // `skip_boundary_whitespace`). Two of the three callers reach here having already
    // stepped one — the stylesheet body and a style rule's block, through
    // `skip_html_comment_markers` — but an at-rule block's `parse_block_child` asks
    // `is_nested_rule_start` first and arrives with the run still standing, so this is a
    // load-bearing skip and not only a guard on the span capture. The selector list skips
    // again on its own: the two captures are separate and neither derivable from the other.
    parser.skip_boundary_whitespace()?;
    let start = parser.span_pos(parser.current_start());

    // Nested rules use relative selectors (can start with combinators like `> .child`)
    // Top-level rules use complex selectors (cannot start with combinators)
    let selector = if nested {
        super::selectors::parse_relative_selector_list(parser)?
    } else {
        super::selectors::parse_complex_selector_list(parser)?
    };

    // Capture any comments after selector (before {)
    let mark = parser.stores.runs.block_child_scratch.mark();
    parser.skip_whitespace()?;
    while matches!(parser.current_kind(), TokenKind::Comment) {
        let comment = parser.parse_block_comment()?;
        parser
            .stores
            .runs
            .block_child_scratch
            .push(CssBlockChild::Comment(comment));
        parser.skip_whitespace()?;
    }

    // Expect { and capture its start
    let block_start = parser.span_pos(parser.current_start());
    // A `//` after the prelude (`a // c⏎{`) is named where it stands.
    parser
        .expect(TokenKind::LeftBrace)
        .map_err(|e| parser.or_line_comment(e))?;
    parser.skip_whitespace()?;

    // Parse declarations, comments, and nested rules
    while !parser.check(TokenKind::RightBrace) && !parser.check(TokenKind::Eof) {
        // `read_block` boundary: discard legacy `<!-- ... -->` markers between items
        // (matches parseCss's `allow_comment_or_whitespace`); a marker may sit right
        // before the closing `}`, so re-check the terminators after skipping.
        parser.skip_html_comment_markers()?;
        if parser.check(TokenKind::RightBrace) || parser.check(TokenKind::Eof) {
            break;
        }

        if matches!(parser.current_kind(), TokenKind::Comment) {
            let comment = parser.parse_block_comment()?;
            parser
                .stores
                .runs
                .block_child_scratch
                .push(CssBlockChild::Comment(comment));
            continue;
        }

        // Check for nested at-rule (CSS Nesting Module)
        if parser.check(TokenKind::AtSign) {
            // Parse nested at-rule (e.g., @media inside a rule)
            // Pass true for nested_in_rule since we're inside a regular rule's declaration block
            let nested_atrule = super::atrules::parse_atrule(parser, true)?;
            parser
                .stores
                .runs
                .block_child_scratch
                .push(CssBlockChild::Atrule(nested_atrule));
            parser.skip_whitespace()?;
            continue;
        }

        // Check if we're looking at a nested rule (CSS Nesting Module)
        if is_nested_rule_start(parser)? {
            // Parse nested rule recursively (nested rules allow leading combinators)
            parse_rule(parser, true, RuleSink::Child)?;
            parser.skip_whitespace()?;
            continue;
        }

        // Otherwise, parse as declaration
        if parser.check(TokenKind::Identifier) {
            parse_declaration(parser)?;
        } else if parser.check(TokenKind::Semicolon) {
            // An empty declaration: a block's contents discard a `;` (css-syntax-3).
            parser.advance()?;
        } else {
            // A stray, rejected at the token: read past, it would leave what follows to parse
            // as a declaration (`/ color: red;` the live `color: red`, `%top: 1px` the live
            // `top: 1px`), which a browser drops whole. A `//` is named as the comment it is.
            return Err(parser.or_line_comment(parser.error_unexpected("token in rule block")));
        }
        parser.skip_whitespace()?;
    }

    // Expect } and capture its end position
    if !parser.check(TokenKind::RightBrace) {
        return Err(parser.error_expected("'}'"));
    }
    let block_end = parser.span_pos(parser.current_end());
    parser.advance()?; // consume }

    let declarations = flush_run(
        &mut parser.stores.runs.block_child_scratch,
        &mut parser.stores.runs.block_children,
        mark,
    );
    let rule = CssRule {
        selector,
        block_span: Span {
            start: block_start,
            end: block_end,
        },
        declarations,
        span: Span {
            start,
            end: block_end,
        },
    };
    match sink {
        RuleSink::Node => parser.stores.runs.node_scratch.push(CssNode::Rule(rule)),
        RuleSink::Child => parser
            .stores
            .runs
            .block_child_scratch
            .push(CssBlockChild::Rule(rule)),
    }
    Ok(())
}

/// The declaration head as a token walk: from the property identifier across the
/// property→colon gap, the `:` and the whitespace after it, to the value's first token.
///
/// The reference `decl_scan`'s byte head reproduces, and the path a declaration takes when
/// that byte head declines. Leaves the parser on the value's first token, which
/// `parse_declaration` then re-seats past (the value is scanned, never tokenized), so
/// nothing lexed here survives except the head's three facts.
///
/// `property_end` is where the property name ends: the identifier token's own end, or past
/// it for a wildcard custom-property name ([`extend_wildcard_name`]), whose `*` runs the
/// lexer tokenizes apart.
fn lex_declaration_head(
    parser: &mut CssParser<'_>,
    property_end: usize,
) -> Result<DeclarationHead, Error> {
    parser.advance_from(property_end)?;

    // The property→colon gap is an `allow_whitespace()` juncture: `read_declaration` ends
    // the property at the first JS-`\s` code point (`read_until(/[\s:]/)`) and skips to the
    // colon, so a boundary run standing here (`color <NBSP>: red`) is the gap's, not a name.
    let gap_comment = parser.skip_boundary_whitespace_and_comments()?;

    // The parser sits on the colon here — whitespace and comments already skipped — and
    // `expect` below guarantees it is one.
    let colon = parser.current_start();
    parser.expect(TokenKind::Colon)?;
    // Only skip whitespace, NOT comments - comments in values need to be preserved
    parser.skip_whitespace()?;
    // A vertical tab in that run is whitespace to the lexer and the value's own first byte.
    let (gap, token) = (colon + 1, parser.current_start());
    let value_start = parser.source().as_bytes()[gap..token]
        .iter()
        .position(|&b| b == b'\x0b')
        .map_or(token, |tab| gap + tab);

    Ok(DeclarationHead {
        colon,
        gap_comment,
        value_start,
    })
}

/// Extend a custom property's name over the `*` glued into it — Tailwind v4's theme
/// namespace wildcard (`--color-*: initial`, `--*: initial`, `--text-*--line-height`).
///
/// A deliberate carve-out from the spec, which gives a custom property a `<dashed-ident>`
/// name: `*` is a `<delim-token>`, never an ident code point, so the lexer ends the
/// identifier at it. `parseCss` reads a property as everything up to whitespace or a `:`
/// and accepts these; tsv accepts exactly the custom-property name whose code points are
/// an ident sequence's plus `*` — after the identifier token `head`, which ends at
/// `head_end` on a `*`, every glued run of `*` and of ident-sequence continuation
/// ([`read_ident_continuation`]). Anything else past the name is left where it was: a plain
/// property's `*` (`*zoom`, `a*b`) and other punctuation in a custom name (`--a.b`) still
/// fail at the colon.
///
/// Returns the whole name — decoded, as every property is in the internal AST (the wire
/// re-slices the raw source) — and where it ends. The caller pushes the name into the pool
/// once `head`'s borrow of the parser has ended. Cold: the caller asks the `*` byte inline,
/// so this frame's `String`s stay out of `parse_declaration`'s.
#[cold]
#[inline(never)]
fn extend_wildcard_name(
    parser: &CssParser<'_>,
    head: &str,
    head_end: usize,
) -> Result<(String, usize), Error> {
    let source = parser.source();
    let mut name = String::from(head);
    let mut pos = head_end;
    loop {
        if source.as_bytes().get(pos) == Some(&b'*') {
            name.push('*');
            pos += 1;
        } else if let Some((end, decoded)) = read_ident_continuation(source, pos)? {
            name.push_str(decoded.as_deref().unwrap_or_else(|| &source[pos..end]));
            pos = end;
        } else {
            break;
        }
    }
    Ok((name, pos))
}

/// The debug oracle for a head settled from the bytes: the token head must reach the same
/// colon, gap-comment answer and value start. It moves the parser, which the terminator
/// seat that follows every head undoes.
#[cfg(debug_assertions)]
fn assert_token_head_agrees(
    parser: &mut CssParser<'_>,
    property_end: usize,
    head: DeclarationHead,
) {
    let lexed = lex_declaration_head(parser, property_end);
    assert!(
        lexed.as_ref().is_ok_and(|lexed| *lexed == head),
        "byte-scanned declaration head disagreed with the token head at {property_end}: \
         scanned {head:?}, lexed {lexed:?}"
    );
}

/// Parse a CSS declaration: `property: value;`, and push it onto the block's
/// `block_child_scratch` — built in place rather than returned by value and copied there.
pub(crate) fn parse_declaration(parser: &mut CssParser<'_>) -> Result<(), Error> {
    let start = parser.base_offset() + parser.current_start();

    // Parse property
    if !parser.check(TokenKind::Identifier) {
        return Err(parser.error_expected_at("property name", start));
    }
    // Internal AST: use decoded value (spec-compliant)
    // Svelte quirk (raw value) will be applied in conversion layer
    let is_custom_property = parser.current_identifier_is_custom_property();
    let (property, property_end) = if is_custom_property
        && parser.source().as_bytes().get(parser.current_end()) == Some(&b'*')
    {
        let (name, end) =
            extend_wildcard_name(parser, parser.current_identifier(), parser.current_end())?;
        (PropertyName::Pooled(parser.stores.text.push(&name)), end)
    } else {
        let property = match parser.current_decoded {
            Some(decoded) => PropertyName::Pooled(decoded),
            None => {
                // `Verbatim` reads the name at the declaration's span start: the property
                // token must open the span, which a reordering above would break
                debug_assert_eq!(parser.base_offset() + parser.current_start(), start);
                PropertyName::Verbatim {
                    len: (parser.current_end() - parser.current_start()) as u32,
                }
            }
        };
        (property, parser.current_end())
    };

    // Locate the value and scan it to its terminator (`;` / `}` at depth zero, or EOF),
    // collecting the few facts the declaration node needs: where its span ends, whether it
    // holds a comment, whether it is empty, and where a trailing `!important` sits. The scan
    // walks bytes rather than tokens — a value's text is re-parsed from source below
    // (`parse_value_from_source_into`) anyway, so tokenizing it here only to find a `;` was
    // paying the lexer twice for the same bytes. See `decl_scan`.
    //
    // For a non-custom declaration the rule/declaration disambiguation already walked this
    // head and value (to decide it was a declaration, not a nested rule) and stashed what it
    // found, so take that rather than lex the head and walk the value a second time. The
    // stash is absent for a custom property (which bypasses the disambiguation) or when the
    // byte scan declined; then locate the head (from the bytes where they settle it) and scan
    // now.
    let ScannedDeclaration {
        head,
        facts,
        class: value_class,
    } = match parser.take_declaration(property_end) {
        Some(scanned) => {
            #[cfg(debug_assertions)]
            {
                // The stashed head must be the token head's, and the stashed facts a fresh
                // scan's at that value start — proving the disambiguation located the colon
                // and the value identically to the parser's own positioning. The separator
                // class rides the same comparison, so the fused walk and the plain one are
                // held to one answer.
                assert_token_head_agrees(parser, property_end, scanned.head);
                let value_start = scanned.head.value_start;
                let fresh = super::decl_scan::scan_value(parser, value_start);
                assert!(
                    fresh.as_ref().is_ok_and(
                        |(facts, class)| *facts == scanned.facts && *class == scanned.class
                    ),
                    "reused value facts disagreed with a fresh scan at {value_start}: \
                     reused {scanned:?}, fresh {fresh:?}"
                );
            }
            scanned
        }
        None => {
            let byte_head = super::decl_scan::scan_declaration_head_bytes(
                parser.source().as_bytes(),
                property_end,
            );
            let head = match byte_head {
                Some(head) => head,
                None => lex_declaration_head(parser, property_end)?,
            };
            let (facts, class) = super::decl_scan::scan_value(parser, head.value_start)?;
            // A head located from the bytes is held to the token head once the value has
            // scanned, not before: the token head lexes the value's first token, and a value
            // that token fails in is the value scan's error to raise — at the same position.
            #[cfg(debug_assertions)]
            if byte_head.is_some() {
                assert_token_head_agrees(parser, property_end, head);
            }
            ScannedDeclaration { head, facts, class }
        }
    };
    let value_start_raw = head.value_start;
    let property_gap_comment = head.gap_comment;
    // The real `property : value` colon offset (host coordinates, like the declaration
    // span), so the writer splits property/value without a re-scan.
    let colon_offset = parser.span_pos(head.colon);

    // Land on the terminator the scan found — the lexer never tokenized the value, and it
    // does not tokenize the terminator either: the scan stopped *on* it, so it knows which
    // token it is.
    parser.seat_at_terminator(facts.terminator, facts.terminator_kind);

    let has_value_comment = facts.has_comment;
    let important_end = facts.important_end.map(|end| parser.span_pos(end));

    // Allow empty value if we have comments (e.g., `color: /* comment */;`)
    // Svelte treats the comment as the value in this case.
    // Also allow an empty custom-property value (`--a:;`): css-variables-1 makes the
    // value optional (`<declaration-value>?`), and css-syntax-3 trims leading/trailing
    // whitespace, so the value is empty regardless of spacing. The empty value parses to
    // an empty identifier and prints as a single space (`--a: ;`), the form
    // css-variables-1 mandates for serialization. An empty value carrying `!important`
    // (`a: !important;`) parses too: `parseCss` accepts it, its wire value being the
    // `!important` text alone, and the value holds the same empty identifier as the custom
    // one. A bare empty non-custom value (`a:;`, `a: ;`) stays an error, as `parseCss`'s
    // "Declaration cannot be empty".
    if facts.is_empty && !has_value_comment && !is_custom_property && important_end.is_none() {
        return Err(parser.error_msg_at("Empty CSS value", start));
    }

    // Create span for the value (from first token to last token, excluding comments)
    let value_span = Span {
        start: parser.span_pos(value_start_raw),
        end: parser.span_pos(facts.value_end),
    };

    // Parse the value directly from source for accurate span tracking
    // Use parse_value_from_source_into instead of parse_value_string to avoid
    // span drift from whitespace differences between source and reconstructed tokens
    //
    // The scan's offsets are already source-relative; the span above is the
    // `base_offset`-shifted (host) form of the same range.
    let base = parser.base_offset() as u32;
    let source_relative_span = Span {
        start: value_start_raw as u32,
        end: facts.value_end as u32,
    };

    // Written in place rather than returned: `parse_value_from_source_into` names the
    // store-forwarding stall a returned value cost here.
    let mut value = CssValue::Identifier {
        span: Span::new(0, 0),
    };
    super::value::parse_value_from_source_into(
        parser.source(),
        source_relative_span,
        base,
        value_class,
        facts.group_closes_value,
        // A custom property's value has rules of its own (a top-level `:` is a value
        // operator, a leading `,` keeps the value raw), and this is where the `--` is known.
        // Prettier's parser throws on a plain property's `:` (`a { b: c:d }`), so there is no
        // oracle for splitting one; css-syntax-3 admits whatever the text holds there.
        is_custom_property,
        // the value parser's own recursion, a level a function, counted as it parses
        parser.nesting_room(),
        parser.stores,
        &mut value,
    )
    .map_err(|open| parser.too_deep(open as usize))?;

    // Optionally consume semicolon (but don't include it in the declaration span)
    if parser.check(TokenKind::Semicolon) {
        parser.advance()?;
    }

    // Declaration ends after the value, NOT including the semicolon
    let decl_span = Span {
        start: start as u32,
        end: value_span.end,
    };

    // A block comment anywhere in the declaration extent (property→colon gap or the
    // value/`!important`/trailing region, tracked by `has_value_comment`) routes the
    // writer to the comment-aware split/strip; false takes its zero-scan fast path.
    let has_block_comment = property_gap_comment || has_value_comment;

    // Span covers the entire declaration (property + value, not including semicolon)
    // The source value will be extracted on-demand during conversion using this span
    parser
        .stores
        .runs
        .block_child_scratch
        .push(CssBlockChild::Declaration(CssDeclaration {
            property,
            value,
            important_end,
            span: decl_span,
            colon_offset,
            has_block_comment,
        }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The block children of the one rule `source` holds, and the view they are read
    /// through.
    fn rule_children<'a>(
        source: &str,
        stores: &'a mut CssStores,
    ) -> Result<(&'a [CssBlockChild], CssView<'a>), Error> {
        let sheet = super::super::parse_css(source, 0, 0, stores)?;
        let view = stores.view();
        match view.nodes(sheet.nodes) {
            [CssNode::Rule(rule)] => Ok((view.block_children(rule.declarations), view)),
            nodes => panic!("{source:?}: expected one rule, got {} nodes", nodes.len()),
        }
    }

    /// A custom property's name takes the `*` glued into it (Tailwind v4's namespace
    /// wildcard), decoded like every other property name.
    #[test]
    fn wildcard_custom_property_names_parse() {
        let cases = [
            ("--*: initial", "--*"),
            ("--a-*: initial", "--a-*"),
            ("--a-*-b: red", "--a-*-b"),
            ("--a*: red", "--a*"),
            ("--a-**: red", "--a-**"),
            ("--*-a: red", "--*-a"),
            ("--A-*: red", "--A-*"),
            ("--a-*1: red", "--a-*1"),
            ("--text-*--line-height: initial", "--text-*--line-height"),
            ("--a-* : red", "--a-*"),
            ("--a-*/* c */: red", "--a-*"),
            ("--a-*:;", "--a-*"),
            ("--a-*: red !important", "--a-*"),
            ("--a\\41-*: red", "--aA-*"),
            ("--a-*\\41: red", "--a-*A"),
            ("--a-*-\\41 b: red", "--a-*-Ab"),
        ];
        for (decl, property) in cases {
            let source = format!("div {{ {decl} }}");
            let mut stores = CssStores::new();
            let (children, view) = rule_children(&source, &mut stores)
                .unwrap_or_else(|error| panic!("{source:?}: {error:?}"));
            match children {
                [CssBlockChild::Declaration(declaration)] => {
                    assert_eq!(
                        declaration.property_text(view, &source),
                        property,
                        "{source:?}"
                    );
                }
                _ => panic!("{source:?}: expected one declaration"),
            }
        }
    }

    /// The carve-out is the custom property's name alone: a plain property's `*` (`*zoom`,
    /// the IE star hack, or `a*b`) and other punctuation in a custom name still fail.
    #[test]
    fn non_wildcard_star_names_still_reject() {
        for decl in [
            "*zoom: 1",
            "a*b: x",
            "a-*: x",
            "--a.b: x",
            "--a+b: x",
            "--a/b: x",
            "--a,b: x",
            "--a- *: x",
            "--a-*.b: x",
            // `$` continues no identifier, so the extension leaves it at the colon
            // (`read_identifier` alone would open on it)
            "--a-*$b: x",
        ] {
            let source = format!("div {{ {decl} }}");
            assert!(
                rule_children(&source, &mut CssStores::new()).is_err(),
                "{source:?} parsed"
            );
        }
    }

    /// A `*` that opens a block child is still the universal selector of a nested rule.
    #[test]
    fn nested_universal_selectors_stay_rules() {
        for nested in [
            "* { color: red }",
            "*.a { color: red }",
            "*:hover { color: red }",
        ] {
            let source = format!("div {{ {nested} }}");
            let mut stores = CssStores::new();
            let (children, _) = rule_children(&source, &mut stores)
                .unwrap_or_else(|error| panic!("{source:?}: {error:?}"));
            assert!(
                matches!(children, [CssBlockChild::Rule(_)]),
                "{source:?}: expected a nested rule"
            );
        }
    }
}
