//! The order a component's root sections and its template print in.
//!
//! It is the canonical one ([`PrintOrder::CANONICAL`]) but for one case. Svelte reads a component
//! as TypeScript or as JavaScript by the first `<script … lang=…>` of its raw text
//! ([`crate::language`]), so another order can put another match first and make the output a
//! component in the other language. There the other orders are printed too, in one fixed sequence
//! ([`other_orders`]), and the first whose text is read in the component's own language is the
//! output.
//!
//! The question is asked of each print, not of the source: a print respells the text the match is
//! read from. The sequence doesn't depend on how the source is laid out, so the next pass, which
//! prints the same text in each order, takes the same one.
//!
//! No order may keep the language, for reasons such as these: a `<!--` that opens in a string or a
//! CSS comment and closes nowhere in it hides what follows from Svelte's search, up to the next
//! `-->` of the document, and a respelling can change what a match names. Such a component is
//! printed once in each order, comes out in the canonical one, and may be printed apart by the
//! next pass, which reads that in the other language.

use super::{HoistedSection, PrintOrder, RootPart};
use crate::ast;
use crate::language::reads_as_typescript;

/// `root`, read from `source`, printed in the first order that keeps its language, by `print`; in
/// the canonical one where none does.
pub(super) fn print_in_its_language(
    root: &ast::Root,
    source: &str,
    mut print: impl FnMut(PrintOrder) -> String,
) -> String {
    let canonical = print(PrintOrder::CANONICAL);
    let typescript = reads_as_typescript(source);
    let keeps_language = |printed: &str| reads_as_typescript(printed) == typescript;
    if keeps_language(&canonical) {
        return canonical;
    }
    // The first print's comments are the ones counted.
    #[cfg(feature = "_internal_comment_check")]
    let _printed_once = tsv_lang::comment_ledger::SuppressEmits::new();
    other_orders(root)
        .map(print)
        .find(|printed| keeps_language(printed))
        .unwrap_or(canonical)
}

/// The orders `root` can print in besides the canonical one: each of its other parts leading.
fn other_orders(root: &ast::Root) -> impl Iterator<Item = PrintOrder> {
    let leads = [
        RootPart::Section(HoistedSection::InstanceScript),
        RootPart::Template,
        RootPart::Section(HoistedSection::Style),
    ];
    leads
        .into_iter()
        .filter(|part| match part {
            RootPart::Section(section) => section.span_in(root).is_some(),
            RootPart::Template => true,
        })
        .map(PrintOrder::led_by)
}
