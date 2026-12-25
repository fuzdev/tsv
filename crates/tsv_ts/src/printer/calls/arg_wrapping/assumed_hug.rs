// The hug whose sole parameter literal or return type is assumed broken, and the gates that pick its states.

use super::callback_body::shared_callback_body_doc;
use crate::ast;
use crate::printer::expressions::functions::{
    SoleParamForm, SoleParamShape, function_return_hug_break, nested_member_lines,
    sole_param_literal,
};
use crate::printer::{AssumedBreak, Printer, ShareTag};
use smallvec::SmallVec;
use tsv_lang::doc::arena::{DocArena, DocId};

/// The width-broken sole-parameter literal's hug — a convergence state for a block-bodied
/// callback argument whose hugged sole parameter's object type the author wrote flat
/// ([`flat_sole_param_literal`](crate::printer::expressions::functions::flat_sole_param_literal)).
///
/// Prettier's hug prints that parameter list flat, so when the flat literal does not fit it
/// breaks every argument out and the literal breaks for width on the argument's own line.
/// Read back, that break is an authored expansion, which keeps the hug a block body takes
/// (`docs/conformance_prettier_ts.md` §Hugged sole-parameter object type) — so prettier's
/// form is not a tsv fixed point. The hug ladders admit the hug with the literal assumed
/// expanded instead ([`AssumedBreak::TypeLiteral`]), gated on the broken-out argument line:
/// [`AssumedHugDoc::state`]'s probe is the broken-out printing of the argument, whose flat
/// measurement ends at the block body's forced break, so it measures exactly the line the
/// literal would break for width on.
///
/// A `function` callback whose parameters group on their own ends that line sooner, at its
/// object return type's `{`, where its hug flattens its parameters — a plain call's last of
/// several arguments, prettier's `shouldExpandParameters` (`printFunction` reads
/// `isCallExpression(parent)`, which `new` is not). There the hug never breaks the literal,
/// so it breaks only on the broken-out line, and prettier's params group measures the flat
/// parameters only up to that `{`: the probe is the argument printed once more with the `{`
/// assumed broken
/// ([`SoleParamLiteral::return_break`](crate::printer::expressions::functions::SoleParamLiteral::return_break)).
/// Everywhere else the hug breaks the literal itself, and the body's break ends the line.
///
/// The same family holds a second state, for a `function` callback with ONE parameter of any
/// type whose hug flattens its parameters: the hug with its return type's first `{` assumed
/// broken ([`function_return_hug_break`]). Prettier measures that hug only up to the `{`, so
/// it hugs where the inline state, measured to the body's `{`, does not fit. That state needs
/// no gate — it is the ordinary hug fit, which stops at the assumed break — and sits ahead
/// of the literal's state. With a flat sole-parameter literal too, its printing IS that
/// state's probe (the same build under the same break), so the one printing serves both
/// ([`ShareTag::AssumedHugProbe`]).
///
/// The callback's body is built ONCE and shared by every printing of it (the body inject),
/// so each further printing the state needs costs a signature and not the subtree — nested
/// callbacks of this shape stay linear.
pub(in crate::printer) struct AssumedParamHug<'a> {
    arg: &'a ast::Expression,
    /// The sole parameter's object type and its classification, when the callback has one
    /// ([`sole_param_literal`]); the classification decides per site which states apply.
    sole: Option<(SoleParamShape, &'a ast::TSTypeLiteral)>,
    /// Either literal state's return-type probe break
    /// ([`SoleParamLiteral::return_break`](crate::printer::expressions::functions::SoleParamLiteral::return_break)).
    return_break: Option<AssumedBreak>,
    /// The return-type hug's break ([`function_return_hug_break`]).
    return_hug: Option<AssumedBreak>,
    body: (u32, DocId),
}

/// Which of [`AssumedParamHug`]'s states a member chain asks a call to print outright
/// (`Printer::force_assumed_param_hug`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::printer) enum AssumedHugKind {
    /// The hug with the sole parameter's literal assumed expanded.
    ParamLiteral,
    /// The hug with the return type's first `{` assumed broken.
    ReturnType,
}

/// [`AssumedParamHug::build`]'s states for one site: the literal's gated state, the
/// return-type hug, and the nested literal's printings, each `None` where the callback or
/// the site has none.
#[derive(Default)]
pub(in crate::printer::calls) struct AssumedHugStates {
    /// The literal's state ([`AssumedHugDoc`]).
    pub(in crate::printer::calls) literal: Option<AssumedHugDoc>,
    /// The callback printed with its return type's first `{` assumed broken — the
    /// return-type hug's contents. Printed with a nested literal's expansion unread where
    /// [`Self::nested`] is set.
    pub(super) return_hug: Option<DocId>,
    /// The nested literal's printings ([`UnforcedHugDocs`]).
    pub(in crate::printer::calls) nested: Option<UnforcedHugDocs>,
    /// The lines of the literal's members holding a nested brace type, where the site's hug
    /// is gated on them
    /// ([`SoleParamShape::member_gate_applies`]).
    pub(super) members: SmallVec<[DocId; 2]>,
}

/// [`AssumedParamHug::build`]'s printings for a callback whose expanded sole-parameter
/// literal holds a nested brace type
/// ([`SoleParamForm::Nested`]),
/// at a site whose hug flattens its parameters (an arrow anywhere; a `function` where
/// `flattens_params` says so).
///
/// Prettier prints that hug with the literal flat (`printObject` gives the hugged literal no
/// group, and the hug flattens the parameters), so its hug states fit only where the whole
/// flat hug does; otherwise every argument breaks out, the literal broken for width inside
/// the broken-out argument and its nested type flat. Read back, that width break is an
/// authored expansion, which the hug keeps for a block body — the second pass would hug. So
/// the site's hug states take [`Self::doc`], the callback printed with the expansion unread
/// (prettier's hug), and the authored hug follows them only through [`Self::state`], admitted
/// while the broken-out line holds the literal flat: there prettier's broken-out form keeps
/// the literal flat and reads back as itself (the cataloged hug divergence), and past it the
/// broken-out form is a fixed point of both formatters.
///
/// That holds only while the broken-out argument holds each nested type flat. Where a
/// member's line overflows there, the nested type breaks for width, and its break, read back,
/// refuses the hug — a form whose layout around the call can move on the next pass (a member
/// chain goes back flat, an enclosing hug takes the call). There the site takes the hug a
/// literal without the shape takes, the authored one, while that hug holds the member's line
/// a level shallower ([`Self::refused`]).
pub(in crate::printer::calls) struct UnforcedHugDocs {
    /// The callback printed with the literal's expansion unread — the hug states' printing.
    pub(in crate::printer::calls) doc: DocId,
    /// The same printing with the return type's `{` assumed broken, standing for the
    /// broken-out line — `None` when the site's own line stands for it.
    probe: Option<DocId>,
    /// Each literal member holding a nested brace type, printed with its `;`
    /// ([`nested_member_lines`]).
    members: SmallVec<[DocId; 2]>,
}

impl UnforcedHugDocs {
    /// The same printings with `doc` replaced — a site's own wrapping of the hug's printing.
    #[inline]
    pub(super) fn map_doc(self, f: impl FnOnce(DocId) -> DocId) -> Self {
        Self {
            doc: f(self.doc),
            ..self
        }
    }

    /// The states the site takes where the shape is refused, placed right after the unforced
    /// hug, which cannot fit there: `contents` (the states of the site's ladder without the
    /// shape, the authored hug's), admitted while a nested member's line in the broken-out
    /// argument — one level below the state's fresh line — overflows, one gated state per
    /// member and state.
    ///
    /// The authored hug holds that line on the fresh line itself, so where it overflows there
    /// too, the hug breaks the nested type for width and refuses itself on the next pass; the
    /// broken-out form is a fixed point there, and `break_out` (the site's last state, every
    /// argument broken out) is admitted ahead of them, gated on that shallower line.
    pub(super) fn refused(
        &self,
        d: &DocArena,
        contents: &[DocId],
        break_out: DocId,
    ) -> SmallVec<[DocId; 4]> {
        member_refused(d, &self.members, contents, break_out)
    }

    /// The authored hug's state: `contents` (the hug rendering the callback as authored),
    /// admitted only while `line` — the argument's own line in the broken-out state, the
    /// argument printed as [`Self::doc`] plus any separator the line ends with — FITS there,
    /// or the return-type probe in its place when there is one. Measured as
    /// [`AssumedHugDoc::state`] measures its line.
    #[inline]
    pub(in crate::printer::calls) fn state(
        &self,
        d: &DocArena,
        line: DocId,
        contents: DocId,
    ) -> DocId {
        d.gated_state_when_fits(d.line_probe(0, self.probe.unwrap_or(line)), contents)
    }
}

/// [`AssumedParamHug::build`]'s printings: the state's contents, and the line its gate
/// measures when that is not the site's own broken-out line.
#[derive(Clone, Copy)]
pub(in crate::printer::calls) struct AssumedHugDoc {
    /// The callback printed with its sole parameter's literal assumed expanded.
    pub(in crate::printer::calls) doc: DocId,
    /// The callback printed with its return type's `{` assumed broken, standing for the
    /// broken-out line — `None` when the site's own line stands for it.
    probe: Option<DocId>,
}

impl AssumedHugDoc {
    /// The same printings with `doc` replaced — a site's own wrapping of the contents.
    #[inline]
    pub(super) fn map(self, f: impl FnOnce(DocId) -> DocId) -> Self {
        Self {
            doc: f(self.doc),
            probe: self.probe,
        }
    }

    /// The state: `contents` (the hug rendering [`Self::doc`]), admitted only while `line`
    /// — the argument's own line in the broken-out state, the argument as that state prints
    /// it plus any separator the line ends with — cannot fit there, or the return-type probe
    /// in its place when there is one. The line is measured as a line
    /// ([`DocArena::line_probe`]): an empty body puts nothing after it that would end the
    /// measurement, and the rest commands that complete the gate's probe (`)`, `;`) sit on
    /// later lines of that state.
    #[inline]
    pub(in crate::printer::calls) fn state(
        self,
        d: &DocArena,
        line: DocId,
        contents: DocId,
    ) -> DocId {
        d.gated_state(d.line_probe(0, self.probe.unwrap_or(line)), contents)
    }
}

impl<'a> AssumedParamHug<'a> {
    /// The state's ingredients for `arg`, with its body built — `None` unless `arg` is the
    /// shape [`sole_param_literal`] names.
    ///
    /// Under a member chain the body is shared across the chain's candidates like any
    /// argument ([`ShareTag::AssumedHugBody`]): each candidate rebuilds the call's arguments,
    /// and a body built per candidate would compound with the nesting.
    pub(in crate::printer) fn new(printer: &Printer<'a>, arg: &'a ast::Expression) -> Option<Self> {
        let sole = sole_param_literal(printer, arg);
        let return_hug = function_return_hug_break(printer, arg);
        let body = match (&sole, &arg.kind) {
            (Some(sole), _) => sole.body,
            (None, &ast::ExpressionKind::FunctionExpression(func)) if return_hug.is_some() => {
                &printer.view.fn_expr(func).body
            }
            _ => return None,
        };
        let is_arrow = sole.as_ref().is_some_and(|sole| sole.shape.is_arrow);
        let body_doc = shared_callback_body_doc(printer, arg, body, is_arrow);
        Some(Self {
            arg,
            sole: sole.as_ref().map(|sole| (sole.shape, sole.node)),
            return_break: sole.as_ref().and_then(|sole| sole.return_break),
            return_hug,
            body: (body.span.start, body_doc),
        })
    }

    /// The literal written flat, of either flat form, at any site — the position its state
    /// reads as expanded ([`AssumedBreak::TypeLiteral`]).
    #[inline]
    fn flat_literal(&self) -> Option<u32> {
        self.sole
            .filter(|(shape, _)| shape.form != SoleParamForm::Nested)
            .map(|(_, node)| node.span.start)
    }

    /// The nested shape's literal where its states apply at a site whose hug flattens the
    /// parameters or not ([`SoleParamShape::nested_states_apply`]).
    #[inline]
    fn nested(&self, flattens_params: bool) -> Option<&'a ast::TSTypeLiteral> {
        self.sole
            .filter(|(shape, _)| shape.nested_states_apply(flattens_params))
            .map(|(_, node)| node)
    }

    /// The body injection every printing of the callback is built under.
    #[inline]
    pub(in crate::printer::calls) fn body_inject(&self) -> (u32, DocId) {
        self.body
    }

    /// Run `build` — a printing of the callback, or of the arguments holding it — with the
    /// shared body armed, or plainly when there is no state.
    #[inline]
    pub(in crate::printer::calls) fn sharing<R>(
        hug: Option<&Self>,
        printer: &Printer<'_>,
        build: impl FnOnce() -> R,
    ) -> R {
        printer.with_arrow_body_inject(hug.map(Self::body_inject), build)
    }

    /// The callback printed with the literal assumed expanded — what the state renders.
    ///
    /// Shared across a member chain's candidates ([`ShareTag::AssumedHugArg`]) for the
    /// reason [`Self::new`] shares the body. The key is taken before the assumption is set:
    /// under it, the argument's own key would refuse to share at all. The key names the
    /// argument alone, not the hug site whose `build` fills it, and that is sound because
    /// one argument reaches exactly one hug site per chain session: the hug family (lone,
    /// expand-last, expand-first) is decided per call, not per candidate.
    ///
    /// `flattens_params` says the site's hug flattens the callback's parameters (prettier's
    /// `shouldExpandParameters`): a `function` whose return type then ends the broken-out
    /// line is printed a third time for the gate ([`AssumedHugDoc::probe`]), with the same
    /// `build` and sharing — and only there does the return-type hug exist. Where both do,
    /// their breaks are the one return type's `{` (both read the object or mapped return
    /// type; only the hug also reads a `Promise<{` or a hugged union, which never groups the
    /// parameters), so one printing is both.
    pub(in crate::printer::calls) fn build(
        &self,
        printer: &Printer<'_>,
        flattens_params: bool,
        build: impl Fn() -> DocId,
    ) -> AssumedHugStates {
        let probe_break = self.return_probe(flattens_params);
        let hug_break = self.return_hug.filter(|_| flattens_params);
        debug_assert!(
            probe_break.is_none() || hug_break.is_none() || probe_break == hug_break,
            "the literal's probe and the return-type hug read one return type's `{{`"
        );
        // A nested literal's states at a site whose hug flattens the parameters
        // ([`UnforcedHugDocs`]): every hug printing reads the literal's expansion unread.
        if let Some(literal) = self.nested(flattens_params) {
            let nested = literal.span.start;
            let doc = self.print_unforced(printer, ShareTag::UnforcedHugArg, nested, None, &build);
            let return_printed = probe_break.or(hug_break).map(|assumed| {
                self.print_unforced(
                    printer,
                    ShareTag::UnforcedHugProbe,
                    nested,
                    Some(assumed),
                    &build,
                )
            });
            return AssumedHugStates {
                literal: None,
                return_hug: hug_break.and(return_printed),
                members: SmallVec::new(),
                nested: Some(UnforcedHugDocs {
                    doc,
                    probe: probe_break.and(return_printed),
                    members: nested_member_lines(printer, literal),
                }),
            };
        }
        let return_printed = probe_break
            .or(hug_break)
            .map(|assumed| self.print(printer, ShareTag::AssumedHugProbe, assumed, &build));
        let members = match self.sole {
            Some((shape, node)) if shape.member_gate_applies(flattens_params) => {
                nested_member_lines(printer, node)
            }
            _ => SmallVec::new(),
        };
        let literal = self
            .sole
            .filter(|(shape, _)| shape.flat_state_applies(flattens_params))
            .map(|(_, node)| node.span.start);
        AssumedHugStates {
            members,
            literal: literal.map(|literal| AssumedHugDoc {
                doc: self.print(
                    printer,
                    ShareTag::AssumedHugArg,
                    AssumedBreak::TypeLiteral(literal),
                    &build,
                ),
                probe: probe_break.and(return_printed),
            }),
            return_hug: hug_break.and(return_printed),
            nested: None,
        }
    }

    /// The argument's broken-out printing by `build` as the state's gate measures it: the
    /// return-type probe [`Self::build`] takes, else `build`'s own printing — for a site that
    /// gates the state itself (the member chain's spelling of it).
    ///
    /// Not shared: the probe [`Self::build`] shares is keyed by the argument alone, which is
    /// sound only for the one hug site that fills it, and this printing is another site's.
    pub(in crate::printer) fn gate_line(
        &self,
        printer: &Printer<'_>,
        flattens_params: bool,
        build: impl Fn() -> DocId,
    ) -> DocId {
        match self.return_probe(flattens_params) {
            Some(assumed) => printer.with_assumed_break(assumed, || {
                printer.with_arrow_body_inject(Some(self.body), build)
            }),
            None => build(),
        }
    }

    /// The break that ends the broken-out line before the body does, at a site whose hug
    /// flattens the parameters or not.
    #[inline]
    fn return_probe(&self, flattens_params: bool) -> Option<AssumedBreak> {
        self.return_break.filter(|_| flattens_params)
    }

    /// One printing of the callback by `build`, with `assumed` read as authored and the body
    /// shared — shared itself across a member chain's candidates under `tag`.
    fn print(
        &self,
        printer: &Printer<'_>,
        tag: ShareTag,
        assumed: AssumedBreak,
        build: impl Fn() -> DocId,
    ) -> DocId {
        let key = printer.chain_share_key(self.arg, tag);
        printer.chain_shared_doc(key, || {
            printer.with_assumed_break(assumed, || {
                printer.with_arrow_body_inject(Some(self.body), build)
            })
        })
    }

    /// One printing of the callback by `build` with the nested literal at `literal` read
    /// unexpanded ([`Printer::with_unforced_param_type_literal`]), `assumed` (a return type's
    /// `{`) read as authored when given, and the body shared — shared itself across a member
    /// chain's candidates under `tag`, keyed as [`Self::print`] keys.
    fn print_unforced(
        &self,
        printer: &Printer<'_>,
        tag: ShareTag,
        literal: u32,
        assumed: Option<AssumedBreak>,
        build: impl Fn() -> DocId,
    ) -> DocId {
        let key = printer.chain_share_key(self.arg, tag);
        printer.chain_shared_doc(key, || {
            printer.with_unforced_param_type_literal(literal, || {
                let print = || printer.with_arrow_body_inject(Some(self.body), &build);
                match assumed {
                    Some(assumed) => printer.with_assumed_break(assumed, print),
                    None => print(),
                }
            })
        })
    }

    /// The contents of the state of `kind` a member chain asked this callback for outright
    /// (`Printer::force_assumed_param_hug`), printed by `build` with no gate to measure —
    /// consuming the request, which is how the chain learns the state exists. The site then
    /// returns those contents alone. `None` when no such request names this callback, or
    /// the callback has no state of that kind (the request stands, and the chain drops it).
    ///
    /// The return-type hug is asked for only at a site whose hug flattens the parameters
    /// (the chain asks for it on the last of several arguments).
    pub(in crate::printer::calls) fn take_forced(
        &self,
        printer: &Printer<'_>,
        kind: AssumedHugKind,
        build: impl Fn() -> DocId,
    ) -> Option<DocId> {
        if printer.force_assumed_param_hug.get() != Some((self.arg.span.start, kind)) {
            return None;
        }
        let (tag, assumed) = match kind {
            AssumedHugKind::ParamLiteral => (
                ShareTag::AssumedHugArg,
                AssumedBreak::TypeLiteral(self.flat_literal()?),
            ),
            AssumedHugKind::ReturnType => (ShareTag::AssumedHugProbe, self.return_hug?),
        };
        printer.force_assumed_param_hug.set(None);
        // A nested literal's return-type hug reads the literal's expansion unread, as the
        // call's own state does ([`Self::build`]).
        if let (AssumedHugKind::ReturnType, Some(nested)) = (kind, self.nested(true)) {
            return Some(self.print_unforced(
                printer,
                ShareTag::UnforcedHugProbe,
                nested.span.start,
                Some(assumed),
                build,
            ));
        }
        Some(self.print(printer, tag, assumed, build))
    }
}

/// [`UnforcedHugDocs::refused`] over `members`, the lines of a literal's members holding a
/// nested brace type: `break_out` admitted while one of them overflows the hug's line, then
/// each of `contents` while one overflows a level deeper. Empty for no members.
pub(super) fn member_refused(
    d: &DocArena,
    members: &[DocId],
    contents: &[DocId],
    break_out: DocId,
) -> SmallVec<[DocId; 4]> {
    if members.is_empty() {
        return SmallVec::new();
    }
    let break_out = d.group_break(break_out);
    let mut states: SmallVec<[DocId; 4]> = members
        .iter()
        .map(|&line| d.gated_state(d.line_probe(0, line), break_out))
        .collect();
    for &state in contents {
        states.extend(
            members
                .iter()
                .map(|&line| d.gated_state(d.line_probe(1, line), state)),
        );
    }
    states
}

/// A ladder's first state, `contents`, admitted only while every line of `members` fits
/// the hug's line ([`member_refused`] takes the ladder past it otherwise).
pub(in crate::printer) fn member_gated_contents(
    d: &DocArena,
    members: &[DocId],
    contents: DocId,
) -> DocId {
    members.iter().rev().fold(contents, |contents, &line| {
        d.gated_state_when_fits(d.line_probe(0, line), contents)
    })
}
