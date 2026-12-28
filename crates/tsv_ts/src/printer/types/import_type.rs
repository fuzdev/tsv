// Import types: `import('module')`, with its options argument, qualifier and type arguments.

use super::{CommentSpacing, Printer, ShiftRescan};
use crate::ast::TSImportType;
use crate::printer::calls::{ArgBlankScan, ImportOptionsArg, build_import_args_comment_layout};
use smallvec::smallvec;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

impl<'a> Printer<'a> {
    /// Build a complete import type: the `import(<specifier>)` call plus its
    /// optional `.qualifier` and `<type args>`, preserving comments at each
    /// boundary. Shared by `TSType::Import` and the `typeof import(...)` form
    /// (`TSTypeQueryExprName::Import`), which must format identically.
    pub(super) fn build_import_type_doc(&self, i: &TSImportType) -> DocId {
        let d = self.d();
        // Closing `)` of the `import(...)` call, skipping any inside comments.
        let after_args = i
            .options
            .as_ref()
            .map_or(i.argument.span.end, |o| self.view.expr(*o).span().end);
        let paren_close = self
            .find_char_outside_comments(after_args, i.span.end, b')')
            .unwrap_or(after_args);

        let mut parts: DocBuf = smallvec![self.build_import_type_call_doc(i, paren_close)];
        if let Some(qualifier) = &i.qualifier {
            // Comments between `)` and qualifier (e.g. `import('a') /* c */ .Foo`); a
            // line comment breaks so it can't swallow the qualifier.
            let dot_area_start = paren_close + 1;
            let qualifier_start = qualifier.span().start;
            parts.push(d.text("."));
            parts.push(self.build_trailing_comments_hang_next(dot_area_start, qualifier_start));
            parts.push(self.build_entity_name_doc(qualifier));
        }
        if let Some(type_args) = &i.type_arguments {
            // Preserve comments before type args: `import("a").Foo/* c */ <string>`
            let gap_start = i
                .qualifier
                .as_ref()
                .map_or(paren_close + 1, |q| q.span().end);
            if let Some(doc) = self.build_name_to_type_params_comments_opt(
                gap_start,
                type_args.span.start,
                CommentSpacing::Trailing,
            ) {
                parts.push(doc);
            }
            parts.push(self.build_type_arguments_doc(type_args, ShiftRescan::Splits));
        }
        d.concat(&parts)
    }

    /// Build the `import(<specifier>[, <options>])` call portion of an import type.
    /// Qualifier / type arguments are appended by the caller.
    ///
    /// Every comment gap the arguments open — `import(`→specifier, specifier→options,
    /// last argument→`)` — plus an author blank line between the two arguments, is
    /// answered by [`build_import_args_comment_layout`], the layout this construct shares
    /// with its value-level twin, the dynamic-import expression. Prettier prints the two
    /// identically at every one of those gaps *and* at the width boundary (a trailing
    /// comment breaks the parens in both; a bare over-width specifier hangs off the `=`
    /// in both), so one implementation is the whole rule.
    ///
    /// ⚠️ **The hand-rolled version this replaced dropped comments in all three gaps** —
    /// it took the delimiter reading (`PartitionedComments::new`) for a gap that follows
    /// an ITEM, never emitted the dangling half at all, and scanned neither options gap.
    /// Nothing caught it: the import-type shapes had no fixture, and a comment inside an
    /// import type is rare enough that the corpus carries none.
    ///
    /// What stays here is only the clean-region layout: flat, since prettier keeps a bare
    /// import type on one line however long the specifier is.
    fn build_import_type_call_doc(&self, i: &TSImportType, paren_close: u32) -> DocId {
        let d = self.d();
        let open = d.text("import(");
        // The gap runs from the end of the `import` KEYWORD, not from a computed `(`:
        // `import("` is a fixed string in the OUTPUT, never in the source, so measuring the
        // paren off the span start (`+ "import(".len()`) lands inside a comment written
        // before it and every scan below then starts past that comment — dropping it
        // outright (`import/* c */('a')`, all payloads, and the first comment of a run).
        // A keyword's own bytes can hold no comment, so its end bounds the region exactly
        // and claims both sides of the `(` for the one emitter that prints this slot.
        let paren_gap_start = i.span.start + "import".len() as u32;
        let arg_end = i.argument.span.end;

        // Leading comments between `import` and the specifier.
        let leading = self.build_paren_leading_value_doc(
            paren_gap_start,
            i.argument.span.start,
            self.build_literal_doc(&i.argument),
        );
        let arg_doc = leading.value;

        // Rule A over the options argument, exactly as the dynamic-import expression
        // applies it to its own: an alone-on-line directive in the specifier→options gap
        // freezes the argument that follows it. The specifier itself needs no such route —
        // it is a string literal, which prints verbatim frozen or not.
        let options_arg = i.options.as_ref().map(|options| ImportOptionsArg {
            doc: self
                .gap_frozen_span(arg_end, self.view.expr(*options).span())
                .map_or_else(
                    || self.build_expression_doc(self.view.expr(*options)),
                    |frozen| self.build_frozen_arg_doc(self.view.expr(*options), frozen),
                ),
            start: self.view.expr(*options).span().start,
            end: self.view.expr(*options).span().end,
            // The specifier is a string literal, which prints no pair.
            blank_scan: ArgBlankScan::behind(arg_end),
        });

        if let Some(doc) = build_import_args_comment_layout(
            self,
            open,
            &leading,
            arg_end,
            options_arg,
            paren_close,
        ) {
            return doc;
        }

        match options_arg {
            Some(options) => d.concat(&[open, arg_doc, d.text(", "), options.doc, d.text(")")]),
            None => d.concat(&[open, arg_doc, d.text(")")]),
        }
    }
}
