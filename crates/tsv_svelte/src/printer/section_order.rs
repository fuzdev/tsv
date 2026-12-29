//! The form a component prints in: the order of its root sections and its template, and whether the
//! text that names its language prints as written.
//!
//! Svelte reads a component as TypeScript or as JavaScript by the first `<script … lang=…>` of its
//! raw text ([`crate::language`]), so a print can turn a component into one in the other language:
//! by putting its sections in the canonical order, or by respelling a tag or a string. The
//! ordinary form ([`Form::ORDINARY`]) is the one a component prints in but for that case. There
//! the other forms are printed too, in one fixed sequence ([`Form::others`]), and the first whose
//! text is read in the component's own language is the output.
//!
//! The question is asked of each print, not of the source, and the sequence doesn't depend on how
//! the source is laid out. So the next pass, which prints the same text in each form, takes the
//! same one.
//!
//! No form may keep the language, for reasons such as these: a `<!--` that opens in a string or a
//! CSS comment and closes nowhere in it hides what follows from Svelte's search, up to the next
//! `-->` of the document; a match can run on into a part that no order keeps beside its own; and
//! code, markup text or a bare value in front of a `/>` can hold a part of a match and print
//! apart from the source in every form (`s = '<script ';lang="ts";`). Such a component is printed
//! once in each form, comes out in the ordinary one, and may be printed apart by the next pass,
//! which reads that in the other language.

use super::{HoistedSection, PrintOrder, Printer, RootPart};
use crate::ast;
use crate::language::DocumentLanguage;
use tsv_lang::Span;

/// How a component prints ([module docs](self)).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Form {
    /// The order its parts print in.
    pub(super) order: PrintOrder,
    /// Whether the text that can name a language prints as written: every string of its scripts
    /// and expressions, and each tag's attributes and each style body that
    /// [`Printer::keeps_spelling`] picks.
    pub(super) keeps_spelling: bool,
}

impl Form {
    pub(super) const ORDINARY: Self = Self {
        order: PrintOrder::CANONICAL,
        keeps_spelling: false,
    };

    /// The other forms `root` can print in: each order with the usual spelling and then with the
    /// author's, the canonical order first and then each of its other parts leading.
    fn others(root: &ast::Root) -> impl Iterator<Item = Self> {
        let leads = [
            RootPart::Section(HoistedSection::InstanceScript),
            RootPart::Template,
            RootPart::Section(HoistedSection::Style),
        ];
        let led = leads.into_iter().filter(|part| match part {
            RootPart::Section(section) => section.span_in(root).is_some(),
            RootPart::Template => true,
        });
        std::iter::once(PrintOrder::CANONICAL)
            .chain(led.map(PrintOrder::led_by))
            .flat_map(|order| {
                [false, true].map(|keeps_spelling| Self {
                    order,
                    keeps_spelling,
                })
            })
            .skip(1)
    }
}

/// `root` printed in the first form that keeps its language, by `print`; in the ordinary one where
/// none does.
pub(super) fn print_in_its_language(
    root: &ast::Root,
    mut print: impl FnMut(Form) -> String,
) -> String {
    let ordinary = print(Form::ORDINARY);
    let keeps_language = |printed: &str| DocumentLanguage::of(printed).dialect == root.dialect;
    if !root.spelling_decides_language || keeps_language(&ordinary) {
        return ordinary;
    }
    // The first print's comments are the ones counted.
    #[cfg(feature = "_internal_comment_check")]
    let _printed_once = tsv_lang::comment_ledger::SuppressEmits::new();
    Form::others(root)
        .map(print)
        .find(|printed| keeps_language(printed))
        .unwrap_or(ordinary)
}

impl Printer<'_> {
    /// Whether the `text` of a tag's attributes or of a style body prints as written, which it does
    /// where the form keeps the spelling ([`Form::keeps_spelling`]) and the text holds a part of a
    /// match: a `<script`, or a `lang`.
    pub(super) fn keeps_spelling(&self, text: Span) -> bool {
        self.keeps_language_spelling && {
            let text = text.text(self.source);
            text.contains("<script") || text.contains("lang")
        }
    }
}
