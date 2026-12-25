# tsv_lang

> language-agnostic foundation crate for `tsv`

Every language crate (tsv_ts, tsv_css, tsv_svelte) depends on it for the shared parsing, formatting, and AST primitives. It knows no language's grammar, and nothing outside tsv should depend on it directly. Each module's reasons are in its own doc comment; this file holds what a change has to keep.

- **Adding or changing a whitespace predicate, or trimming source text, in any crate**: read the module doc of `src/whitespace.rs` first.
- **Scanning source between AST nodes**: read `src/source_scan.rs`. For a byte scan a word at a time, `src/swar.rs`.
- **Changing an error or its position**: read `src/error.rs`. For lines, columns and UTF-16 offsets, `src/location.rs` and [architecture.md §`loc` lines](../../docs/architecture.md#loc-lines-one-rule-per-document).
- **Changing a depth limit, or adding a parse form that nests or chains**: read [docs/cli.md §Recursion Depth](../../docs/cli.md#recursion-depth), `src/depth.rs` and `src/stack.rs`; `../../tests/depth_limit.rs` pins the limits.
- **Changing the AST stores**: read `src/store.rs`, `src/store/park.rs` for how a thread keeps them between calls, `src/value_runs.rs`, and [architecture.md §Working with the stores](../../docs/architecture.md#working-with-the-stores).
- **Changing the JSON wire's bytes**: read `src/json_writer.rs`, the docs of `JsonWriter::stage_run` and `digit_word` first.
- **Changing the tape**: read [docs/tape_format.md](../../docs/tape_format.md), then `src/tape/` and `src/wire_sink.rs`.
- **Adding a doc node or builder**: read `src/doc/arena/mod.rs`. For widths and layout cells, `src/doc/arena/measure.rs`.
- **Changing how docs render**: read `src/doc/arena_render.rs`, `src/doc/arena_render_fill.rs` and `src/doc/arena_fits.rs`, and `src/doc/arena_render_flat.rs` with them.
- **Looking up or printing a comment**: read [§Comment Utilities](#comment-utilities), then [docs/comments.md](../../docs/comments.md).
- **Counting work for a perf session or an audit**: read `src/census.rs`, `src/fanout_probe.rs`, `src/ast_census_probe.rs` or `src/phase_timing.rs`.

## Public surface

A support crate: the only items its rustdoc shows — and the only ones it promises — are the ones the language crates re-export: `Error` (its `kind` / `message` / `span` / `to_report`), `ErrorKind`, `ErrorReport`, `Result`, `WirePoint` (the field type of `ErrorReport`), `Span` (the UTF-8 byte range `Error::span` returns, the import records carry and every internal tree node holds), and the sized-stack pair `STACK_SIZE` / `run_with_stack`. Every other module and re-export, and `Error`'s constructors and builders, are `pub` for the sibling crates but `#[doc(hidden)]` — free to change in any release. A new item the language crates do not re-export goes in hidden too. A new feature of tsv's own plumbing takes a leading underscore, which keeps it out of the semver surface.

## Modules

What a change here, or in a crate that calls it, can break:

- ⚠️ **Test this crate with `cargo test -p tsv_lang --all-features`.** Without the flag, `json_writer`, `wire_sink` and `tape` are not compiled, so the run passes without their tests. `npm run test` and `npm run test:audits` both cover them.
- **`span`** — `Span`'s derives and 8-byte layout are both a public promise and an AST row's width (`npm run type-sizes`).
- **`error`, size** — `Error` is a pointer-sized newtype over a boxed payload, which keeps every small `Result` in the parsers small. ⚠️ Never re-box at a call site (`Result<T, Box<Error>>`).
- **`error`, positions** — ⚠️ **A position is a byte offset into the document the error will be RENDERED against, never into the slice that produced it.** A lexer that scans a slice applies `Error::shift_position` **once per coordinate frame the position is lifted across**, each lift by the code owning that frame, never again by a delegating wrapper, and always before `with_context`. The embedded entry points fill no context, since their source is a slice: the host fills it over the whole document. No fixture type asserts an error position, so the gates are tests at the workspace root: `../../tests/lexer_error_positions.rs` for the lift, `../../tests/error_coordinates.rs` for the UTF-16 offset, line and column an error reports and for the escape decoder's lift, `../../tests/svelte_error_positions.rs` for the offsets Svelte's own errors point at, and `../../tests/error_kind_span.rs` for `Error::span`.
- **`error`, reading one** — `Error::span` is the byte range in the caller's own text; never derive it from `to_report()`, whose points are UTF-16 and BOM-elided under Svelte/CSS. A refusal and the size cap are not syntax errors, so a surface asks `Error::kind` before it reports one. A surface that prints an error uses `{:#}`, the full text; `{}` is one line.
- **`depth`** — a format's output always reparses because the parsers charge each grouping pair the printer will add (`SpineCount::try_pair`). A printer that adds a pair no parser charges breaks that. A parser charges every level it adds: a recursion through its own `nested` (never a bare `DepthBudget::try_enter`: `tsv_ts` counts its grouping delimiters apart, through `enter_grouping`, and the limit is tested against the two together), a link of a chain it builds iteratively through `SpineCount::try_link`, and a wire level it finds only above an operand it has already read (an assignment over its target) through `DepthBudget::try_raise_peak`. An uncharged one lets a stack overflow through, which no caller can catch.
- **`store`** — slot 0 holds a row no id names. No edit or walk API exists: rows are immutable, and a store's contents are not the tree. `_internal_store_check` catches a foreign or stale handle that reads in bounds; it changes layout and codegen, so a build carrying it supplies no performance number.
- **`value_runs`** — no unused-item lint reaches what `value_runs!` expands to in a caller, so the caller's tests are what flag an entry nothing fills or a generated method nothing calls.
- **`packed`** — an AST enum that carries a number by value holds a `PackedF64`, or every enum that holds it pads to 8.
- **`printing`, lines** — a format folds `<CR>` before it parses (`FoldedSource`), so no printer meets a `<CR>`. Printers ask the bounded `*_scan` line questions; the `*_fast` forms are the fallback's search and the tests' oracle, and no printer calls them. `LineTable::EMPTY` is the canonical reprint's ERASED layout table, a distinct state and not a missing one.
- **`printing`, the BOM** — `encode_leading_zwnbsp` is the one BOM tsv writes, for a whole formatted Svelte or CSS document only, never `tsv_ts`, where U+FEFF is whitespace.
- **`source_scan`** — the single chokepoint for re-scanning source between AST nodes. Between two tokens ask `skip_trivia_run`, never a hand-rolled loop over `skip_trivia`, and give it the caller's own language whitespace class, not `char::is_whitespace`. A scan that hops over bytes pairs its needles with `covers_trivia_openers` in a `const _`, so a hop that could step over a string or comment is a compile error. `skip_trivia` leaves regex literals out: `OperandAnchor` is the only statement of the regex-vs-division rule. `skip_trivia` also pairs backticks quote to quote, which mis-pairs across a nested template: a scan that needs a template's exact extent calls `skip_template_literal`, and one that matches a `{…}` calls `scan_to_matching_brace`.
- **`whitespace`** — its module doc is the **workspace-wide whitespace index**. ⚠️ Never reach for Rust's own whitespace (`str::trim*`, `str::split_whitespace`, `char::is_whitespace`) on source text: it lacks U+FEFF and adds U+0085, so it is none of tsv's classes. The class a site wants follows from the oracle it mirrors, never from the crate it is in.
- **`json_writer`, escapes** — strings and floats are **byte-identical** to `serde_json`'s, which is the tests' oracle and never a dependency of the shipped crate. ⚠️ The escape prescan's predicate must stay a superset of the escaper's set (`0x00..=0x1F`, `"`, `\` — **not** `DEL`, not any non-ASCII byte). A caller that skips the prescan has to **prove** its string escape-free.
- **`json_writer`, integers** — ⚠️ **no corpus can grade integer emission or either escape arm**: a wrong digit width still parses as JSON, and several boundary bytes never appear in real source. The oracles beside the code are the only things that can fail; keep them green. Reusing a `SpanWords` is sound only when the caller has proved the spans equal, restated in a `#[cfg(debug_assertions)]` block at the call site.
- **`json_writer`, staged runs** — a run's **static** fragments are copied twice, so the trade is *appends removed* against *static bytes in the run*, **not** run width, and a wide mostly-static burst can be a net loss. Grade a change on cycles. A fragment with no small length bound of its own (an identifier name) is tested against `StageRun::SHORT_MAX` before it is staged: one longer than the scratch panics.
- **`swar`** — read the per-kernel guarantee before adding a caller: several promise only that the **lowest** set lane is genuine. `next_byte_of` loses on a construct that is routinely empty.
- **`tape`** — the binary parse wire's format, here so every producer and reader shares one copy. Under `_tape`, each language crate compiles its wire writer a second time, as its **tape copy**, which writes through a `TapeWriter` into the buffers `TapeSink` holds. `shapes.rs` is GENERATED by `npm run ast-schema:update` from the AST schema table and the fast-shape list: edit the table, never the file. The list is generated too, from the fixture wire (`npm run tape-shapes:update`). `_tape_literals` is a feature apart because its code moved unrelated codegen in the C FFI, so don't fold it into `_tape`.
- **`wire_sink`** — `raw` / `raw_fixed` are the `WireSink` impl's alone, so a tape copy that leaves the trait out of scope fails its build on a literal written past its site macros. Don't add them to `TapeWriter`.
- **`hash`** — `FxHashMap` is safe only while every consumer stays order-free. One that iterates and emits in that order makes the hasher observable: sort first.

Each language parser keeps its own single-token lookahead over the lexer's own token POD; there is no shared lookahead type.

## Doc Builder

Language printers build declarative doc trees; the shared renderer decides layout based on print width. How a node's width and forced break are kept: [architecture.md §Layout cells](../../docs/architecture.md#layout-cells) and [§DocText](../../docs/architecture.md#doctext-static-pooled-sourcespan-verbatimspan).

- **A node is shared, so no consumer may key on the identity of a static text or a line.** Repeated `text(",")` or `line()` calls return one node. What is keyed (a keyed group, a tagged comment, a line-comment mark) is never such a node.
- **A builder receives a delimiter or operator as a `DocId` built at the caller**, where the literal is spelled. A `&'static str` parameter reaches `text()` as a runtime value and pays a switch on every call, which mispredicts when the value alternates.
- **`DocNode` carries no drop glue, and its size is pinned per target.** Dynamic text goes in the arena's text pool. A variant that bloats the node must be a deliberate decision.
- **Don't add an `if let` for a common node kind ahead of a `match` over a `DocNode` without measuring it.** It pays only where it peels `Text`, whose sub-tags share `DocNode`'s discriminant: the `match` folds them back together on every visit, and the probe is that fold. Probing the container kind in a layout walk was a measured regression ([architecture.md §DocText](../../docs/architecture.md#doctext-static-pooled-sourcespan-verbatimspan)).
- **Every text's width is computed at build, with no exceptions**, names included, so a width question is answered from the node and the fits walk takes no `source`. Don't bring back a deferred width.
- **A slice of the document goes through `source_span()`**, not `text_pooled()`, which copies. `source_span_plain()` is for a span the caller has PROVED holds no `\t`, `\n` or byte ≥ `0x80`: a wrong claim is a silent width error, so a new caller asserts it in debug builds.
- **`verbatim_source_span()` is for a format-ignored slice of a JS-level construct only.** `will_break` does not see its newlines. A frozen Svelte **template** node is an ordinary `source_span()`, whose line break breaks every enclosing group.
- **A line comment goes through `line_comment_source_span()`.** Spelled as `text("//")` and its content, it is invisible to the swallow check (`doc::swallow`, `npm run swallow:audit`), which finds a `//` that consumes the token after it.
- **An emitter whose run is usually EMPTY pushes into the caller's buffer** and returns what the caller needs (a cursor, a `bool`) rather than a `DocBuf`. A returning form survives only where the caller emits later than it asks.
- **`remove_lines()` and `atomize()` are two operations, not one with a strength dial.** `remove_lines` is prettier's `removeLines`: hard lines survive, so it cannot promise one line. `atomize` emulates a re-render at `printWidth: Infinity`, and is only sound where the caller has proved no newline is required, since deleting a hard line fuses the content around it.
- ⚠️ **Both drop `BreakParent`**, and flatten soft and normal lines, even inside a group whose break flag is already set. So a break a construct's CONTENT requires (a deferred `//` needing a line end) must be spelled as a `hardline`, never as a group flag plus a breakable line ([docs/comments.md](../../docs/comments.md) §Trailing and dangling runs).
- **`arena_try_print_flat_into()` stands in for the preserve-whitespace and CSS render entries only**: a trimming entry would strip a trailing space it keeps. ⚠️ Its soundness is an argument about the renderer. A change to what the render loop or the fill renderer does **when everything fits** (a new node kind, a new `DocContext` flag, a new side effect of rendering) must be re-read against `doc/arena_render_flat.rs`'s module doc. `as_source_span_text()`, which lets a caller append a lone slice without rendering it, is likewise not for a caller on a trimming entry.
- **`arena_measure_doc_flat_resolved()` is for measuring only.** Its string is never written to output.
- ⚠️ **`RenderCtx` holds only shared references, deliberately.** The mutable render state (`output`, `pos`, `should_remeasure`, the work buffers) stays as separate `&mut` parameters, which is why several render functions carry `#[expect(clippy::too_many_arguments)]`. Don't "finish the job" by folding them in without an instruction-count gate.
- **The thread's parked arena is taken out of its slot and parked back, never used behind a held borrow guard.** A WASM trap does not unwind, so a held guard would leave the slot locked (`src/doc/arena_slot.rs`).

### Text width: the corpus cannot grade it — the equivalence test can

**No corpus can tell you that you got the width arithmetic wrong.** A width only changes the output once it crosses the print width, so an error on a rare byte leaves every formatted file byte-identical. Corrupting the tab arm by a single column was verified to pass the fixture suite, a full-corpus format diff and wire diff, and to be caught **only** by the exhaustive equivalence test beside `pooled_text_width`. Keep that test green; it is the only thing that can fail.

Three traps it exists to catch:

- The scan mirrors `printing::visual_width`'s **ASCII fast path**, where a control character is **one** column — deliberately *not* `printing::ascii_char_width`, which counts it as **zero**.
- A non-ASCII byte hands the **whole** slice to the grapheme walk, never the scanned remainder, because a grapheme cluster can begin on the ASCII byte *before* it.
- The scan's class is `\t`, `\n` and non-ASCII (`printing::is_width_relevant`). Dropping the `\t` measures every tabbed text short.

The grapheme path's own ASCII runs take the OTHER class, `ascii_char_width`'s (`next_non_printable_ascii`). Never share the two: it would over-count every string holding a control.

## Comment Utilities

The doctrine is [docs/comments.md](../../docs/comments.md): the detached model, the `Comment` struct, ownership and the leading-comment emitter rules. The lookups are in `src/comment.rs`.

`Comment::owned_by_node` takes a comment out of the *positional* model: the node its token begins prints it. **Ownership is a fact about who PRINTS a comment, never about whether it EXISTS**, so every lookup's name states which of three questions it asks, and a new one does too:

- **to emit** — "which comments must *I* print here?" — **skips** owned: `comments_to_emit_*`, `has_comments_to_emit_from()`, `has_line_spanning_comments_to_emit_*`.
- **on page** — "does any comment occupy the page here?" — **counts** owned. Every layout gate (break / expand / hug / paren / fast-path / force-multiline): `comments_on_page_from()`, `has_comments_on_page_from()`, `has_multiline_block_comments_on_page_from()`.
- **in source** — "what comment bytes are physically here?" — **counts** owned. Every cursor (blank-line scan, offset, `prev_end`): `comments_in_source_from()`, `comments_in_source_after_comment()`.

The rest:

- `has_line_comments_from()` names no axis, because ownership only ever binds a **block** comment. If a line comment ever becomes ownable, it must grow an axis.
- **A builder that replaces a token's doc** (a format-ignore freeze, a reassembled arrow signature) asks `owned_leading_comment_at()` for the comment it has to print instead, or the comment reaches no emitter at all. It is shared, not twinned per printer: a second copy drifts.
- **A walk that starts at a comment's own end goes through `comments_in_source_after_comment()`**, since the search hint always misses there. A question the hint answers badly gets its own primitive like that one, not another branch in `find_first_comment_from()`, the entry point every axis funnels through.
- **No comment is shorter than `Comment::MIN_SPAN_LEN`.** Every range lookup answers a narrower range without looking, so the parsers assert it, in debug builds, where they build one.
- **The print-once ledger** (`src/comment_ledger.rs`, `npm run comments:audit`) reports every parsed comment not printed exactly once. The doc-based printers tag the comment's doc node (`DocArena::tag_comment_doc`) and the *renderer* records it, never the builder: a subtree built into two `conditional_group` candidates renders once. `tsv_css` records where it writes. Each format entry point registers the comments it is about to print (`register_parsed`), and a raw source slice that carries comments out verbatim records its range (`record_verbatim_range`). Keep the range tight: one too wide hides a drop.
- **`is_format_ignore_directive()` / `is_format_ignore_range_start()` / `is_format_ignore_range_end()` are the single source of truth for the directive set**, and `is_honored_format_ignore()` for whether one freezes what follows it, which takes a line of its own. A directive trailing a TypeScript statement is the statement list's question, and CSS has placement rules of its own. The range pair is `tsv_svelte`'s alone: a range takes effect only at a Svelte template's top level. See [docs/directives.md](../../docs/directives.md).

## Names are span-identity — no interner

There is **no string interner**. Every name a printer emits is recovered from the source slice it occupies (`source[span]`), never from a symbol table: `tsv_ts`'s `IdentName`, and `Element::name(source)` / `Attribute::name(source)` in `tsv_svelte`. The rare name its slice can't stand for (`\u`-escaped, oversized, or in need of a JSON escape) carries its text in the stores' text pool instead, and `IdentName`'s doc has the cases. The doc builder follows: a `DocText::SourceSpan` resolves against the `source` the render entry is handed, so `DocArena` has no lifetime.

## Config Types

`PRINT_WIDTH` / `TAB_WIDTH` / `INDENT` are constants; tsv has no runtime configuration ([../../CLAUDE.md §Internal Configuration](../../CLAUDE.md#internal-configuration-rust-library-only)). `EmbedContext` is not configuration but per-input *state*: how a TypeScript doc is built for the place it is embedded in.

⚠️ **The context carries no width, and every field acts at build.** No render entry takes the context. Text a host writes after an embedded doc (a closing tag, a prelude's ` {`, a selector's `,`) is ordinary text in the doc tree behind it, so it counts on the doc's last line alone. A fill whose last item can open takes that text inside the item: `append_to_last_item` in `tsv_css` has the reason.

Its fields, each read by `tsv_ts`'s doc builders (`src/config.rs` has the cases):

- `mode` (`LayoutMode`) — `Embedded` gives a binary at the expression ROOT the continuation indent (`build_root_expression_doc`). Nested binaries format context-free.
- `root_chain` (`RootChain`) — how a root binary's or comma sequence's operands sit: `Value`, `BlockHead` (set by tsv_svelte's block heads; the sequence indent is tsv's own geometry), or `OpenedParens` (an `{#each}` key).
- `jsdoc_cast_cannot_hang` — a leading JSDoc cast reflows its comment→`(` break, for a braced head whose value hugs its delimiters.
- `printer_owns_line` — a **licence**, not a layout choice: a break after this doc is still this doc's, which is what makes deferring a `//` to a line end lossless. Claimed by name (`EmbedContext::line_owning`) from a standalone document and a `<script>` body; every template island takes the safe default. Not derivable from `mode`.
- `value_end_takes_no_comment` — the host takes no comment at the value's end, so the value keeps the author's grouping pair around one there.
