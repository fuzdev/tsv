// Layouts for a call's only argument: containers and hugged arrows.

use super::assumed_hug::{AssumedHugDoc, AssumedParamHug, UnforcedHugDocs};
use super::callback_body::{
    build_block_chain_printed, prebuild_block_chain_body, prebuild_expand_last_obj_array_body,
};
use super::classify::arrow_body_expands_internally;
use super::last_arg::{build_expand_last_arg_doc, build_printed_argument_doc};
use super::opener::ArgOpener;
use crate::ast;
use crate::printer::Printer;
use crate::printer::expressions::functions::prepend_leading;
use smallvec::{SmallVec, smallvec};
use tsv_lang::doc::arena::{DocArena, DocId};

/// The lone **container** argument's hug — an object or array literal, including one behind a
/// type cast (`callee({ … })`, `callee([ … ])`, `callee({ … } as T)`), or a function behind
/// one (`callee(function () { … } as T)`, `callee(((e) => { … }) as T)`). Shared by the
/// plain-call and `new` single-argument printers.
///
/// **The cast is looked through** by the caller's guard
/// ([`crate::printer::calls::arg_predicates::hugs_as_container`], prettier's `couldExpandArg` reading past
/// `as` / `satisfies` / `<T>x`) — the `new` twin's hand-rolled arm matched the raw node kind
/// instead, which left `new A({ … } as T)` off the hug entirely, so it broke out where the
/// plain call expanded the object inside the cast.
///
/// The argument is printed whole, as prettier prints its `lastArg` — `expandLastArg` set on
/// the outer node, which for a cast-wrapped function is the cast, whose printer does not pass
/// it on. So the ladder's middle state breaks whatever the doc can break inside the hug: the
/// function's parameter list (never flattened here, hence `params_render_flat: false`), or
/// the cast's type.
///
/// The hug itself is prettier's three-state ladder ([`ArgOpener::lone_hug_ladder`]), which is
/// the whole of this function. ⚠️ An `is_truly_empty` special case used to stand here, routing
/// `callee({})` / `callee([])` to a soft-wrapped group so the call had *some* break point (an
/// unconditional hug has none, so an enclosing fluid assignment measured the whole flat width
/// and broke at `=` instead). The ladder answers that structurally and for every argument, not
/// just an empty one: an argument with nothing to break renders its hug state identically to
/// its flat state, so both fail the same fits check and the last state takes it. That also
/// reaches the case the predicate could not see — a NON-empty container whose hug's own first
/// line is already past the width (`calls/chain_single_arg_hug_long`,
/// `new/single_arg_container_long`, and flowbite-svelte's TimelineStepper.svelte in the
/// corpus).
pub(in crate::printer::calls) fn build_single_container_arg_doc(
    printer: &Printer<'_>,
    callee: DocId,
    arg: &ast::Expression,
) -> DocId {
    let d = printer.d();
    let arg_doc = printer.build_expression_doc(arg);
    ArgOpener::callee(d, callee).lone_hug_ladder(d, arg_doc, false)
}

/// Prettier's two printings of one hugged argument, named apart so a state cannot read the
/// wrong one.
///
/// `printCallArguments` builds both — `printedArguments`, which `allArgsBrokenOut()` reads,
/// and a separate `lastArg` printed with `expandLastArg: true`, which the hug states read.
/// They differ for a curried chain (chain layout vs none) and for a breakable parameter list
/// (grouped vs `removeLines`), and agree flat otherwise.
#[derive(Clone, Copy)]
pub(super) struct HugArgDocs {
    /// `lastArg` — [`build_expand_last_arg_doc`]. The hug states.
    pub(super) expanded: DocId,
    /// The `printedArguments` entry — [`build_printed_argument_doc`]. The broken-out state.
    pub(super) printed: DocId,
}

impl HugArgDocs {
    /// Prepend a leading-comment run to both printings.
    ///
    /// Keeps them the SAME `DocId` where they already are (every one-doc shape), so the
    /// one-doc property survives the prepend instead of becoming two equal-but-distinct
    /// nodes.
    pub(super) fn with_leading(self, d: &DocArena, leading: Option<DocId>) -> Self {
        let Some(leading) = leading else {
            return self;
        };
        let printed = prepend_leading(d, Some(leading), self.printed);
        let expanded = if self.expanded == self.printed {
            printed
        } else {
            prepend_leading(d, Some(leading), self.expanded)
        };
        Self { expanded, printed }
    }
}

/// Build the argument docs a lone huggable arrow's hug states read, paying for the second
/// printing only where a state can tell the two apart.
///
/// - **Object/array terminal** (at any curried depth) — the ladder has a middle state that
///   renders the argument BROKEN, where the chain layout would break the chain's own heads
///   (see [`arrow_body_expands_internally`]), so both printings are built. The pair stays
///   linear because the terminal body is [pre-built and
///   injected](prebuild_expand_last_obj_array_body) around both builds — which is why that
///   prebuild answers this exact shape unconditionally.
/// - **Break-forcing block-terminal chain** ([`is_break_forcing_block_chain`](super::classify::is_break_forcing_block_chain)) — both
///   printings too, and here they differ in every state: the hug states print the heads on
///   the callee's line, while the broken-out state's chain layout puts each head on a line of
///   its own. The terminal block is [pre-built and injected](prebuild_block_chain_body) the
///   same way, so the second printing costs the signatures (`fanout:audit`'s
///   `ts_nested_curried_arrow_typed`).
/// - **Everything else** — one doc, the progressive layout. Its FLAT rendering is
///   byte-identical to the hugged one, so the two remaining states select identically.
///
/// `build` is the caller's argument builder (`build_expression_doc` vs
/// `build_arg_expression_doc`), the one thing the plain-call, `new` and member-chain sites
/// disagree on — everything above is shared so the three cannot drift on which printing a
/// state reads.
fn build_arrow_hug_arg_docs(
    printer: &Printer<'_>,
    arg: &ast::Expression,
    build: impl Fn() -> DocId,
) -> HugArgDocs {
    if let Some(inject) = prebuild_block_chain_body(printer, Some(arg)) {
        return printer.with_arrow_body_inject(Some(inject), || {
            let printed = build_block_chain_printed(
                printer,
                || build_printed_argument_doc(printer, arg, &build),
                |&doc| doc,
            );
            let expanded = build_expand_last_arg_doc(printer, &build);
            HugArgDocs { expanded, printed }
        });
    }
    let inject = prebuild_expand_last_obj_array_body(printer, Some(arg));
    if inject.is_none() {
        let one = build_printed_argument_doc(printer, arg, build);
        return HugArgDocs {
            expanded: one,
            printed: one,
        };
    }
    printer.with_arrow_body_inject(inject, || {
        let printed = build_printed_argument_doc(printer, arg, &build);
        let expanded = build_expand_last_arg_doc(printer, &build);
        HugArgDocs { expanded, printed }
    })
}

/// The whole hug layout for a **lone** huggable arrow argument (`callee((x) => …)`) — the
/// entry point all three single-argument printers take (plain call, `new`, member chain).
///
/// Three near-copies of these two steps, one per printer, is the standing
/// hazard `arg_wrapping/` exists to hold: the three trees answer argument layout separately and
/// drift. They differ only in what a caller genuinely owns — its `opener`, its argument
/// builder, and whether it has a leading run to prepend — so those are the parameters and the
/// two printings, the ladder and its body-kind key are stated once.
///
/// ⚠️ Every comment refusal a caller makes must be asked **before** this, and must read only
/// the `printedArguments` printing ([`build_printed_argument_doc`]): the pair below is a second
/// build of the argument, which recurses into any call nested in its body.
pub(in crate::printer::calls) fn build_single_arrow_hug_doc(
    printer: &Printer<'_>,
    opener: ArgOpener,
    arg: &ast::Expression,
    arrow: &ast::ArrowFunctionExpression,
    leading: Option<DocId>,
    build: impl Fn() -> DocId,
) -> DocId {
    let d = printer.d();
    let expands_internally = arrow_body_expands_internally(printer.view, arrow);
    let assumed = if expands_internally {
        None
    } else {
        AssumedParamHug::new(printer, arg)
    };
    let docs = AssumedParamHug::sharing(assumed.as_ref(), printer, || {
        build_arrow_hug_arg_docs(printer, arg, &build)
    })
    .with_leading(d, leading);
    let states = assumed.map_or_else(Default::default, |hug| {
        hug.build(printer, false, || {
            build_printed_argument_doc(printer, arg, &build)
        })
    });
    let assumed = states
        .literal
        .map(|assumed| assumed.map(|doc| prepend_leading(d, leading, doc)));
    let nested = states
        .nested
        .map(|nested| nested.map_doc(|doc| prepend_leading(d, leading, doc)));
    build_single_arrow_arg_states(d, opener, docs, expands_internally, assumed, nested)
}

/// The state ladder [`build_single_arrow_hug_doc`] selects among.
///
/// Two shapes, keyed on whether the arrow's body **expands internally** — an object or array
/// literal terminal, whose own doc can break while the arrow stays hugged to `callee(`:
///
/// - such a terminal gets three states — hug flat, hug with the body broken
///   (`group_break(expanded)`, prettier's `group(lastArg, { shouldBreak: true })`), then the
///   argument on its own line;
/// - every other huggable body (a block, a block-terminal arrow chain) has only the outer two,
///   since there is nothing between "hugged" and "broken out".
///
/// ⚠️ **The middle state is what a hand-rolled two-state copy loses, and its absence cannot be
/// seen from a formatted source.** A source-multiline object carries its own `group_break`, so
/// `state_hug` — measured only to that first forced break — already renders as the hug; the
/// ladder is reached as a *width* question only when the body is written FLAT. So the `new`
/// twin printed `new A(⏎\t(x) => ({ … })⏎)` where prettier hugs, and every fixed-point gate
/// agreed with it. Pinning that needs an `unformatted_*` variant
/// (`expressions/new/single_arg_arrow_body_long`), not an input-level case.
///
/// `assumed` is the [`AssumedParamHug`] printing of the argument, which gates a hug state in
/// between for a block body; `nested` its printings for a nested literal, whose hug is the
/// inline state and whose authored hug is gated in between ([`UnforcedHugDocs`]).
fn build_single_arrow_arg_states(
    d: &DocArena,
    opener: ArgOpener,
    docs: HugArgDocs,
    body_expands_internally: bool,
    assumed: Option<AssumedHugDoc>,
    nested: Option<UnforcedHugDocs>,
) -> DocId {
    if !body_expands_internally {
        let break_out = opener.break_out_state(d, docs.printed);
        if let Some(nested) = nested {
            let authored = opener.inline(d, &[], docs.expanded);
            let mut states: SmallVec<[DocId; 4]> = smallvec![opener.inline(d, &[], nested.doc)];
            states.extend(nested.refused(d, &[authored], break_out));
            states.push(nested.state(d, nested.doc, authored));
            states.push(break_out);
            return opener.ladder(d, &states);
        }
        let inline = opener.inline(d, &[], docs.expanded);
        return match assumed {
            Some(assumed) => opener.ladder(
                d,
                &[
                    inline,
                    assumed.state(d, docs.printed, opener.inline(d, &[], assumed.doc)),
                    break_out,
                ],
            ),
            None => opener.ladder(d, &[inline, break_out]),
        };
    }
    opener.inline_hug_or_expand_all(d, &[], docs.expanded, docs.printed)
}
