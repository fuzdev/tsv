//! Hardcoded formatter settings shared across all language printers.
//!
//! tsv is **non-configurable**: formatting options are fixed and cannot be
//! changed — there are no config files, CLI flags, or runtime options (like
//! `gofmt` or Black). The constants below are the single source of truth for
//! those fixed options; the renderer reads them directly, so nothing is
//! threaded through call signatures.
//!
//! Runtime *state* that genuinely varies per input is not configuration and
//! lives on dedicated context types: the embedding state a doc build reads on
//! [`EmbedContext`] here.

/// Maximum line width used by the formatter (Prettier's default is 80).
///
/// The renderer reads this constant directly; the doc-builder unit tests
/// exercise the layout at smaller widths via the internal `RenderConfig` seam
/// (`doc::render_config`), never at runtime.
pub const PRINT_WIDTH: usize = 100;

/// Visual width of a single tab character, used for column calculations.
pub const TAB_WIDTH: usize = 2;

/// Indent string emitted at each indentation level.
///
/// `"\t"` matches the project's tabs-only indentation policy.
pub const INDENT: &str = "\t";

/// How the doc builder should treat the doc tree at its outer boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LayoutMode {
    /// The doc tree is the entire document (e.g., a standalone TS/CSS file,
    /// or a Svelte `<script>` block).
    #[default]
    Standalone,
    /// The doc tree is a fragment embedded inside another language's output
    /// (e.g., a TS expression inside a Svelte `{...}` template tag). A binary
    /// at the expression ROOT uses ContinuationIndent style here (the `{…}`
    /// value indents its continuation lines) — root only, decided at the
    /// embedding entry (`build_root_expression_doc`); every nested binary
    /// formats identically to a `<script>`, keyed by its parent position the
    /// way Prettier's `shouldNotIndent` parent chain does.
    Embedded,
}

/// How the operands of an embedded expression's ROOT chain sit once it wraps: one value for
/// the binary chain and the comma sequence, since what decides both is what the host put
/// around the expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RootChain {
    /// A braced value prettier width-wraps — the `{expr}` tag, a braced attribute value,
    /// `{@html}`. A binary chain takes the continuation indent and a sequence breaks flush
    /// (`group(join([",", line]))`), both prettier's.
    #[default]
    Value,
    /// A **block head** (`{#if …}`, `{#each …}`), which prettier never width-wraps, so tsv's
    /// own wrap owes its own geometry: a sequence's operands line up under the head exactly
    /// as a binary chain's do. See `docs/conformance_prettier_svelte.md` §Svelte: Blocks.
    BlockHead,
    /// The inside of parens the host opens onto lines of their own (an `{#each}` key). The
    /// host's indent is the operands' indent, so either chain breaks flush, as the test of an
    /// `if (⏎…⏎)` does.
    OpenedParens,
}

/// Embedding state for a doc build. This is per-input *state*, not configuration: the host
/// language (e.g. tsv_svelte) constructs it when invoking an embedded language's printer.
/// Defaults to a standalone layout.
///
/// ⚠️ **Every field is a build-time field, and the renderer never sees the context.** A
/// `build_*_doc` call reads [`LayoutMode`], [`Self::jsdoc_cast_cannot_hang`],
/// [`Self::root_chain`], [`Self::printer_owns_line`] and
/// [`Self::value_end_takes_no_comment`]; the doc it returns renders later, measured against
/// the print width from the column the render is handed. (Same reason a build-time
/// `current_column()` is always 0: build-time width state is disconnected from the render
/// column, and only `fits()` knows it.) Text the host writes after an embedded doc is
/// charged by a trailing reserve node (`DocContext::reserving`) appended behind the doc, so
/// it counts on the doc's last line alone, as any following text does.
///
/// Deliberately lifetime-free and `Copy`: borrowed per-document inputs
/// (source, comments, the `line_breaks` table) travel as separate parameters
/// on the embedding entry points — folding one in here would force a lifetime
/// onto every `EmbedContext` holder.
#[derive(Debug, Clone, Copy)]
pub struct EmbedContext {
    /// How the doc builder should treat the outer doc — see [`LayoutMode`].
    pub mode: LayoutMode,
    /// Whether a JSDoc cast **leading** this expression must REFLOW its comment→`(` break —
    /// the value-gap category "answers the break by rule and CANNOT hang". The second
    /// build-time field (with `mode`), read at the TS expression entry
    /// (the embedded-expression doc builder), which resolves the expression's left-spine
    /// cast and marks it; casts nested deeper keep their width-decided layout. A `yield` or
    /// unary operator's sequence operand reads it too, with `mode`: it takes its hanging
    /// layout only in a standalone doc where this is `false`.
    ///
    /// Set by `tsv_svelte` for every braced head whose value **hugs** its delimiters (a
    /// block head, a prefixed tag, a braced attribute head, the `{expr}` tag): such a
    /// value starts right after the head's prefix, so there is no operator line to end and
    /// the cast's own-line hardline has no matching hang — the stranded `(` lands at the
    /// head's own column, an authoring with no fixed point. The heads that CAN place the
    /// comment on a real line of its own — `{@const}`'s `=` hang, a directive value's
    /// block form — leave this `false` and keep the authoring. See
    /// `docs/conformance_prettier_svelte.md` §Svelte: Own-line JSDoc cast at a braced head.
    pub jsdoc_cast_cannot_hang: bool,
    /// Where the wrapped operands of a binary chain or a comma sequence at this expression's
    /// ROOT sit — see [`RootChain`]. The third build-time field (with `mode` and
    /// `jsdoc_cast_cannot_hang`), read once at the TS expression root
    /// (`build_root_expression_doc`), and only under [`LayoutMode::Embedded`]; a nested chain
    /// keeps its parent-keyed layout.
    pub root_chain: RootChain,
    /// Whether **this printer owns the whole output line** — whether a break after this doc
    /// is still its own. True for a standalone document and for a Svelte `<script>` body;
    /// false for every Svelte TEMPLATE island, where the text past the closing `}` is the
    /// host's markup. The fourth build-time field, claimed through [`Self::line_owning`].
    ///
    /// What it licenses is a deferral: an emitter that pushes a `//` past the end of what it
    /// prints (`line_suffix`, flushed by whatever break comes next) is lossless only while
    /// that break is still this doc's. In a template island it is not — the deferred comment
    /// lands in the HOST's line and comes out as rendered page text. The one reader today is
    /// the member chain's trailing-member collapse (`tsv_ts`'s
    /// `trailing_member_gap_forces_expansion`), which expands the chain rather than defer; a new
    /// deferral that can outlive its own doc owes the same question.
    ///
    /// ⚠️ **Not derivable from [`LayoutMode`]**, though it looks it: an island built through
    /// tsv_svelte's `cannot_hang_embed` rebases on the template printer's own context, whose
    /// mode is `Standalone` — so `!is_embedded()` would claim ownership for it. Two axes,
    /// asked separately.
    ///
    /// ⚠️ **`false` is the default because it is the SAFE answer.** A host that forgets to
    /// declare ownership loses a collapse it could have had — cosmetic, and loud (it moves
    /// `<script>` fixtures on the first run). The opposite polarity fails silently: the
    /// escaped comment is a fixed point, reparses, and is printed exactly once, so no gate in
    /// `check` sees it.
    pub printer_owns_line: bool,
    /// Whether the host **takes no comment at this value's END** — `false` everywhere but two
    /// Svelte positions. An `{#each}` head with no `as` binding, whose parser reads its
    /// `}` / `,` right behind the value and fails on a comment in between
    /// (`{#each a /* c */}` and `{#each a /* c */, i}` are syntax errors;
    /// `{#each a || (b /* c */)}` is not). And an `{#each}` key that hugs its parens, where a
    /// `//` behind the value reads back as the comment that opens them. The fifth build-time
    /// field.
    ///
    /// Its readers are the positions that can end the value — a binary chain's last operand
    /// (`tsv_ts`'s `build_chain_end_operand`), a conditional's alternate and an assignment's
    /// value, each through `tsv_ts`'s `value_end_kept_pair`: the outermost grouping pair the
    /// author wrote around it is KEPT when a comment sits before its `)`, even where the pair
    /// is redundant. A sequence value prints a pair of its own, which opens around such a
    /// `//` instead of deferring it past the `)`. Stripped, the comment could end the
    /// value — inline, or flushed there as a deferred run — and the output would not parse, or
    /// not read back as itself; kept, the pair is the one place the comment can stand. The host
    /// builds a value under it only when the ordinary build ends on a comment, so a run the
    /// value flushes inside itself (a list's comma, a broken call's closer) strips as ever.
    /// Everywhere else a host takes the comment the value ends on (a `//` ends the island's line
    /// before its closer, `DocNode::EmbedEnd`), so the pair strips as in a `<script>`.
    pub value_end_takes_no_comment: bool,
}

impl Default for EmbedContext {
    fn default() -> Self {
        Self {
            mode: LayoutMode::Standalone,
            jsdoc_cast_cannot_hang: false,
            root_chain: RootChain::Value,
            printer_owns_line: false,
            value_end_takes_no_comment: false,
        }
    }
}

impl EmbedContext {
    /// The context of a printer that owns its whole output lines — a standalone document, or
    /// a Svelte `<script>` body. Default in every other field.
    ///
    /// The one place [`Self::printer_owns_line`] is claimed: by name rather than by field,
    /// because only a printer that genuinely ends its own lines may make the claim and the
    /// wrong polarity fails silently.
    #[inline]
    pub fn line_owning() -> Self {
        Self {
            printer_owns_line: true,
            ..Self::default()
        }
    }

    /// Convenience: is this an embedded fragment?
    #[inline]
    pub fn is_embedded(&self) -> bool {
        matches!(self.mode, LayoutMode::Embedded)
    }
}
