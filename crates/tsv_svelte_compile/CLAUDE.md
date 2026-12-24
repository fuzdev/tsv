# tsv_svelte_compile

> Svelte-to-JS compiler (pinned to Svelte's `compile()` as oracle) plus the JS canonicalizer that makes oracle comparison meaningful.

It emits server (SSR) output for runes-mode components; client generation and dev mode
refuse. Only `tsv_debug` and the tests link it, so no shipped artifact carries it.

Oracle: Svelte's own `compile()`. The compiler is measured against it not on raw
output bytes but on the *canonical reprint* of both sides (see the canonicalizer
contract below).

A shape the compiler doesn't cover is **refused** (`CompileError::Unsupported`), never
guessed. Refusing a shape the oracle compiles is a gap. Compiling a shape the oracle
rejects (an over-acceptance), or emitting different code (a MISMATCH), is a bug, so when
a rule can only be approximated, approximate toward refusing.

The port is **name-based where the oracle is scope-sensitive**, so a name bound both at the
top level and in a nested scope is where it goes wrong. Refusals like `DerivedReadShadowed`
and `SnippetHoistAmbiguous` exist for that.

## Where to look

The modules are in `src/`, and each one's header says what it owns.

- **Changing the order the passes run in, or the state the emitters share (`EmitEnv`)**:
  `transform_server.rs`, whose `analyze()` runs the analyses; `analyze.rs` is the static
  evaluator
- **Finding out whether a shape compiles, refuses or is planned**: read
  [../../docs/checklist_svelte_compiler.md](../../docs/checklist_svelte_compiler.md)
- **Adding or renaming a refusal**: §Refusals below lists the files it touches
- **Closing an over-acceptance** (the oracle errors, tsv compiles): start in `validate.rs`;
  the HTML content model is `html_tree.rs`, and a write to a `const`, an `{#each}` item or
  a snippet parameter, a `bind:` target included, is `needs_context.rs`
- **Adding a template emitter**: dispatch from `fragment.rs`, and read §Emission first for
  the primitives it must use
- **Changing an attribute**: `attribute.rs` for plain ones, `attribute_class_style.rs` for
  `class:` and `style:`, `attribute_bind.rs` for `bind:`; `element.rs` drives the inline and
  the spread path, and both need the change
- **Letting a new attribute shape reach the output**: `attr_refs.rs` as well
- **Changing something the output drops** (a `{:catch}` branch, an event handler, an
  `{#each}` or `{#key}` key, `<svelte:window>`): `dropped.rs`
- **Changing a rune or `$props()` rewrite**: `script_rewrite.rs`, `destructure.rs`,
  `script_props.rs`; which declarator inits count as a rune is `analyze.rs`'s
  `classify_rune_init`, and what may stand unrewritten is `rune_guard.rs`
- **Changing store or `$derived` reads**: `store_rewrite.rs` in the script,
  `template_value.rs` in the template
- **Changing when the `$$renderer.component(…)` wrapper appears**: `needs_context.rs`
  for a `new`, a member access or a call; `transform_server.rs`'s `compile_server` for
  `$effect` and `$bindable`, and for the final decision
- **Changing which template expressions fold to text**: `analyze.rs`
- **Erasing TypeScript**: `erase.rs`; whether a document may hold TypeScript at all is
  `script_ts_gate.rs`
- **Changing which script comments carry**: `script_comments.rs`, and the checklist's
  §Comment placement classes
- **Snippets**: `snippet.rs` decides what hoists to module scope, `snippet_emit.rs` emits
- **Scoping CSS**: `element_census.rs` and `css_scope.rs`
- **Comparing with the oracle** (one file, a corpus, the fuzzer): read
  [../../docs/compile_tooling.md](../../docs/compile_tooling.md); for a failing
  `npm run compile:validation`, read
  [../../docs/compile_validation_ratchet.md](../../docs/compile_validation_ratchet.md)

⚠️ `element_census.rs` is unrelated to `refusal_census.rs` despite the name — that one
enumerates refusal classes, this one enumerates scoping candidates.

## Refusals

`refusal.rs` is the single source of truth for the refusal contract. A new variant touches:

- `refusal.rs`: the variant, its doc comment (a test requires one) and its message
- `refusal_buckets.rs`: `bucket_key`, and `every_variant`, whose omission only
  `every_variant_covers_the_enum` (`src/tests/refusal_buckets.rs`) catches
- `EXPECTED_BUCKET_KEYS` in `tsv_debug`'s `compile_conformance_audit.rs`
- `refusal_census.rs`: detect it there and list it in `refusal_census_buckets`, or add it
  to the header's disclaimed list
- the checklist, which quotes the bucket key

Rules:

- A bucket key is deliberately independent of `Display` **so a message can be reworded
  without shifting corpus buckets**: don't derive a new key from its message. The closed-set
  variants whose arm in `bucket_key` returns `self.to_string()` are the exception, so
  rewording one of those moves its bucket and the key the checklist quotes.
- `Refusal::is_deliberate_fence` splits the catalog in two: a
  **deliberate product fence**, which a runes-only compiler will never implement,
  versus an ordinary "not yet". The fenced set is the legacy **directive syntax**
  and the legacy **slot system**: `RunesOnlyFence` (a legacy `on:` event directive
  and `let:`), the legacy special-element tags `<slot>`, `<svelte:fragment>`,
  `<svelte:component>`, and `<svelte:self>`
  (`special_element_kind::SPECIAL_ELEMENT_FENCED_KINDS`), and `ComponentNamedSlot` (a `slot="…"`
  on a component's child — the *consumer* half of the slot system that `<slot>`
  *declares*).
  **`<svelte:boundary>` is deliberately outside the set**: a first-class Svelte 5
  feature — and it compiles, so it has no `TemplateNode` label at all; its
  residual refusals (an oracle-rejected attribute, the `failed=`/`pending=`
  attribute forms) are ordinary gaps. `ComponentDirective`, which a legacy `on:`/`let:`
  on a *component* raises instead of `RunesOnlyFence`, is outside the set too, because
  that bucket also holds unimplemented `class:` / `use:` / `transition:` directives and
  cannot be fenced wholesale.
- Fenced files are left out of the achievable-parity denominator; an ordinary "not yet"
  stays in it. The corpus runner's `fenced` count is a floor on purpose: don't add the
  census's count to it (why:
  [../../docs/compile_tooling.md](../../docs/compile_tooling.md) §Corpus Comparison).
- ⚠️ `refusal_census.rs` detects a class by **calling the same guard `compile` calls**,
  never by a copy of the rule — a second implementation would drift and mis-price. The
  exceptions are the few checks with no guard to call, which its header lists.
- A special element is handled or refused by its row in `special_element_kind.rs`'s macro
  table; don't hand-write a list beside it.

## Walks

**One walk per oracle phase.** Two walks that could be merged stay apart: `lib.rs`'s header
has the inventory and the reason.

- A walk that only descends fragments rides `attr_refs.rs`'s `each_child_fragment`. A new
  `FragmentNode` variant, or a new child fragment on an existing variant, fails compilation
  HERE rather than drifting across hand-written copies. `needs_context.rs`, `snippet.rs`'s
  free-variable collector and `element_census.rs` deliberately do NOT ride it, each
  carrying its own exhaustive match (no catch-all) and stating why in code.
- An attribute shape that newly reaches emission must be added to `attr_refs.rs`'s
  `each_attribute_expression`, so every analysis sees it at once.
- The main `Statement` and `Expression` matches in `rune_guard.rs`, `needs_context.rs`,
  `store_rewrite.rs`, `erase.rs` and `script_decls.rs` are exhaustive on purpose, so a new
  AST variant fails compilation instead of silently escaping a guard: never add a
  catch-all arm.
- A source scan matches whitespace with the class the oracle's own scan uses:
  `text_class::is_js_whitespace` for JS, and for CSS text the oracle reads with a JS `\s`
  regex (`css_scope.rs`); `text_class::is_css_whitespace` for trimming a CSS name; and for
  markup text, `[ \t\r\n]` where the oracle uses its whitespace regexes (`fragment.rs`) but
  `text_class::js_trim` where it calls `.trim()` (`namespace.rs`); `validate.rs` has both.
  Never Rust's `char::is_whitespace`: it differs from the JS class in **both** directions,
  and misses `U+FEFF`, which is JS whitespace.

### Validation (`validate.rs`, `html_tree.rs`)

- ⚠️ An emitter never runs on
  a dropped region, so a rule sited at one lets its construct compile inside a
  `{:catch}`: a rule whose inputs are not emission state belongs in `validate.rs`, not at an
  emitter. When an over-acceptance shows up through one construct (a `<svelte:boundary>`,
  say), check whether it reproduces without it. If it does, port the oracle's document-wide
  rule, never a refusal scoped to that construct.
- ⚠️ `attribute_unquoted_sequence` and `attribute_invalid_sequence_expression` are
  NOT element-only: a component gets them too, unlike the rest of `validate_element`'s rules.
  The sequence rule also differs in reach: only a component's covers an `{@attach}`
  expression (`<Foo {@attach a, b} />` refuses, `<span {@attach a, b} />` compiles), so
  don't collapse the two call sites.
- `node_invalid_placement` gives each ancestor a role, and collapsing any two roles is a
  bug: a **`Barrier`** (a component, `<svelte:element>`, `{#snippet}`)
  both resets `parent_element` and stops the walk; **`ParentReset`**
  (`<svelte:fragment>` alone) resets but is transparent to the walk — the oracle's one
  asymmetric node, and a live case though the tag is fenced: validation runs before the
  fence refuses it, and in a dropped `{:catch}` the tag compiles; and
  **`Block`** (`{#if}`/`{#each}`/`{#await}`/`{#key}`) downgrades an *element's* violation to
  a WARNING, so tsv must NOT refuse an element below one. A text node or an `{expression}`
  has no such downgrade and still refuses there.

### Dropped regions (`dropped.rs`)

The oracle decides TypeScript, rune placement and references before it chooses what to
emit, so a region the output drops is still walked for all of them, and the emission
refusals and the derived-read rewrite don't apply there.

- The scoping rule is **"refuse where the construct can affect the result"**,
  deliberately narrower than "a fence refuses everywhere": `<svelte:component>`,
  `<svelte:element>`, `<svelte:boundary>`, `<svelte:self>`, `<svelte:fragment>` and
  a `slot="…"` child must keep compiling in a dropped
  `{:catch}` (`<svelte:boundary>` is not even fenced). What refuses there by its presence
  alone is `<slot>` and a legacy `on:`, which can affect the result, and `let:`, which
  can't but shares `on:`'s fence bucket.
- A construct can affect the result through the emitted code or through a whole-component
  validation, and the second needs another construct elsewhere to fire: a construct that
  probes inert alone may not be inert.
- Known over-acceptances are open here, none corpus-reachable. Read the checklist's §The
  two presence-read axes before closing one: a `{$$slots.x}` beside an emitted `{@render}`
  needs the oracle's whole-component validation ported, not a wider presence match.

### Assignments and context (`needs_context.rs`)

- ⚠️ The `{#each}` INDEX and the ITEM beside it take DIFFERENT rules (`constant_assignment`
  and `each_item_invalid_assignment`), and conflating them is a
  bug in either direction — the oracle citations and live probes are in
  `../../docs/checklist_svelte_compiler.md` §The `validate_assignment` family.
- ⚠️ `js_scope` records each binding's kind, not just its name. A nested
  `let`/parameter/`catch` binding carries no rule and the write is accepted, but a nested
  `const` is `declaration_kind: 'const'` to the oracle wherever it sits, so it carries
  `constant_assignment` itself and the write REFUSES.
- ⚠️ A declaration form the walk doesn't record is safe only when it isn't `const`: a
  missed `const` form is an over-acceptance. The other unsafe direction is a recorded
  binding that outlives its scope, which suppresses a genuine refusal: close every scope
  with `js_scope_restore`.
- `uses_stores` is decided here, NOT at emission time: a store used only in a dropped
  handler still needs the subscription code.

## Script side

The script side is split along the line a second transform
would need: `script_ts_gate`, `script_decls`, `script_bindings` and `script_collision` are
target-independent (the oracle decides them before it
chooses what to emit), and `script_rewrite`, `destructure`, `script_props` and
`script_comments` are server-specific (the first three mint server-module syntax;
`script_comments` reasons about the
server printer's comment policy, per its own header).

- What a script declares at script scope has one answer,
  `script_decls::each_script_declaration`: don't enumerate statements again. It is
  deliberately opaque to class bodies and expression positions, so a `var` in a class
  static block, which the oracle does put at script scope, is not in it.
  `script_collision.rs`'s fence covers that family: don't add the descent.
- ⚠️ `script_ts_gate.rs` is sound only if
  `tsv_svelte`'s parser PRESERVES every TypeScript node it parses: a node the
  parser drops is one this cannot refuse.
- A `$state.snapshot` binding stays UNKNOWN to the evaluator, though the server unwraps it
  like `$state`: folding a read of it is a MISMATCH.
- `script_collision.rs`'s fence on class static blocks and its `$name` source scan over-refuse on
  purpose — the direction
  matters, since a missed binding is a MISMATCH while an extra refusal is a gap.
- ⚠️ The comment rules in `script_comments.rs` are keyed to the pinned oracle's
  `reset_comment_index` behavior (the locked esrap — `LOCKED_TRANSITIVE` in
  `scripts/check_canonical_pins.ts`) — re-probe them if that pin moves.
- `collect_module_script_comments`'s keep rule has no safe
  direction: over-keep and under-keep are both mismatches.

### Type erasure (`erase.rs`)

- Script erasure runs before every analysis pass and before codegen, as in the oracle's
  phase 1. An analysis takes the erased statement list and never reads
  `root.instance.content.body` or `root.module.content.body`, which still carry TypeScript.
  Only `validate_document` and the `<script>` tag checks run earlier, on the raw tree.
- The exhaustive matches plus
  the `None`-means-unchanged contract are the whole safety argument: re-running the eraser over the
  *finished* program and getting no change PROVES no TypeScript survived — the one
  check that catches a missed erase, which the output reparse cannot (a surviving
  annotation still parses).
- The Svelte AST is never rebuilt. A template expression is erased once, where it is
  borrowed (`EmitEnv::erase`), and every consumer of that borrow reads the erased node — the
  emitted argument, the static-fold gate beside it (a raw `x as T` would fold to
  UNKNOWN where the oracle folds `x`: a silent under-fold, not a refusal), and
  the shape predicates that switch on a node's variant.
- TypeScript with runtime meaning, and TypeScript the oracle mis-compiles, refuses rather
  than erases. So does a comment inside an erased region: the oracle's placement of one
  isn't a rule that can be ported.

## Emission

A new emitter takes the shared primitives rather than a copy: `BodyBuilder` for output,
`fragment::emit_child_body` for a child body, `EmitEnv::erase` then
`template_value::wrap_value_expr` for a borrowed expression, and `dropped.rs`'s guards for
what it doesn't emit.

- **The node contract** (`build.rs`'s header) binds every writer: a node passes by id (a
  fresh row by value), never as a reference into the view held across a push, and never as a host
  row copied out only to be passed on unchanged; a loop that pushes while walking a run reads by index;
  an `Err` may leave frames open.
- Codegen owns zero precedence knowledge — the printer's
  `needs_parens` handles it.
- A synthetic node's span steers the printer's comment windows, so in a script rewrite give
  it a zero-width host position or the span of what it replaces: an appendix span beside a
  host one sweeps up every comment between them. A template emitter writes template-region
  spans only, which no script-comment window reaches; that is what lets script comments
  carry alongside it.
- `fragment.rs`'s whitespace rules are
  keyed on a node's *neighbors*, so a second copy at any emitter would see a
  different neighbor list and silently change the rendered output.
- Never repeat `template_value.rs`'s `$derived`, store or `$state.snapshot` rewrite at a
  borrow point: a missed one emits a bare `d` where the oracle
  emits `d()` (a MISMATCH), while one the guard does not know about turns a safe
  over-refusal into silently divergent output.
- `each_array` and `$$index` never share a counter: the oracle mints them in different
  orders, so `$$index` is assigned upfront by
  `assign_each_index_names` and only looked up at emission.
- `<svelte:element>` deliberately stays
  WITH regular elements rather than forming its own module: the attribute machinery is
  shared between the two hosts "so they never drift", and splitting them apart would
  need a third module for the `AttrHost` core and — worse — would *read* as licensing
  a fork of those functions per host, which is exactly the drift the design prevents.
  If `element.rs` still feels too large, raise it rather than splitting `AttrHost`'s
  functions by host.
- `component.rs` is the single home of the
  props shape: the prop *order* is the oracle's source order across all three kinds,
  so a second builder assembling any one of them separately would reorder the
  object.
- There is deliberately no `attribute_common.rs`: `attribute_class_style.rs` and
  `attribute_bind.rs` borrow from `attribute.rs`, and it depends on neither.
- The inline and spread `bind:` paths both read
  `attribute_bind::resolve_bind_directive`, so that neither accepts a bind the other refuses.

## CSS scoping

The pair is layered one-way: `element_census.rs`
builds the census and depends on nothing else in the crate, and `css_scope.rs`
matches selector chains against it. Nothing points back — keeping the census a pure
structural product of the fragment tree, independent of what any selector asks of
it. Both run **upfront** in `transform_server.rs`'s `analyze()`,
before any emission decision, so emission only ever performs a span lookup
(`EmitEnv::element_scope`) rather than matching.

The census descends more than the output emits, in `{:catch}` and in the
`<svelte:boundary>` children a `pending` snippet discards, because the oracle prunes CSS
before it decides what to emit. Don't narrow it to the emitted set.

## The Canonicalizer Contract

`canonicalize_js` parses JS as a strict module (`tsv_ts::Goal::Module`)
and reprints it through `tsv_ts::__private::format_canonical`, which erases newline-derived
*authoring intent*:

- **blank lines are dropped** between statements;
- **expansion heuristics are off** — a construct that fits the print width
  collapses to one line whether or not the source had a newline after its opening
  delimiter; it breaks only when width forces it;
- **comments are preserved** in content and relative order, never dropped or
  merged; only their placement is normalized deterministically (an own-line
  comment may become a trailing comment of the preceding node). A construct
  carrying a `//` line comment before more content stays broken — trailing the
  comment onto a continuing line would swallow that content (inside a template
  interpolation it even makes the output unparseable), so comment presence
  overrides collapse there.

Two guarantees follow. **Idempotence**: canonicalizing an already-canonical string
reproduces it. **Authoring-independence**: two programs that differ only in
incidental whitespace reprint to the same string. Together these make a byte
difference between two canonical forms either a genuine code difference or a comment
*position* difference — the substrate the parity bar (below) refines.

The output is self-validated: `canonicalize_js` reparses its own reprint before
returning and surfaces a rejection as `CanonicalizeError::CorruptOutput` — a
canonicalizer bug is loud, never a silently corrupt comparison string.

Real content is *not* intent and survives verbatim: a newline inside a template
literal, a multi-line string via line continuation, and a mapped type's source
multi-line-ness (a deliberate un-erased residual — see the `format_canonical` seam
notes in `tsv_ts`).

## The Parity Bar (comment-position-tolerant)

The compiler is measured against Svelte's `compile()` on the *canonical reprint* of
both sides, but the bar is **not raw byte-equality** — it tolerates a comment
**position** difference (`parity::compare_canonical` → `Parity::{Exact,
CommentPosition, Divergent}`, re-exported as `compare_canonical`/`Parity`). Two
canonical forms count as parity when they differ ONLY in where comments sit — **same
code, same comment sequence, no bundler annotation involved**. Everything else (a
code difference, a dropped / doubled / reordered / content-changed comment) stays
`Divergent` = a MISMATCH = a bug.

Comment position in
machine-consumed compiled output carries no correctness signal, so pinning it would
flag cosmetic differences as bugs (and force refusing every comment tsv places its
own way).

- **Annotation guard** — a bundler annotation (`/* @__PURE__ */`, `@__NO_SIDE_EFFECTS__`,
  webpack/vite magic comments) is NOT position-neutral (moving it changes
  tree-shaking), so its presence falls back to strict byte-equality.
- A JSDoc cast's parens count as comment position, not code (why: `parity.rs`'s header).
- Soundness reduces to canonicalizer
  injectivity-on-code, which `canonicalize:audit` gates independently.

The relaxation is confined to the JS leg: CSS parity stays byte-exact, and the
fixture validator's oracle-freshness / expected-idempotence checks stay strict (a
comment-position-divergent fixture records the *oracle's* placement in
`expected_server.js`; ours is tolerated). The corpus runner surfaces the tolerated
count in a separate `comment_position` bucket so the tolerance is never silent.

## Tests

`src/tests/` is one file per feature;
a new test goes in the file matching the feature it exercises, and reaches for an
existing helper in `src/tests/support.rs` rather than minting a new assertion
idiom. A shape that compiles also gets a fixture under `tests/fixtures_compile/`, created
with `npm run compile:fixtures:init`. Its expected files come from the oracle, so a parity
failure is fixed in the compiler, never by editing them
([../../docs/audits.md](../../docs/audits.md) §Compile-Fixture Validation).

A refusal test always pins its reason. A bucket-agnostic "refuses somehow"
assertion passes when the right shape refuses for the *wrong* reason — the
general-rule-masking-a-specific-one failure mode — and it silently merges
distinct refusals that happen to share a callsite. Derive the reason from the
refusal the shape actually produces, never from the test's name.

Real components rarely cross two features, so a green corpus run says little about a
feature *pair*: `compile_fuzz` generates those.

`npm run check` grades the compile fixtures against their committed files and runs neither
the corpus nor the validation ratchet. After a change to what compiles, run
`npm run compile:corpus:compare` and `npm run compile:validation` as well, and re-pin a
closed over-acceptance with `npm run compile:validation:update`.
