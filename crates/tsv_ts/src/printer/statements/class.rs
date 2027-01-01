// Class declaration printing for TypeScript

use super::Printer;
use crate::ast;
use crate::printer::class_common::ClassHeaderOptions;
use crate::printer::class_common::ClassTypeParamsGap;
use crate::printer::comments::ValueGap;
use crate::printer::expressions::assignment::{AssignmentLeft, RhsCommentInfo};
use crate::printer::{
    ContinuationValue, MemberAnchor, MemberBlankScan, MemberBody, MemberFloor, MemberSeam,
};
use smallvec::{SmallVec, smallvec};
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::after_operator::hang_after_operator;
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan::find_char_skipping_comments;

/// What a class field's value needs to know about its own position, resolved once by
/// [`Printer::property_value_facts`] and handed to both paths that print that value.
#[derive(Clone, Copy)]
struct PropertyValueFacts {
    /// The `=`→value head's freeze ([`Printer::value_head_frozen_span`]): the span to emit
    /// verbatim in place of the value's doc.
    frozen: Option<Span>,
    /// Whether the position supplies clarity parens ([`Printer::needs_parens`] at
    /// `ParenContext::DefaultValue`).
    position_parens: bool,
}

impl<'a> Printer<'a> {
    /// Build a Doc for a class declaration
    #[inline]
    pub(super) fn build_class_declaration_doc(&self, decl: &ast::ClassDeclaration) -> DocId {
        self.build_class_declaration_doc_inner(decl, true)
    }

    /// Build a Doc for a class declaration without decorators
    ///
    /// Used when exporting decorated classes where decorators are printed
    /// before the export keyword.
    #[inline]
    pub(in crate::printer) fn build_class_declaration_without_decorators_doc(
        &self,
        decl: &ast::ClassDeclaration,
    ) -> DocId {
        self.build_class_declaration_doc_inner(decl, false)
    }

    /// The source position where a class declaration's own doc begins: its first
    /// keyword (`declare` / `abstract` / `class`), located past any decorators.
    ///
    /// A caller that prints the decorators itself and then the *undecorated* class
    /// (the decorators-first `export default` path) needs this to bound its own
    /// keyword→value gap. Without it that gap has no end, so nothing scans it and a
    /// comment authored there is dropped.
    pub(in crate::printer) fn class_declaration_keyword_start(
        &self,
        decl: &ast::ClassDeclaration,
    ) -> u32 {
        let first_keyword = if decl.declare {
            "declare"
        } else if decl.r#abstract {
            "abstract"
        } else {
            "class"
        };
        self.find_keyword_after_decorators(
            self.view.opt_decorators(decl.decorators),
            first_keyword,
            decl.span.start,
        )
    }

    /// Core implementation for class declaration doc building
    ///
    /// # Arguments
    ///
    /// * `decl` - The class declaration to build a doc for
    /// * `include_decorators` - If true, decorators are included in the output.
    ///   Set to false when decorators are printed separately (e.g., before `export`).
    fn build_class_declaration_doc_inner(
        &self,
        decl: &ast::ClassDeclaration,
        include_decorators: bool,
    ) -> DocId {
        let super_class = self.view.opt_expr(decl.super_class);
        let d = self.d();

        // The first keyword after any decorators (declare/abstract/class) is where this
        // class's own text starts; the `class` keyword is located from it, since the span
        // may open earlier (at a decorator, ahead of a decorators-first `export default`).
        let keyword_start = self.class_declaration_keyword_start(decl);
        let search_end = decl.id.as_ref().map_or(decl.span.end, |id| id.span.start);
        // Found past any comments between the modifiers; the modifier loop below reuses it.
        let class_pos = self.find_keyword_in_range(keyword_start, search_end, "class");
        let class_keyword_start = class_pos.unwrap_or(keyword_start);

        // Compute heritage positions once (shared with the class-expression printer).
        let positions = self.class_heritage_positions(
            class_keyword_start,
            decl.id.as_ref(),
            decl.type_parameters.as_ref(),
            super_class,
            decl.super_type_parameters.as_ref(),
            self.view.heritages(decl.implements),
        );

        // Heritage layout (shared with the class-expression printer).
        let layout = self.class_header_layout(
            &positions,
            super_class,
            decl.super_type_parameters.as_ref(),
            self.view.heritages(decl.implements),
        );

        let mut parts = smallvec![];

        // Decorators, each on its own line.
        if include_decorators
            && let Some(dec_doc) =
                self.build_decorators_doc(self.view.opt_decorators(decl.decorators), keyword_start)
        {
            parts.push(dec_doc);
        }

        // Emit modifiers with comments preserved between each keyword pair
        // e.g., `abstract/* b */class B` → `abstract /* b */ class B`
        let mut cursor = keyword_start;

        if decl.declare {
            parts.push(d.text("declare"));
            cursor = keyword_start + "declare".len() as u32;
        }
        if decl.r#abstract {
            // Find "abstract" in source after cursor, skipping comments
            let abstract_pos = self.find_keyword_in_range(cursor, search_end, "abstract");
            if let Some(ap) = abstract_pos {
                if let Some(c) = self.build_inline_comments_between_doc_opt(cursor, ap) {
                    parts.push(c);
                }
                if cursor > keyword_start {
                    parts.push(d.text(" "));
                }
                parts.push(d.text("abstract"));
                cursor = ap + "abstract".len() as u32;
            }
        }
        if let Some(cp) = class_pos {
            if let Some(c) = self.build_inline_comments_between_doc_opt(cursor, cp) {
                parts.push(c);
            }
            if cursor > keyword_start {
                parts.push(d.text(" "));
            }
            parts.push(d.text("class"));
            cursor = cp + "class".len() as u32;
        }

        // Build heritage docs (shared with the class-expression printer).
        let extends_doc = self.build_class_extends_doc(
            super_class,
            decl.super_type_parameters.as_ref(),
            positions.extends_keyword_start,
        );
        let implements_doc = self.build_class_implements_doc(
            self.view.heritages(decl.implements),
            layout.is_group(),
            positions.implements_keyword_start,
        );

        // The header→`{` gap's freeze, resolved once: the header builder needs the placement
        // answer (keep the run's own line) and the body builder needs the span.
        let frozen_body = self.gap_frozen_span(positions.header_end, decl.body.span);

        // The named and anonymous paths differ only in the header `parts` they hand the
        // builder, so the options — including the freeze verdict above — are resolved once
        // here. Carries no `DocId`, so hoisting it past the header doc is arena-neutral.
        let header_options = ClassHeaderOptions {
            body_is_empty: decl.body.body.is_empty(),
            body_start: decl.body.span.start,
            layout,
            body_frozen: frozen_body.is_some(),
        };

        if let Some(id) = &decl.id {
            // Named: collect the name + type params + heritage + body into one
            // continuation so a *line* comment in the `class`→name gap indents the
            // whole declaration one level (uniform declaration-header rule). Block
            // and no-comment cases stay inline.
            let mut header_parts = smallvec![self.identifier_name_doc(id)];
            self.push_class_type_params(
                &mut header_parts,
                decl.type_parameters.as_ref(),
                ClassTypeParamsGap::Name(id.span.end),
            );
            let header_doc = self.build_class_header_doc(
                header_parts,
                &positions,
                extends_doc,
                implements_doc,
                self.view.heritages(decl.implements),
                header_options,
            );
            let continuation = d.concat(&[
                header_doc,
                self.build_class_body_doc(&decl.body, frozen_body),
            ]);
            parts.push(self.build_keyword_to_name_continuation(
                cursor,
                id.span.start,
                continuation,
            ));
            return d.concat(&parts);
        }

        // Anonymous class declaration (`export default class {}`): the keyword→body
        // / →heritage gap is handled by the header builder, unchanged. The keyword→`<T>`
        // gap is this printer's own — `cursor` is the `class` keyword, found rather than
        // measured off the span.
        self.push_class_type_params(
            &mut parts,
            decl.type_parameters.as_ref(),
            ClassTypeParamsGap::Keyword(cursor),
        );
        let header_doc = self.build_class_header_doc(
            parts,
            &positions,
            extends_doc,
            implements_doc,
            self.view.heritages(decl.implements),
            header_options,
        );

        d.concat(&[
            header_doc,
            self.build_class_body_doc(&decl.body, frozen_body),
        ])
    }

    /// The slot floor for a class-member gap: past the LAST stray `;` between the
    /// members, else the previous member's end. A stray `;` in a class body produces
    /// no member node yet still closes its slot — a comment before it trails the
    /// previous member however the lines fall (`a = 1; /* c */ ; b = 2;` — prettier
    /// binds it the same way), so the leads-next scan
    /// ([`Printer::trailing_claim_end`]) must not reach back across one. The
    /// statement lists get the same rule from their dropped `EmptyStatement` nodes
    /// ([`StatementGap::floor`](crate::printer::StatementGap::floor)); a class body
    /// has no node to key on, so the floor reads the source.
    pub(in crate::printer) fn class_member_gap_floor(
        &self,
        member_end: u32,
        next_start: u32,
    ) -> u32 {
        let mut floor = member_end;
        while let Some(pos) = self.find_char_outside_comments(floor, next_start, b';') {
            floor = pos + 1;
        }
        floor
    }

    /// Build a Doc for a class body
    ///
    /// Handles comments between members, blank line preservation, and trailing comments.
    /// `frozen` is the header→`{` gap's format-ignore answer, resolved by the caller (which
    /// also passes it to the header builder as `ClassHeaderOptions::body_frozen`, so the
    /// gap's comment run keeps the own line that makes the directive honored). `Some` is the
    /// body's own span, emitted verbatim: the braces and every member ride inside the slice
    /// while the name and heritage stay parent-owned outside it. Prettier instead relocates
    /// the directive into the body and freezes only the first member
    /// (`body_prettier_ignore_head_prettier_divergence`).
    pub(in crate::printer) fn build_class_body_doc(
        &self,
        body: &ast::ClassBody,
        frozen: Option<Span>,
    ) -> DocId {
        let d = self.d();
        if let Some(frozen) = frozen {
            return self.build_frozen_span_doc(frozen);
        }
        if body.body.is_empty() {
            return self.build_empty_body_with_comments_doc(body.span);
        }

        // A comment trailing the opening `{` on its own line is kept on the `{`
        // line when the body expands (divergence from prettier, which relocates
        // it to its own line as the first member's leading comment). Same
        // mechanism as block/namespace bodies. See conformance_prettier_ts_comments.md
        // §Comment relocation (Class/interface/enum body `{`).
        let first_member_start = self.view.class_members(body.body)[0].span().start;
        let (brace_line_prefix, delimiter_pull_pos) =
            self.delimiter_line_comment_prefix(body.span.start, first_member_start);

        // Build member docs with comments and blank line preservation, via the shared
        // member-body walk — the same one the interface body and both type-literal
        // force-multiline walks take. A class body's own facts: its stray `;`s close
        // their slots while producing no member node ([`Printer::class_member_gap_floor`]),
        // its members print their own terminators, and a directive freezes the whole
        // member span.
        //
        // Zero-comment fast gate: one binary search over the class-body span
        // short-circuits every per-member comment sub-query (leading collect,
        // format-ignore lookup, trailing-comment scan, trailing-end walk, and
        // trailing-body comments). Sound because comments are disjoint + start-sorted
        // and every sub-range lies within the body span, so when none sit inside the
        // body all sub-queries are provably empty/false. Blank-line preservation is
        // comment-independent and stays.
        let mut member_parts = d.pooled_docbuf();
        let outer = self.enter_body();
        self.build_member_list_docs_into(
            &mut member_parts,
            self.view.class_members(body.body),
            MemberBody {
                span: body.span,
                has_comments: self.has_comments_on_page_between(body.span.start, body.span.end),
                delimiter_pull_pos,
                blank_scan: MemberBlankScan::FromCursor,
                seam: MemberSeam::Whole {
                    floor: MemberFloor::PastStraySemicolons,
                },
            },
            ast::ClassMember::span,
            |member| MemberAnchor {
                anchor: member.span().end,
                terminated: matches!(member, ast::ClassMember::PropertyDefinition(_)),
            },
            |member, _deferred| self.build_class_member_doc(member),
        );
        self.leave_body(outer);

        // Wrap body content in indent
        self.build_delimited_doc(
            d.text("{"),
            brace_line_prefix,
            d.indent(d.concat(&member_parts)),
            d.hardline(),
            d.text("}"),
        )
    }

    /// Build a Doc for a class member
    fn build_class_member_doc(&self, member: &ast::ClassMember) -> DocId {
        match member {
            ast::ClassMember::MethodDefinition(method) => self.build_method_definition_doc(method),
            ast::ClassMember::PropertyDefinition(prop) => self.build_property_definition_doc(prop),
            ast::ClassMember::StaticBlock(block) => self.build_static_block_doc(block),
            ast::ClassMember::IndexSignature(sig) => self.build_index_signature_doc(sig),
        }
    }

    /// Build a Doc for a class index signature: `[key: Type]: ValueType;`.
    /// Delegates to the shared `build_index_signature_member_doc` (which handles
    /// the `static`/`readonly` modifiers and every in-bracket comment gap) and
    /// appends the trailing `;`, matching the interface caller. An own-line comment
    /// in the value-type→`;` gap defers past the `;` (prettier).
    fn build_index_signature_doc(&self, sig: &ast::TSIndexSignature) -> DocId {
        let mut deferred = DocBuf::new();
        let member = self.build_index_signature_member_doc(sig, &mut deferred);
        self.build_member_with_semicolon_doc(member, deferred)
    }

    /// Build a Doc for a static initialization block
    // TODO: `StaticBlock` reuses `BlockStatement`'s doc-building machinery via
    // this synthetic wrapper purely to save duplicating the body-printing logic,
    // but a `StaticBlock` isn't a `BlockStatement` (see `build_static_block_body_doc`
    // and its `in_program_or_block=false` carve-out) — a second such divergent
    // property would need a second bolt-on. Worth a real `StaticBlock`-native path
    // (or an explicit node-kind tag) if that happens.
    fn build_static_block_doc(&self, block: &ast::StaticBlock) -> DocId {
        let d = self.d();
        // Decorators (inline or own-line as authored, like any member's). The block's
        // own span opens at its first decorator, so the `BlockStatement` wrapper starts
        // at the `static` after them, exactly where an undecorated block's span starts;
        // a comment inside a decorator is the decorator's, never the block's.
        let static_start = self.member_decorator_boundary(
            self.view.opt_decorators(block.decorators),
            block.span.start,
        );
        let decorators_doc = self.build_class_member_decorators_doc(
            self.view.opt_decorators(block.decorators),
            static_start,
        );
        // Create a BlockStatement wrapper to reuse existing doc building logic
        let block_stmt = ast::BlockStatement {
            body: block.body,
            span: Span::new(static_start, block.span.end),
        };
        let static_doc = d.concat(&[
            d.text("static "),
            self.build_static_block_body_doc(&block_stmt),
        ]);
        match decorators_doc {
            Some(dec_doc) => d.concat(&[dec_doc, static_doc]),
            None => static_doc,
        }
    }

    /// Build a Doc for a non-computed class **field** key.
    ///
    /// A string-literal key keeps its quotes whatever it spells: it prints as any string
    /// literal does ([`Self::build_string_literal_doc`] — the quote style normalizes,
    /// `"a"` → `'a'`, and no other escape is re-spelled) and is never unquoted. A field's
    /// spelling is not interchangeable the way an object key's is — under
    /// `strictPropertyInitialization` tsc exempts a string-named field from the
    /// definite-assignment check it applies to an identifier-named one, so
    /// `'a': string;` checks clean where `a: string;` is an error. The rule is the
    /// position's, not the check's: it holds for every field form (initialized,
    /// optional, `static`, `declare`, `abstract`, an auto-accessor), including those
    /// the check skips.
    ///
    /// A method, `get` / `set` accessor or constructor key is not a field key and takes the
    /// object-key rule ([`Self::build_property_key_doc`]), which unquotes a valid
    /// identifier.
    fn build_field_key_doc(&self, key: &ast::Expression) -> DocId {
        match &key.kind {
            ast::ExpressionKind::Literal(
                lit @ ast::Literal {
                    value: ast::LiteralValue::String(_),
                    ..
                },
            ) => self.build_string_literal_doc(lit),
            _ => self.build_expression_doc(key),
        }
    }

    /// Build a Doc for a property definition
    fn build_property_definition_doc(&self, prop: &ast::PropertyDefinition) -> DocId {
        let key = self.view.expr(prop.key);
        let d = self.d();
        let mut parts = smallvec![];

        // Decorators (inline or own-line depending on original source)
        let next_token_start = self
            .member_decorator_boundary(self.view.opt_decorators(prop.decorators), prop.span.start);
        if let Some(dec_doc) = self.build_class_member_decorators_doc(
            self.view.opt_decorators(prop.decorators),
            next_token_start,
        ) {
            parts.push(dec_doc);
        }

        // Modifier keywords, preserving comments between them and before the
        // name (e.g., `static /* c */ readonly p`). `cursor` tracks the scan
        // position so each comment is emitted at the user's placement.
        let key_start = key.span().start;
        let mut cursor = next_token_start;

        // The modifier run, printed in the canonical order `declare → accessibility →
        // static → abstract → override → readonly → accessor` whatever order the source
        // took, each comment kept after the keyword it followed
        let mut keywords: SmallVec<[&'static str; 8]> = SmallVec::new();
        if prop.declare {
            keywords.push("declare ");
        }
        if let Some(accessibility) = prop.accessibility {
            keywords.push(accessibility.as_keyword());
        }
        if prop.is_static {
            keywords.push("static ");
        }
        if prop.r#abstract {
            keywords.push("abstract ");
        }
        if prop.r#override {
            keywords.push("override ");
        }
        if prop.readonly {
            keywords.push("readonly ");
        }
        if prop.accessor {
            keywords.push("accessor ");
        }
        if !keywords.is_empty() {
            self.push_member_modifier_run_doc(&mut parts, &keywords, &mut cursor, key_start);
        }

        // Key (track key_region_end to avoid double-counting comments inside brackets)
        let key_region_end;
        if prop.computed {
            // Comments before the `[` (inside-bracket comments are handled by
            // the bracket builder)
            let bracket_pos = find_char_skipping_comments(
                self.source.as_bytes(),
                cursor as usize,
                key_start as usize,
                b'[',
            )
            .map_or(key_start, |p| p as u32);
            self.push_pre_name_comments_doc(&mut parts, cursor, bracket_pos);
            // Parenthesize an assignment-expression computed key (`[(x = 0)] = 1`)
            // and an `in` key inside a for-header init, exactly like the object
            // computed-key path (shared helper).
            let (doc, end) = self.build_computed_key_bracket_doc(
                cursor,
                key,
                Some(super::ParenContext::ComputedPropertyKey),
                || self.build_computed_key_expr_doc(key),
            );
            key_region_end = end;
            parts.push(doc);
        } else {
            self.push_pre_name_comments_doc(&mut parts, cursor, key_start);
            key_region_end = key.span().end;
            parts.push(self.build_field_key_doc(key));
        }

        // The modifier's marker byte, derived once so the freeze below and the emission
        // that follows it can never disagree about which marker this property carries.
        let marker = match prop.modifier {
            ast::PropertyModifier::None => None,
            ast::PropertyModifier::Optional => Some(b'?'),
            ast::PropertyModifier::Definite => Some(b'!'),
        };

        // An alone-on-line format-ignore directive in the key→marker gap precedes the whole
        // `?: type` / `!: type` tail, so the freeze starts at the marker and swallows it —
        // neither the marker nor the annotation is emitted separately then. A directive
        // AFTER the marker declines here and is routed by the annotation head's own ask.
        let after_modifier = if let Some((frozen, tail_end)) = self
            .build_frozen_marker_annotation_tail(
                key_region_end,
                marker,
                prop.type_annotation.as_ref(),
            ) {
            parts.push(frozen);
            tail_end
        } else {
            // Optional/definite modifier after key, with comment extraction.
            // `push_modifier_marker_doc` also captures comments between key and marker
            // (e.g., `a /* c */? = 1;`); `None` simply has no marker to emit.
            let after_marker = match marker {
                Some(marker) => self.push_modifier_marker_doc(&mut parts, key_region_end, marker),
                None => key_region_end,
            };
            // Type annotation - width-aware wrapping for generics and union types,
            // handling a before-`:` comment between the modifier (or key) and `:`
            // (`c! /* c */ : number`) — line → indented continuation, block → inline.
            if let Some(type_ann) = &prop.type_annotation {
                parts.push(self.build_binding_type_annotation_doc(after_marker, type_ann, true));
            }
            after_marker
        };

        // Value if present - use assignment layout (matches prettier's printAssignment)
        let mut handed = None;
        if let Some(value) = self.view.opt_expr(prop.value) {
            let before_eq = prop
                .type_annotation
                .as_ref()
                .map_or(after_modifier, |ta| ta.span.end);
            let value_start = value.span().start;
            let eq_pos = self.find_equals_position(before_eq, value_start);
            // Resolved ONCE for both value paths below — see `property_value_facts`.
            let facts = self.property_value_facts(value, eq_pos);

            // A line comment between the LHS and `=` keeps the comment in place and
            // drops `= value` to a continuation line indented one level (preserve —
            // lossless when a second comment also trails the member; prettier relocates
            // it to end-of-line and merges the two — conformance_prettier_ts_comments.md
            // §Comment relocation). Bypasses the assignment layout; value built lazily so the
            // common no-comment path is unaffected.
            // A value the position prints bare — no clarity pair, no freeze — hands a comment
            // written last in a pair down its right edge to the `;` gap
            // ([`Printer::with_statement_tail`]), which then opens there.
            let plain = !facts.position_parens && facts.frozen.is_none();
            ((), handed) = self.with_statement_tail(plain.then_some(value), || {
                let preserve = self.build_initializer_line_continuation(
                    before_eq,
                    eq_pos,
                    ContinuationValue::Expression(value),
                    || {
                        let value_doc = self.build_property_value_doc(value, facts);
                        self.prepend_rhs_comments(value_doc, eq_pos + 1, value_start)
                    },
                );
                if let Some(cont) = preserve {
                    parts.push(cont);
                } else {
                    self.build_property_assignment_layout(
                        &mut parts, before_eq, eq_pos, value, facts,
                    );
                }
            });
        }

        // Comments between last content and `;`, with the `;` bound to the member: a
        // same-line block trails *after* it (`x = 1 /* c */;` → `x = 1; /* c */`,
        // prettier 3.9), a same-line line trails after it via `line_suffix`, an own-line
        // comment drops to its own line after it (emitting a line comment before the `;`
        // would swallow it). See `push_semicolon_with_gap_comments`. A gap that holds the next
        // member's directive is the member walk's instead ([`Printer::property_claim_end`]).
        let claim_end = self.property_claim_end(prop.span);
        let content_end = handed
            .or_else(|| prop.value.as_ref().map(|v| self.view.expr(*v).span().end))
            .or_else(|| prop.type_annotation.as_ref().map(|ta| ta.span.end))
            .unwrap_or(after_modifier);
        // All of the gap prints here, past the value's `)` too, so a `//` that ends it closes the
        // line whichever side of the `)` it is on.
        self.note_handed_tail(content_end, claim_end, claim_end);
        self.push_semicolon_with_gap_comments(&mut parts, content_end, claim_end, true, None);

        d.concat(&parts)
    }

    /// The `=`→value freeze verdict and the position's clarity-paren answer for a class
    /// field's value, resolved together.
    ///
    /// Both are properties of the VALUE and its position — the `=`→value gap's *content*
    /// cannot change either — so the two paths that print a field's value ask once, at the
    /// caller, and are handed the answer. Resolving them independently is how the
    /// continuation arm (taken when a comment precedes the `=`) came to print an
    /// unparenthesized, **unfrozen** value where the ordinary arm below printed a
    /// parenthesized, frozen one: `p = // c⏎bbb = ccc` against `p = /* c */ (bbb  =  ccc)`,
    /// the directive's whole effect gone at the first spelling.
    fn property_value_facts(&self, value: &ast::Expression, eq_pos: u32) -> PropertyValueFacts {
        PropertyValueFacts {
            frozen: self.value_head_frozen_span(eq_pos + 1, value.span()),
            position_parens: self.needs_parens(value, super::ParenContext::DefaultValue),
        }
    }

    /// A class field's value doc: the verbatim slice where its `=`→value gap froze it, else
    /// the ordinary expression doc, inside the clarity parens the position supplies
    /// (`a = (this.a = b);` — built manually like object property values, since the layout
    /// chooser takes the bare expression).
    fn build_property_value_doc(
        &self,
        value: &ast::Expression,
        facts: PropertyValueFacts,
    ) -> DocId {
        // Every arm reaching here emits its own `= value` shell instead of routing
        // through [`Printer::build_assignment_layout`], which marks the value itself — so
        // they owe the mark here. A class property is one of prettier's
        // `shouldIndentIfInlining` parents (`PropertyDefinition` /
        // `ClassPrivateProperty`, `shouldNotIndent` in `print/binaryish.js`), and the mark is the only way a
        // binary value learns it: without it the comment arms printed a chain indented
        // while the no-comment arm printed the same property flush.
        self.mark_assignment_value(value);
        // A multi-line comment the value owns is claimed here, beneath the clarity parens, so it
        // prints outside the value's own group without leaving the pair: the `//` arm and the
        // position-paren arm build their own run and never reach the layout builder's claim
        // (`b = // c⏎/* y⏎*/ a ? b : c` exploded the conditional prettier keeps flat).
        let doc = match facts.frozen {
            Some(frozen) => self.build_frozen_expression_doc(value, frozen),
            None => self.build_expression_doc_claiming_outermost(value),
        };
        if facts.position_parens {
            self.d().parens(doc)
        } else {
            doc
        }
    }

    /// Emit a class property's `= value` layout into `parts` (which already holds the
    /// property's LHS). The line-comment-before-`=` fast path is handled by the caller;
    /// this covers before-`=` block comments, a line comment after `=`, and the
    /// no-comment / inline-block assignment layout.
    ///
    /// `facts` is resolved by the caller and shared with that fast path — see
    /// [`Self::property_value_facts`] for why the two arms must be handed one answer.
    fn build_property_assignment_layout(
        &self,
        parts: &mut DocBuf,
        before_eq: u32,
        eq_pos: u32,
        value: &ast::Expression,
        facts: PropertyValueFacts,
    ) {
        let d = self.d();
        let value_start = value.span().start;

        // Comments before `=` stay before `=` (e.g., `b /* c */ = 1;`)
        if self.has_comments_to_emit_between(before_eq, eq_pos) {
            parts.push(self.build_inline_comments_between_doc(before_eq, eq_pos));
        }

        let PropertyValueFacts {
            frozen: value_frozen,
            position_parens,
        } = facts;
        let build_value = || self.build_property_value_doc(value, facts);

        // Comments after `=`
        if self.has_line_comments_between(eq_pos + 1, value_start) {
            // A same-line comment stays inline with `=` (line comment via
            // `line_suffix`, so its width never force-breaks a preceding type
            // union); own-line comments stay on their own lines (not merged);
            // the value is indented on the next line. `= // comment\n      c`.
            parts.push(d.text(" ="));
            let expr_doc = self.build_hung_value_doc(value, eq_pos + 1, build_value);
            self.append_keyword_value_line_comments(parts, eq_pos + 1, value_start, expr_doc);
        } else {
            // Use assignment layout for proper line-breaking (handles
            // both no-comment and inline block comment cases).
            // Inline block comments are passed as rhs_comments so
            // choose_layout still applies (e.g., ternary with binaryish
            // test → BreakAfterOperator).
            let rhs_comments = self.build_value_gap_comments_opt(eq_pos + 1, value_start);
            // A block run the author broke AFTER (`p = /* c */⏎<value>`): the shared `=`
            // broke-after arm ([`Printer::broke_after_operator_rhs_doc`]), as at the
            // declarator and the assignment. The run keeps its place after the `=` either
            // way; what the arm adds is the half where the value does not fit behind it —
            // the run on a line of its own with the value hung below, where the layout
            // builder left the value at the member's indent and, for a curried chain,
            // fabricated a blank line under the run.
            if rhs_comments.is_some()
                && value_frozen.is_none()
                && let Some(rhs) =
                    self.broke_after_operator_rhs_doc(eq_pos + 1, value_start, || {
                        self.build_hung_value_doc(value, eq_pos + 1, build_value)
                    })
            {
                parts.push(d.text(" ="));
                parts.push(rhs);
                return;
            }
            let left_doc = d.concat(&parts[..]);
            let assignment_doc = if position_parens {
                // The pair takes the value out of `build_assignment_layout`, so this arm owes
                // that builder's hang, the object property's paren arm's two rules: an
                // indentable block leading the value (`chooseLayout`'s fourth disjunct) or a
                // comment the author gave a line of its own (`hasLeadingOwnLineComment`).
                // Inline, the own-line authoring pulled its comment onto the `=` line and
                // left the value at the member's indent, which the next pass reflowed.
                let hangs = self.indentable_block_leads_value(eq_pos + 1, value_start)
                    || self.comment_hangs_value_after_operator(eq_pos + 1, value_start);
                let value_doc = if hangs {
                    self.build_hung_value_doc(value, eq_pos + 1, build_value)
                } else {
                    build_value()
                };
                let rhs_doc = match rhs_comments {
                    Some(comments_doc) => d.concat(&[comments_doc, value_doc]),
                    None => value_doc,
                };
                if hangs {
                    d.group(d.concat(&[left_doc, d.text(" ="), hang_after_operator(d, rhs_doc)]))
                } else {
                    d.concat(&[left_doc, d.text(" = "), rhs_doc])
                }
            } else {
                self.build_assignment_layout(
                    left_doc,
                    d.text(" ="),
                    value,
                    AssignmentLeft::Plain,
                    RhsCommentInfo {
                        comments: rhs_comments,
                        has_line_comment: false,
                        glued_through: self.comment_run_glued_through(eq_pos + 1, value_start),
                        // The `=`→value gap: its start, which the HOIST scans, paired with
                        // prettier's `chooseLayout` fourth disjunct — an indentable block
                        // leading the value hangs it under the `=`
                        // ([`Printer::indentable_block_leads_value`]).
                        gap: Some(ValueGap {
                            start: eq_pos + 1,
                            indentable_leads_value: self
                                .indentable_block_leads_value(eq_pos + 1, value_start),
                        }),
                        boundary: None,
                        frozen: value_frozen,
                    },
                )
            };
            *parts = smallvec![assignment_doc];
        }
    }

    /// Build a Doc for a method definition
    fn build_method_definition_doc(&self, method: &ast::MethodDefinition) -> DocId {
        let key = self.view.expr(method.key);
        let d = self.d();
        let mut parts = smallvec![];

        // Decorators (inline or own-line depending on original source)
        let next_token_start = self.member_decorator_boundary(
            self.view.opt_decorators(method.decorators),
            method.span.start,
        );
        if let Some(dec_doc) = self.build_class_member_decorators_doc(
            self.view.opt_decorators(method.decorators),
            next_token_start,
        ) {
            parts.push(dec_doc);
        }

        // Modifier keywords, preserving comments between them and before the
        // name (e.g., `static /* c */ async m()`). `cursor` tracks the scan
        // position so each comment is emitted at the user's placement.
        let key_start = key.span().start;
        let mut cursor = next_token_start;

        // The modifier run, printed in the canonical order `accessibility → static →
        // abstract → override → async` whatever order the source took, each comment kept
        // after the keyword it followed (a method has no `declare` form)
        let mut keywords: SmallVec<[&'static str; 8]> = SmallVec::new();
        if let Some(accessibility) = method.accessibility {
            keywords.push(accessibility.as_keyword());
        }
        if method.is_static {
            keywords.push("static ");
        }
        if method.r#abstract {
            keywords.push("abstract ");
        }
        if method.r#override {
            keywords.push("override ");
        }
        if method.value.r#async {
            keywords.push("async ");
        }
        if !keywords.is_empty() {
            self.push_member_modifier_run_doc(&mut parts, &keywords, &mut cursor, key_start);
        }

        // Generator marker (owns the `*` and comment handling around it)
        if method.value.generator {
            self.push_generator_star_doc(&mut parts, cursor, key_start, method.computed);
        }

        // Get/set for accessors
        match method.kind {
            ast::MethodKind::Get => {
                self.push_member_keyword_doc(&mut parts, "get ", &mut cursor, key_start);
            }
            ast::MethodKind::Set => {
                self.push_member_keyword_doc(&mut parts, "set ", &mut cursor, key_start);
            }
            _ => {}
        }

        // Key
        let key_region_end;
        if method.computed {
            // Comments before the `[` (inside-bracket comments are handled by
            // the bracket builder); generators handle this span after the `*`.
            if !method.value.generator {
                let bracket_pos = find_char_skipping_comments(
                    self.source.as_bytes(),
                    cursor as usize,
                    key_start as usize,
                    b'[',
                )
                .map_or(key_start, |p| p as u32);
                self.push_pre_name_comments_doc(&mut parts, cursor, bracket_pos);
            }
            // Parenthesize an assignment-expression computed key (`[(x = 0)]() {}`)
            // and an `in` key inside a for-header init, via the shared object/class
            // computed-key helper.
            let (doc, end) = self.build_computed_key_bracket_doc(
                cursor,
                key,
                Some(super::ParenContext::ComputedPropertyKey),
                || self.build_computed_key_expr_doc(key),
            );
            key_region_end = end;
            parts.push(doc);
        } else {
            if !method.value.generator {
                self.push_pre_name_comments_doc(&mut parts, cursor, key_start);
            }
            key_region_end = key.span().end;
            // A non-computed method / accessor key is unquoted when it is a valid
            // identifier, the same rule as an object property key (`'foo'() {}` →
            // `foo() {}`). This matches prettier for methods/accessors. A string-keyed
            // `'constructor'` whose `(` follows it unquotes to the real `constructor` with
            // identical meaning; with a `?` between them the unquoted word is not a method
            // name to tsc, which refuses it.
            parts.push(self.build_property_key_doc(key));
        }

        // Optional marker: `m?()` (abstract / ambient / interface methods),
        // preserving comments between name and `?` (e.g., `m /* c */?()`)
        let after_key = if method.optional {
            self.push_modifier_marker_doc(&mut parts, key_region_end, b'?')
        } else {
            key_region_end
        };

        // Comments between key/`?` and next token: `[x] /* c */()` or `method/* c */ <T>()`
        self.push_signature_head_comments(
            &mut parts,
            after_key,
            method.value.type_parameters.as_ref(),
            method.value.params_start,
        );

        // Type parameters if present: method<T>(). Their own group, as on a function
        // declaration: an overflowing `<…>` breaks one parameter per line while the
        // parameters keep theirs (prettier's `printMethodValue`).
        if let Some(type_params) = &method.value.type_parameters {
            parts.push(self.build_type_parameter_declaration_doc_wrapping(type_params));
        }

        // Parameters and return type - shared callable-signature builder (same path
        // as function declarations; MethodDefinition.value is field-identical).
        let (sig_doc, sig_end) = self.build_callable_signature_doc(
            self.view.exprs(method.value.params),
            method.value.type_parameters.as_ref(),
            method.value.return_type.as_ref(),
            method.value.params_start,
            method.value.body.span.start,
        );
        self.append_signature_head_gap_comments(
            &mut parts,
            self.type_params_paren_gap(method.value.type_parameters.as_ref()),
            None,
            sig_doc,
        );

        // Overload signatures have empty body (start == end)
        let is_overload_signature = method.value.body.span.start == method.value.body.span.end;

        // For abstract methods or overload signatures, use semicolon instead of body
        if method.r#abstract || is_overload_signature {
            // Comments between the return type (or params `)`) and the `;`, with the
            // `;` bound to the member: a same-line trailing block trails *after* it
            // (`a(): number; /* c */`, prettier 3.9 #18837) — unlike interface and
            // type-literal members, which keep a same-line block *before* the `;`
            // (so this class path does not use the shared `append_signature_end_comments`).
            // See `push_semicolon_with_gap_comments`.
            let content_end = method.value.return_type.as_ref().map_or_else(
                || {
                    self.find_closing_paren(method.value.params_start, method.span.end)
                        .unwrap_or(method.span.end)
                },
                |rt| rt.span.end,
            );
            self.push_semicolon_with_gap_comments(
                &mut parts,
                content_end,
                method.span.end,
                true,
                None,
            );
        } else {
            self.append_body_with_sig_comments(&mut parts, sig_end, &method.value.body);
        }

        d.concat(&parts)
    }
}
