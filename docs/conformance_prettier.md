# Prettier Conformance

Prettier was tsv's initial guide, and the formatter still tracks it for the common case — but tsv has its own identity and makes **intentional, cataloged choices** to diverge where they're more defensible, and does not replicate Prettier's bugs.

This doc holds the shared frame every divergence answers to — terminology, the `◆reason` tags,
the decision framework, the cross-cutting principles (comment position, authoring convergence,
print width) and the prettier-bug index. The divergences themselves are cataloged per language;
see [§Catalogs](#catalogs). Read this frame plus the catalog for your language before creating
any `_prettier_divergence` fixture.

## Terminology

**Matched**: tsv produces identical output to Prettier — the goal and the common case (measure current rates with `npm run corpus:compare:format -- --all --summary`).

**Unmatched**: tsv produces different output. A *deliberate* unmatched case is a **divergence**: cataloged in this document family, tagged with its reason, and pinned by a fixture whose directory ends `_prettier_divergence`. An unmatched case with no catalog entry is a bug.

**Fixed point**: a form a formatter leaves unchanged (`fmt(x) == x`). Prettier can have several per document; a fixture's input is always tsv's own fixed point (F1), except a `tsv_rejects.txt` fixture's.

**Authoring**: one source spelling of a document. Two authorings differ only in what the language ignores — for example whitespace, a redundant paren, a key's quotes, a comment's place within its gap.

**Dual-stable**: used two ways. Of one form: both formatters keep it unchanged (a `variant_*` file, N9). Of a pair of authorings: each is a tsv fixed point, so tsv holds both instead of converging them (`authoring:audit`'s `diverge (dual-stable)` bucket; [§The dual-stable remainder](#the-dual-stable-remainder-enumerated)).

**Relocation**: moving a comment to a different syntactic position (another gap), as opposed to re-laying it out within its own gap.

## Reasons tsv Differs

Each divergence is tagged with one or more `◆reason` tokens — single greppable
units (search `◆` for every tag, `◆prettier_bug` for one category):

- `◆spec_violation` — Prettier emits spec-violating CSS/HTML/JS. tsv follows the spec
- `◆spec_precedence` — Prettier's output is valid but tsv emits the spec's canonical serialized form
- `◆stable_quirk` — Prettier preserves multiple forms without normalizing. tsv normalizes consistently. A **convergence-count** disagreement: prettier holds one stable form per *authoring* of a document the language treats as one, tsv holds a single form for all of them — [§Authoring Convergence Philosophy](#authoring-convergence-philosophy)
- `◆prettier_bug` — Prettier is non-idempotent, emits invalid output, or changes meaning (e.g. strips required parens). tsv produces stable, valid, meaning-preserving output
- `◆parser_compat` — Prettier's output breaks Svelte's parser. tsv produces Svelte-compatible output
- `◆print_width` — Prettier allows lines to exceed printWidth. tsv breaks to stay within the limit
- `◆bom_stripping` — Prettier preserves byte-order marks. tsv strips them, save a BOM that is load-bearing ([§Whitespace: BOM Handling](#whitespace-bom-handling))
- `◆comment_preservation` — Prettier moves comments to a different syntactic position. tsv preserves comment position
- `◆content_preservation` — Prettier silently drops authored content — usually comments, sometimes other semantics-bearing tokens (a directive `|modifier`, a list element). tsv preserves it
- `◆design_choice` — Other deliberate behavior differences, with rationale in the fixture. Its narrow sense is a **representative** disagreement: both formatters normalize a document to exactly one form and they pick a *different* one (`@scope ()` vs `@scope()`; block-style vs a dangled delimiter). ⚠️ It is also the catch-all, so reach for the specific tag first — in particular, "tsv normalizes what prettier keeps per authoring" is `◆stable_quirk`, whatever the language. An entry can carry both: most of the Svelte whitespace rules converge the authorings **and** pick a different representative than prettier does

> Most `◆comment_preservation` and `◆content_preservation` divergences live in the prose-form [TypeScript: Comments](./conformance_prettier_ts_comments.md#typescript-comments) and [CSS: Comments](./conformance_prettier_css.md#css-comments) catalogs, not the tag-prefixed catalog lists — they're the largest divergence category but don't reduce to a single bullet.

The fixture-pinned `◆prettier_bug` cases are indexed in [§Prettier bug index](#prettier-bug-index).

## Decision Framework

**When to match Prettier:**

- Cosmetic choices (spacing preferences, quote styles)
- Output that's valid and reasonable
- Unclear which approach is "better"

**When to differ:** any reason in [Reasons tsv Differs](#reasons-tsv-differs) above. The three cross-cutting principles — comment position, authoring convergence, and print width — are detailed below.

### Comment Position Philosophy

**A formatter should not move a comment to a different syntactic position — unless
the move is lossless and the position carries no authorship signal.** Comment
placement is usually a deliberate authoring choice — it communicates what the comment
refers to — so preserving it is tsv's default and its single largest category of
divergence from Prettier (see [TypeScript: Comments](./conformance_prettier_ts_comments.md#typescript-comments)).

Prettier's comment handling is its weakest area. It routinely moves comments from
between syntactic boundaries into adjacent blocks, parens, or other positions, changing
the apparent association — and frequently **losing information** (two comments merging
onto one end-of-line, the second `//` becoming text; or reordering them). tsv treats
comment position as semantic and preserves it wherever that distinction is real.

**Principles:**

1. **Comments between an operator and its operand stay there.** If the user wrote
   `? foo : // about bar`, the comment stays after `:`. Prettier moves it to trailing
   on `foo`, changing its association from the false branch to the true branch.
2. **Trailing comments stay trailing.** `foo // comment` keeps the comment on `foo`.
3. **Same-line block comments stay same-line.** `extends T /* c */ ?` keeps the
   comment after `T`, not moved after `?`.
4. **Both positions are valid when dual-stable.** When the user's chosen position is
   idempotent, preserve it. Don't collapse to one canonical form — that destroys the
   distinction between "comment about X" and "comment about Y".
5. **The deciding test is information loss, not position purity.** Preserve a comment's
   position when relocating it would lose information — the canonical case is Prettier's
   end-of-line relocation *merging* two comments onto one line (the second `//` becomes
   text) or reordering them; tsv keeps them distinct (the name→`=`/`:`/`?` binding
   divergences). But where relocating is **lossless** *and* the position carries no
   signal — a same-line line comment past a *pure separator*, e.g. a list element's
   comma (`A // c⏎, B` → `A, // c`; the comma is structure and the comment trails the
   element either way) — tsv trails like Prettier rather than manufacturing a divergence
   for a meaningless distinction.

A corollary the redundant-paren members make explicit: **a LEADING comment never
changes which parens are retained, only where it renders once they are.** Whether a
shell survives is the comment-free rule's answer; the comment then either sits inside
the pair that survived (`(// c⏎A | B) & C`) or relocates into the gap the strip leaves
it in (`a & (// c⏎| b)` → `a &⏎// c⏎b`). Deciding retention *from* the comment produces
a pair the reparse then removes, so the output disagrees with **itself** rather than
with prettier — an F1 violation, not a divergence. ⚠️ The rule is the leading side's
alone: a **trailing** `//` genuinely does retain a shell that would otherwise strip
(`Printer::paren_retains_for_trailing_run`), because there is nowhere lossless to put
it — deferring carries it out of the construct it was written in
([comments.md](./comments.md)). A leading run always has the enclosing gap to fall
back to; a trailing one does not.

A corollary the before-`:`/`=` gaps make explicit: **own-line-ness is authoring
signal for a leading position, not a trailing one.** The sharpest witness is a
switch case label, which holds one gap of each kind two tokens apart: an own-line
`//` between `case` and its test keeps its line (it leads the test), while one
between that test and the `:` pulls up to trail it (it trails the head) — see the
two [Switch `case`](./conformance_prettier_ts_comments.md#comment-relocation)
entries. A single-line block comment
that trails a head token (a key before its `:`, a name before its `=`) has its
unforced breaks collapsed — it stays in its authored gap, inline
(`a /* c */: 1`) — while a comment that leads a value (after the `:`/`=`) keeps
its authored own line **where the container keeps lines at all**: at statement-
and member-level initializers (`const x =⏎\t/* c */⏎\t1`) and inside object
literals (whose authored multiline-ness tsv preserves) the hang survives, but a
container that flattens when it fits — a destructuring pattern, a parameter
list — collapses the comment's break with the rest of its layout, the comment
staying glued leading the value (`{ a: /* c */ b }`, `a = /* c */ b`). The
author chooses the **association** by which side of the separator the comment
sits on, and tsv always preserves that; line structure is preserved only as far
as the enclosing layout keeps lines — for a **single-line** block, not at all on
the trailing side (it is pure layout there), per-container on the leading side.
A **multiline** block the author **broke after** is the exception on both sides:
that break is authoring signal (the [§Authored breaks in value
position](#authored-breaks-in-value-position) rule), so a trailing-side one
keeps it too — the comment trails the head and the separator + tail drop to a
continuation line (the Pre-separator multiline-block entry in [§Comment
relocation](./conformance_prettier_ts_comments.md#comment-relocation)). See the key→`:` own-line
block entries and
[rename_key_colon_own_line_block_comment](../tests/fixtures/typescript/expressions/destructuring/rename_key_colon_own_line_block_comment_prettier_divergence/)
in [§Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation).

**When reviewing comment-related fixes:** Default to preserving position. Match
Prettier's repositioning only when the move is lossless *and* the position carries no
authorship signal (a pure-separator trail), or when the original position is clearly
wrong (e.g., comment inside a token boundary). Otherwise — and whenever relocating
would merge, reorder, or drop a comment — preserve and create a `_prettier_divergence`
fixture.

### Uniform Forced-Continuation Indent

A direct corollary of comment-position preservation, and tsv's most cross-cutting
comment-layout rule. When a **line** comment forces part of a construct onto a new
line — a `//` runs to end-of-line, so whatever the author wrote after it cannot stay
on that line — tsv keeps the comment where it was written and drops the following
token to a continuation line **indented one level**. The continuation then reads as
part of its construct, not as a sibling statement or member.

One rule, applied at every site where a line comment splits a construct's head from
its tail:

- **Declaration and module headers** — keyword→name, keyword→`{`, binding→`from`,
  `*`→`as`, and every other header gap (`import // c⏎{ a } from 'm'`,
  `export // c⏎const x = 1`). See [Declaration- and module-header line-comment
  continuation indent](./conformance_prettier_ts_comments.md#comment-relocation).
- **Prefix type operators** — the `keyof`/`typeof` operand hang
  (`type A = keyof // c⏎\t\tB`), shared via `append_keyword_value_line_comments` with
  type-parameter constraint/default values, class-property initializers, a switch
  label's `case`→test gap and the function/constructor-type `=>`→return gap. See
  [Prefix type-operator operand hang](./conformance_prettier_ts_comments.md#comment-relocation).
  ⚠️ That seam is this rule's **keyword→value** half, and it differs from every other
  site below in one respect: an **own-line** comment there keeps its own line rather
  than pulling up to trail the head, because it *leads a value* (the corollary in
  [§Comment Position Philosophy](#comment-position-philosophy)). A comment the author
  put on the head's line stays there, so both placements are stable — the seam
  preserves either authoring and moves neither onto the other's line.
- **`: Type` annotations** — the colon→type continuation (`prop: // c⏎\tType`), via
  the shared `build_type_annotation_doc`, **uniformly for union, intersection, and
  simple types** and in **every** context: property signatures
  ([annotation_simple](../tests/fixtures/typescript/types/comments/annotation_simple_prettier_divergence/)),
  variable declarations, class properties, function parameters, every spelling of a
  **return type** (function declaration, arrow, class method, object method) at every
  position its head can sit — a call argument included, where the indent is one level
  below the head's own line and is this rule rather than a hug question — and
  intersection types
  ([annotation_continuation_indent](../tests/fixtures/typescript/types/comments/annotation_continuation_indent_prettier_divergence/)),
  plus an index signature's key-type
  ([index_signature_key_type_line_comments](../tests/fixtures/typescript/types/type_members/index_signature_key_type_line_comments_prettier_divergence/))
  and value-type
  ([index_signature_value_line_comment](../tests/fixtures/typescript/types/type_members/index_signature_value_line_comment_prettier_divergence/)).
  ⚠️ The `:`→type gap is a **keyword→value** site too (the ⚠️ above): a comment the
  author put on the `:` line trails it, and an own-line one keeps its own line with the
  type hanging below
  ([annotation_own_line_line_comment](../tests/fixtures/typescript/types/comments/annotation_own_line_line_comment_prettier_divergence/)).
  An own-line `format-ignore` / `prettier-ignore` directive keeps that placement like any
  comment, so the freeze survives a second pass (a head-trailing directive is inert under
  the placement classification) — see **On single-child type positions** under
  [§Format-ignore directive](./conformance_prettier_ignore.md#format-ignore-directive).
- **Before-`:` key/binding gap** — the complement of the colon→type case: a line
  comment between a key/binding name (or its `?`/`!` marker) and the `:`
  (`prop // c⏎\t\t: T`) keeps the comment after the marker and indents the whole
  `: type` continuation one level, via the shared `build_marker_colon_line_continuation`.
  Uniform across index signatures
  ([index_signature_key_colon_line_comment](../tests/fixtures/typescript/types/type_members/index_signature_key_colon_line_comment_prettier_divergence/)),
  property signatures and class properties — key→`:`
  ([key_colon_line_comment](../tests/fixtures/typescript/syntax/comments/key_colon_line_comment_prettier_divergence/))
  and `?`→`:`
  ([optional_marker_line_comment](../tests/fixtures/typescript/syntax/comments/optional_marker_line_comment_prettier_divergence/)),
  variable bindings
  ([binding_key_colon_line_comment](../tests/fixtures/typescript/declarations/variable/binding_key_colon_line_comment_prettier_divergence/)),
  function parameters
  ([param_key_colon_line_comment](../tests/fixtures/typescript/declarations/function/param_key_colon_line_comment_prettier_divergence/)),
  destructuring renames
  ([rename_key_colon_line_comment](../tests/fixtures/typescript/expressions/destructuring/rename_key_colon_line_comment_prettier_divergence/)),
  destructuring **patterns** — where the head the gap follows is the closing `}`/`]`
  rather than a name, so the same rule covers the pattern's `}`→`?`, `?`→`:` and
  `}`→`:` gaps
  ([pattern_bracket_colon_line_comment](../tests/fixtures/typescript/expressions/destructuring/pattern_bracket_colon_line_comment_prettier_divergence/)),
  and named tuple members — label→`:`, the optional `?`→`:`, and a rest member's
  label
  ([tuple/label_colon_line_comment](../tests/fixtures/typescript/types/tuple/label_colon_line_comment_prettier_divergence/)).
  Prettier keeps the continuation flush — and for property signatures / class
  properties (and every named-tuple member) relocates the comment to end-of-line. An **own-line** authoring of
  the same comment (`prop⏎// c⏎: T`) pulls up to trail the head and normalizes
  to the same continuation form in one pass — own-line-ness is authoring signal
  for a leading position, not a trailing one (the corollary in
  [§Comment Position Philosophy](#comment-position-philosophy)) — pinned as
  `unformatted_ours_own_line` variants across the family's fixtures.
- **Index-signature bracket gaps** — the `]`→value-`:` continuation
  (`[k: T] // c⏎\t: V`). See [Index signature `]`→value-`:`](./conformance_prettier_ts_comments.md#comment-relocation).
  A computed key's after-`]` separator gaps take the same layout — object `]`→`:`
  ([computed_key_bracket_colon_line_comment](../tests/fixtures/typescript/expressions/objects/computed_key_bracket_colon_line_comment_prettier_divergence/)),
  class `]`→`=`
  ([computed_key_bracket_line_comment](../tests/fixtures/typescript/statements/class/computed_key_bracket_line_comment_prettier_divergence/)),
  and destructuring `]`→`:`
  ([computed_key_bracket_colon_line_comment](../tests/fixtures/typescript/expressions/destructuring/computed_key_bracket_colon_line_comment_prettier_divergence/)).
- **Pre-keyword gaps** — the head→keyword half of a `<head> <keyword> <value>`
  construct, routed through the shared `route_pre_keyword_gap`: a type parameter's
  name→`extends` and before-`=` default continuations (`<T // c⏎\t\textends A>`,
  `<T extends A // c⏎\t\t= B>`), in every context including Svelte `{#snippet}`
  generics
  ([type_param_before_extends_line_comment](../tests/fixtures/typescript/types/comments/type_param_before_extends_line_comment_prettier_divergence/),
  [type_param_before_eq_line_comment](../tests/fixtures/typescript/types/comments/type_param_before_eq_line_comment_prettier_divergence/)),
  and a mapped type's key→`in` and constraint→`as`
  ([mapped/before_keyword_line_comment](../tests/fixtures/typescript/types/mapped/before_keyword_line_comment_prettier_divergence/)).
  Prettier relocates the comment past the keyword. Inlining is content loss, not a
  layout choice — the `//` swallows the `extends`/`=`/`in`/`as` tail into the comment.
  These gaps gate on **line comments only**: prettier glues a broke-after multiline
  block exactly as it glues a not-broke-after one at both sites, so there is no
  authoring distinction to carry and tsv matches (the switch-case head→`:`
  precedent). The pre-separator `:`/`=` gaps instead keep a broke-after multiline
  block's break, dropping the separator and its tail to the continuation line — not because
  prettier always distinguishes the two there (at a binding default it glues both,
  the same as here) but because a **separator** gap has a value on the far side
  whose own gap already honors the authored break, so collapsing it on the head
  side alone would answer the same question two ways within one construct. A
  keyword gap has no such counterpart.
- **`await`→operand and `new`→callee** — the two expression-level keyword→operand
  gaps (`new // c⏎\tFoo();`, `await // c⏎\tfn();`). The whole tail rides the
  continuation — callee, type arguments and argument list — so a broken argument list
  renders at the continuation's own indent. ⚠️ Like the prefix type operators above,
  these are **keyword→value** gaps: they share the indent but not the run placement,
  so an own-line comment keeps its own line here rather than pulling up to trail the
  keyword. `yield` is excluded (a newline after it is
  ASI, which would split the statement) and so is the unary family, which takes a
  comment-holder shell instead; the statement-header keyword→`(` gaps
  (`if`/`while`/`switch`/`for`/`for await`) keep a flush continuation uniformly and are
  a family of their own. See [`await`→operand / `new`→callee line
  comment](./conformance_prettier_ts_comments.md#comment-relocation).
- **Callee→empty argument list** — the call/`new` head→`()` continuation
  (`call // c⏎\t()`), uniformly for a plain callee, `new`, explicit type arguments,
  an optional call, and a member-chain callee. Inlining here is content loss, not a
  layout choice — the `//` swallows the call's own parens and the `;`. See
  [Callee→empty argument list](./conformance_prettier_ts_comments.md#comment-relocation).
- **Function/constructor-type `=>`→return type** — the arrow's operand hang
  (`() => // c⏎\tT`), through the shared `append_keyword_value_line_comments` the prefix
  type operators take and this gap's *frozen* arm reaches too, so it is a keyword→value
  site: a comment on the `=>` line trails it and an own-line one keeps its line (the ⚠️
  above). A non-hugging union return keeps its own break-after-arrow layout. See the two
  [Fn/ctor-type `=>`→return-type](./conformance_prettier_ts_comments.md#comment-relocation)
  entries.
- **Value-arrow `=>`→body, and a curried chain's head→head gap** — the expression-level
  spelling of the entry above (`(e) => // c⏎\te.prop`). The rule is the **gap's**, not the body's: object, block and ternary bodies
  read the same, at both call-argument layouts. At the chain gap the `=>` lives in the
  *separator* between two heads, so the glued run rides the gap's tail rather than the
  following signature. ⚠️ **Line comments only** here: a multiline block the author glued
  and then broke after is the [§Authored breaks in value
  position](#authored-breaks-in-value-position) case and keeps the own-line hang. Since
  own-line-ness is authoring signal for a leading position, the two authorings are **both**
  stable under tsv while prettier collapses them; see [Value-arrow `=>`→body / chain head
  glued line comment](./conformance_prettier_ts_comments.md#comment-relocation).
- **Switch `case`→test and case head→`:`** — the label's two gaps, one *continuation*
  and two answers to where the run sits. The separator gap (`case x // c⏎\t\t\t:`)
  hangs the bare `:` itself and is a site of this rule outright; the keyword→test gap
  one step earlier (`case // c⏎\t\t\tx:`) hangs the test *and* that `:`, but takes its
  run placement from the **keyword→value** seam above — so an own-line comment there
  keeps its own line (`case⏎\t\t\t// c⏎\t\t\tx:`) where the separator gap pulls one up.
  The split is the corollary, not the construct: a comment leads the test but trails
  the head. Inlining either swallows the colon into the comment (content loss). See
  [Switch `case`→test line comment](./conformance_prettier_ts_comments.md#comment-relocation)
  and [Switch case head→`:` line comment](./conformance_prettier_ts_comments.md#comment-relocation). A labeled statement's
  name→`:` gap is not a site of this rule — both formatters hoist the comment to
  lead the whole statement there (a match).
- **Svelte braced heads** — the head→value gap of every `{…}`, uniformly
  (`{@html // c⏎\texpr}`), via the shared `head_layout`: the
  prefixed tags (`{@html}`, `{@render}`, `{@debug}`, `{...spread}`, `{@attach}`), the
  `{expr}` tag and attribute values
  ([expr_leading_line](../tests/fixtures/svelte/syntax/comments/expr_leading_line_prettier_divergence/),
  the whole family in one sweep;
  [expression_tag_line_comment](../tests/fixtures/svelte/syntax/comments/expression_tag_line_comment_prettier_divergence/)
  and [expr_multibyte](../tests/fixtures/svelte/syntax/comments/expr_multibyte_prettier_divergence/)
  are the `{expr}` tag's own pair, in ASCII and with multibyte comment text), a
  directive value whose expression self-expands
  ([on/line_comment](../tests/fixtures/svelte/directives/on/line_comment_prettier_divergence/)),
  the `{@const}` init (through its break-after-operator layout), and the block heads
  ([condition_breaking_comment](../tests/fixtures/svelte/blocks/if/condition_breaking_comment_prettier_divergence/)).
  Prettier keeps the continuation flush at all of them, and strips the comment outright
  at `{@debug}`. ⚠️ Like the keyword→value gaps above, these gaps hold a comment that
  **leads a value**, so the indent is this rule's but the run's **placement** is
  [§Comment Position Philosophy](#comment-position-philosophy)'s: a comment the author
  wrote on its **own line** keeps that line, the head breaking before it and the run and
  value hanging together (`{@html⏎\t// c⏎\texpr⏎}`), where prettier pulls it up onto the
  head's line at every one of them
  ([expr_leading_own_line](../tests/fixtures/svelte/syntax/comments/expr_leading_own_line_prettier_divergence/),
  the same sweep). An author **blank** after the comment survives in either authoring, as at
  every forced continuation — both formatters keep it, and only the placement and indent
  diverge
  ([expr_leading_blank](../tests/fixtures/svelte/syntax/comments/expr_leading_blank_prettier_divergence/),
  which reaches the two hosts with comment emitters of their own, a `bind:` sequence's comma
  gap and `{@debug}`). A blank below a single-line **block** the author broke after is kept
  the same way — the break is the author's, and the blank below a kept break is theirs
  whichever comment kind made it — where prettier keeps it at every value head
  ([expr_leading_block_blank](../tests/fixtures/svelte/syntax/comments/expr_leading_block_blank/))
  and drops it at the block heads, whose value its second pass then pulls up onto the
  comment's line
  ([expr_leading_block_blank_prettier_divergence](../tests/fixtures/svelte/syntax/comments/expr_leading_block_blank_prettier_divergence/)).
  That shape is not new — it is the one an honored `prettier-ignore` in
  this gap already took, because a directive flush against the prefix is inert under the
  placement floor; one resolver answers both (`Printer::head_layout`), so the freeze
  is a special case of the ordinary own-line form rather than a rule beside it. And the
  two authorings differ in **that placement alone**: an unprefixed `{` takes the same
  space before a trailing comment (`{ // c`) that every prefixed literal already carries,
  so nothing but the comment's line moves between them.
  The **`}` column** moves with the indent and is the same question — a run-final `//`
  supplies the break the closer reuses, so that break must be emitted one level out or the
  closer lands at the *content's* column
  ([expr_trailing_indented_content](../tests/fixtures/svelte/syntax/comments/expr_trailing_indented_content_prettier_divergence/)).
  **Whatever indents the content, the closer drops to the head's own column** — one
  question (`HeadLayout::indents_content`), never which arm indented it, so a hugging host
  and a block head land it identically. What still differs across the family is only how
  each **host** spells its delimiters: a block head's closer is its `}` at base
  ([§Svelte: Blocks](./conformance_prettier_svelte.md#svelte-blocks)), a prefixed tag's is
  its own `}`, an `{#each}` key's its `)`, and a value that always block-wraps (`bind:`,
  and any directive whose expression does not self-expand) reaches the same shape through
  the block's own `indent`.
  ⚠️ **The gap the gate reads ends at the value's PRINTED start, not its span start.** A
  comment written inside a redundant grouping paren on the value's **left spine**
  (`{#if ( // c⏎a).b}`) sits *inside* the expression's span, and the expression's printer
  hoists it ahead of the node ([comments.md §The left-spine shell
  run](./comments.md#the-left-spine-shell-run-hoisted-outside-the-enclosing-group-and-one-definition-of-left-side))
  — so it lands in the same position the plain gap's run lands in and owes the same indent.
  Reading the span start instead would leave every braced head answering one question two ways by
  authoring: flush for the shell spelling, indented for the paren-free one, with the
  unprefixed `{` additionally welding its comment to the delimiter (`{// c`). A shell whose
  pair is **retained** hoists nothing and is correctly outside the gap — its comment stays
  inside the parens, which supply their own indent
  ([expr_leading_line_paren_shell](../tests/fixtures/svelte/syntax/comments/expr_leading_line_paren_shell_prettier_divergence/),
  the shell sweep across all three of the family's resolving seams). A cast's operand, which
  prints first and bare, carries the run to the head the same way (`title={((// c⏎a).b as T)}`
  prints `title={ // c⏎\t\ta.b as T⏎\t}`)
  ([expr_leading_line_paren_shell_cast](../tests/fixtures/svelte/syntax/comments/expr_leading_line_paren_shell_cast_prettier_divergence/)).

**At a keyword→value gap the rule reads any forced break, not only a `//` one.** A block
run the author broke after forces its break too when a comment in it spans lines or the value
breaks on its own ([§Authored breaks in value position](#authored-breaks-in-value-position)),
and it takes the same indent there — `export default`, `export =`, `case`, `await`, `new`, the
prefix type operators, the `typeof` query, `infer` and the function-type `=>` alike
(`new /* x */⏎\t/* y⏎\t */ C()`) — so one gap has one continuation whatever forced its break.
Prettier leaves it flush, the same answer it gives the `//`. The value gaps that are not keyword
gaps (`=`, `:`, an arrow body, a spread's dots) keep prettier's layout for that break. See the
keyword→value forced-break entry in
[§Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation).

**Two gaps are outside this rule, and the grammar is what excludes them**: an
`as`/`satisfies` cast's operand→keyword gap and a postfix `++`/`--`'s
operand→operator gap are `[no LineTerminator here]`, so a continuation line would
be a syntax error — the keyword/operator may not start a line. There a comment
that spans lines keeps the operand's **grouping parens** instead
(`(⏎\tx // c⏎) as A`), which is the only position that expresses it. See
[`as`/`satisfies` operand, postfix operand](./conformance_prettier_ts_comments.md#comment-relocation).

The indent is tsv's own layout choice; prettier handles each site differently — it
relocates the comment (into braces/parens, after `from`/`as`/`;`), floats it past
`;`, keeps the continuation **flush**, or drops the comment onto its own line. So
this rule is a deliberate `_prettier_divergence` everywhere it bites: where prettier
**indents** the declarator (`const`/`let`/`var` keyword→declarator) it agrees, a
regular fixture; the multi-member union after `:` is a divergence (prettier drops the comment
onto its own line). The payoff is
internal consistency: every forced continuation reads the same regardless of which
construct the comment split.

### Authored breaks in value position

The complement of [§Uniform Forced-Continuation Indent](#uniform-forced-continuation-indent),
and the rule that decides when that one applies at all. A **line** comment *forces* a
break — `//` runs to end-of-line, so the tail cannot stay on the line, and the only
question left is how far to indent it. A **block** comment forces nothing: `x = /* c */ y`
is legal on one line, so a break after `/* c */` is the author's, not the comment's.

**tsv reflows an unforced break in value position.** A line break between a value gap's
head and its value carries no meaning tsv preserves — it is ordinary layout, and the TS
printer decides layout by width. This holds uniformly across every value position:
`const`/`let`/`export const` `=`, `type =`, `export =`, `export default`, assignment
expressions, class-property initializers, object-literal values, parameter defaults,
arrow bodies, `:` annotations, return types, `satisfies`, and `as`.

Prettier preserves the break at some of these sites and reflows it at others, so this is a
deliberate divergence wherever prettier happens to preserve. The payoff is the same as the
forced-continuation rule's: one answer regardless of which construct the comment sits in.

These comment shapes are **outside** this rule, because their break is not unforced layout —
they hang the value, and the gate is the shared `comment_hangs_next`:

- A **line** comment forces the break (`//` runs to end-of-line), so the value drops to a
  continuation indented one level — [§Uniform Forced-Continuation
  Indent](#uniform-forced-continuation-indent).
- A **multiline** block the author broke after (`kw /* …⏎… */⏎v`) hangs the value; one whose
  value shares its closing line (`kw /* …⏎… */ v`) stays inline, the way prettier keeps it.
  The comment cannot print flat, so the break after it is its own, and an author blank there
  survives with it (`= /* x⏎y */⏎⏎v`) at every value position — the declarator and assignment
  `=`, the type alias, an arrow body, the annotation `:` and the return type alike —
  [value_leading_multiline_comment_blank](../tests/fixtures/typescript/syntax/comments/value_leading_multiline_comment_blank/).
  The same comment on its **own** line before a type that fits drops the type below it too,
  rather than gluing it to the comment's closing line —
  [type_value_own_line_multiline_comment](../tests/fixtures/typescript/syntax/comments/type_value_own_line_multiline_comment/).
- A block glued to the head and broke after, followed by a comment that **owns its line**
  (`= /* c1 */⏎/* c2 */⏎v`): the later comment forces the break, and the earlier one's break
  goes with it, so the whole run hangs below the head (`=⏎/* c1 */⏎/* c2 */⏎v`) and an author
  blank after `c1` survives — at the assignment `=`, the spread `...`, an arrow body and the
  type alias as at the declarator —
  [value_leading_run_own_line_second_comment](../tests/fixtures/typescript/syntax/comments/value_leading_run_own_line_second_comment/).

A **blank line** inside the gap **yields with the break**. `A = /* c */⏎⏎1` formats to
`A = /* c */ 1`, the same fixed point as the single-newline authoring. This is not a second
rule but a consequence of the first: a blank line is a property of a line break, so once the
break is judged unforced and reflowed there are no longer two lines for the blank to
separate. Elsewhere tsv treats a blank line as Tier-1 authoring intent and preserves it —
that still holds, and it is what decides this case rather than contradicting it. The blank
survives exactly where the break survives, which is the **own-line** authoring
(`= ⏎/* c */⏎⏎v`): there the comment does occupy its own line, the break is forced, and both
the break and the blank are kept. An author who wants the blank writes that form.

Neither side of that moves with the **value**. A value that breaks by **width** renders the
break but does not force it, so the blank authoring still lands on the single-newline
authoring's fixed point — the comment own-line under the operator, the value re-fitting below
(`=⏎/* c */⏎v`) — rather than on a third form of its own
([value_leading_comment_blank_width](../tests/fixtures/typescript/syntax/comments/value_leading_comment_blank_width_prettier_divergence/)).
A value with a **hard** break of its own (a preserved-expanded object, a function body) does
force it, and there the blank survives with the break, prettier's form too. The same holds
for a run whose last comment is glued to the value and an earlier one broke
(`= /* c1 */⏎/* c2 */ v`): the break lives between the two comments, and it renders — or
collapses — exactly as a break before the value would. When that glued comment is
**multi-line** (`= /* c1 */⏎/* c2⏎*/ v`) the break is forced whatever the value does, since a
comment spanning lines cannot share the line of one that broke before it, so the blank survives
there too, and the value keeps its own layout below the comment. The **inverse** run reads the
same way — a multi-line block the author GLUED ahead of a single-line one and then broke after
THAT (`= /* c1⏎d1 */ /* c2 */⏎v`) — because the rule is the RUN's, not one comment's: any
multi-line block in a broke-after run cannot print flat, so every separator the author broke
opens and the value drops below the run's closing line, with an author blank there surviving as
above. A per-comment reading answers no at both halves — the first is glued, the second
single-line — and welds the value onto the run's line. Evidence at every head gap, bare and
inside a redundant paren shell that strips into one:
[head_paren_shell_glued_run_broke_after_multiline_block_comment](../tests/fixtures/typescript/types/head_paren_shell_glued_run_broke_after_multiline_block_comment/),
a MATCH fixture — the form is prettier's own fixed point. At a keyword→value gap that
forced break takes the continuation indent
([§Uniform Forced-Continuation Indent](#uniform-forced-continuation-indent)).

The rule holds at every value gap whose own-line authoring **hangs** the comment (the
initializer family: declarator, class property, object value, enum member, and the `=`/`:`
gaps that share their emitters).

**The converse holds in a forced continuation, on both sides of the separator.** Where the
break *is* forced — every site of [§Uniform Forced-Continuation
Indent](#uniform-forced-continuation-indent) — an authored blank inside the gap survives with
it, whether it sits between two comments or between the last comment and the tail
(`const e // c1⏎⏎\t// c2⏎\t= 1`). This is the same sentence as above read forwards rather than
backwards: the blank survives exactly where the break survives, and a `//` can only end its
line. It is one answer across the family's emitters — the forced-continuation run
(`build_trailing_comments_hang_next`, via `build_continuation_indent`), the declaration-header
run (`build_header_comment_run`), and the prefix-keyword operand seam
(`append_keyword_value_line_comments`) — each reaching the shared
`push_blank_preserving_hardline` off the physically-next-comment anchor (`blank_scan_end`), so
gate and emitter cannot answer differently. Prettier **agrees** wherever it leaves the run in
the gap (declaration header, `:`→type annotation, prefix type-operator operand, callee→empty
argument list, type-parameter `extends`), differing only in the continuation indent already
cataloged there; it drops the blank where it **relocates** the run out of the gap entirely —
past the `=` at a binding initializer or default, to end-of-line at a property signature — so
the drop there is incidental to the relocation rather than a considered answer.
Cataloged at
[continuation_blank_between_comments](../tests/fixtures/typescript/syntax/comments/continuation_blank_between_comments_prettier_divergence/).

⚠️ **One exception, at the operator→value gaps.** After a `//` that trails a declarator,
assignment or for-init `=` (`const a = // x⏎⏎b`), prettier drops the blank *without* moving
the comment, and tsv drops it too
([multi_block_comment_after_eq](../tests/fixtures/typescript/declarations/variable/multi_block_comment_after_eq/));
the object property's and import attribute's `:` share that partition
(`build_operator_line_comment_hang`) and its answer. After a same-line **block** whose break a
`//` below it forces (`const a = /* x */⏎⏎// y⏎b`) the blank survives, as prettier keeps it —
[operator_value_forced_break_blank](../tests/fixtures/typescript/syntax/comments/operator_value_forced_break_blank_prettier_divergence/).
The keyword→value gaps keep the blank after a trailing `//` as well; the two families part on
that one cell.

The import/export header family takes the same rule, and the reason is **not** a
comment-position question: `gap_comment_continuation_tail` must consult its gate rather than key
the choice on line-vs-block alone, because `comment_hangs_next` — the shared keyword→value rule
its `export default` / `export =` siblings use — says a single-line block collapses from *any*
authored position. Routing the emitter through that gate is what makes every header gap
idempotent, `export * from` included (the one header gap that would otherwise preserve the break,
for want of the same collapse). That is the family's rule: ask the gate,
don't re-derive the answer at the call site — which is why the `await`→operand and
`new`→callee gaps route their whole run through `append_keyword_value_line_comments` rather
than choosing a separator of their own.

Prettier is split here and not along tsv's line: it preserves the blank for a declarator and
an object value while collapsing it (with a relocation) for a class property, a parameter
default, and an enum member. Neither tool follows the other, so prettier is not the tiebreak;
the rule above is tsv's own, and it is a deliberate divergence wherever prettier preserves.

One site deliberately keeps a blank the rule would drop: a **conditional branch** — the
expression ternary's (`a ? /* c */⏎⏎b`, via `comment_followed_by_blank`) and the
conditional type's (`T extends U ? X : /* c */⏎⏎Y`, via the branch-gap run's blank arm)
alike — where the blank is itself a break trigger because prettier breaks on it too. There
the break survives, so the blank does — consistent with the rule, by a gate that forces
the break rather than an exception to it.

The rule is scoped to **value gaps** (head→value: `=`, `:`, `as`, a keyword). The
*pre*-separator gap (key→`:`, name→`=`) is governed by the trailing-position corollary in
[§Comment Position Philosophy](#comment-position-philosophy) instead — its unforced breaks
collapse the same way, because the comment there trails the head rather than leading the
value, and an authored blank line after the comment yields with them
(`a /* c */⏎⏎: number` → `a /* c */ : number`; prettier keeps that blank at a parameter
and a binding and drops it at a class property and a type-literal member — pinned at every
head→`:` site by
[key_colon_blank_block_comment](../tests/fixtures/typescript/syntax/comments/key_colon_blank_block_comment_prettier_divergence/)).
The two shapes outside this rule are outside it there too: a **line** comment takes
the continuation indent, and a **multiline** block the author **broke after** keeps its
break — the separator + tail drop to the continuation line (the Pre-separator
multiline-block entry in [§Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation)) — so the broke-after
distinction survives on both sides of the separator.

A declaration's **head→body `{`** gap is the trailing-position corollary read where the
tail is a body brace, and takes all three answers unchanged: a single-line block collapses
onto the head line with `{` hugging it, and a line comment or a broke-after multiline block
drops `{` to its own line. The one adaptation is the indent — the brace lands **flush** with
the head rather than continuation-indented, because it owns the indent level beneath it and
must stay aligned with its `}`. It is one answer across every braced-body declaration
(function declaration and expression, class method, getter/setter, constructor, object
method, class, interface, `enum`, `namespace`/`module`), reached through the shared gate
rather than re-derived per emitter — the three
[declaration head→body entries](./conformance_prettier_ts_comments.md#comment-relocation)
catalog what prettier does instead. A **list** gap
is governed by ordinary blank-line preservation instead — a blank between two list items is
authoring tsv keeps, so the blank below a comment ending an array element's comma line
survives
([arrays/element_after_comma_block_stranded](../tests/fixtures/typescript/expressions/arrays/element_after_comma_block_stranded_prettier_divergence/)).
The printer names the split as the two leading-run modes `AdjacentValueGap` and `Adjacent`.

Distinct from all of the above: a comment prettier **relocates** across the gap (`enum`
`A = /* c */⏎1` → `A /* c */ = 1`; binary `b + /* c */⏎c` → `b /* c */ + c`) is a
comment-*position* divergence, governed by [§Comment Position
Philosophy](#comment-position-philosophy), not by this rule.

### Authoring Convergence Philosophy

**The question every whitespace rule in this document is an answer to.** Each language tsv
formats carries an equivalence relation the formatter did not choose: CSS Syntax 3 says the
whitespace around a combinator is not part of the selector; Svelte's `clean_nodes` deletes a
fragment's edge whitespace before anything renders; ECMAScript never sees a line break between
`{` and a property. For any set of source spellings the language itself declares to be **one
document**, a formatter must decide how many outputs it keeps. Two goods are in tension and
only one can win per site:

- **Convergence** — every spelling of one document reaches one form, so a document has a
  canonical shape and an edit cannot silently change it.
- **Authorship** — a render-free run may be the only place a distinction the author drew can
  live, and a weld is unrecoverable: once every spelling collapses to the same output, no later
  pass can tell which one was written.

**The stance.** *When the language declares two spellings to be one document, tsv emits one
form for both — unless the spelling it would discard is the only carrier of an authoring signal
tsv has separately decided to honor.* The default is convergence; every hold is an
**enumerated exclusion**, and the exclusion set is small, per-language, and listed below.

**Prettier's counter-position, stated once here rather than case by case.** Prettier keeps one
stable form per authoring at a render-free position. It is idempotent on each — none of this is
a prettier bug — so the number of fixed points a document has under prettier is the number of
ways it can be written. `<span><b>a</b></span>` authored hugged, spaced and newline-broken is
three prettier forms and two tsv forms (the space converges onto the hug; the newline is held as
the air request below); `--x:;` / `--x: ;` / `--x:     ;` is three prettier forms and one tsv
form. That is the whole of the disagreement,
and it is why so many entries in the per-language catalogs carry `prettier_variant_*` files
rather than an `output_prettier.*`: the divergence is one of **normalization**, not of layout.
Where prettier's per-authoring form is additionally non-idempotent, the entry is `◆prettier_bug`
instead and the [Prettier bug index](#prettier-bug-index) carries it.

**The doctrine is not whitespace-only, though this document's instances are.** It has exactly one
non-whitespace instance, and it produces no catalog entry because both formatters converge:
`a ?? b ?? c` and `a ?? (b ?? c)` are one document — prettier says so by *rebalancing* the tree at
parse time (`rebalanceLogicalTree`), tsv by reading a rebalanced view per rule
(`BinaryExpression::rebalanced_right`). Outside an open type-argument region (item 8 of the
[remainder](#the-dual-stable-remainder-enumerated)) there is no held spelling and so no dual-stable
remainder: a redundant paren carries no authoring signal either formatter honors. (Non-whitespace
spellings are held per authoring all the same, and not as layout signals: a clarity paren pair, for
soundness, and a class field key's quotes, by a rule keyed on the position — items 8 and 9 of the
[remainder](#the-dual-stable-remainder-enumerated).) What there is instead is a standing gate, since
a rule left on the raw `binary.right` is invisible on every paren-free authoring — [audits.md
§Paren-Authoring Independence](./audits.md#paren-authoring-independence-audit-parenaudit).

**The tag for this stance is `◆stable_quirk`**, and it is distinct from `◆design_choice` on an
axis worth naming: `◆stable_quirk` is a **convergence-count** disagreement (prettier holds a form
per authoring, tsv holds one), `◆design_choice` a **representative** disagreement (both hold one
form and choose differently). Many Svelte whitespace rules are **both** at once — tsv converges
the authorings *and* places the result's breaks differently (an element moved whole to a fresh
line where prettier opens it at the end of a text line, a sibling `>` dangled where prettier opens
the element's content) — which is why they read as one entry.

⚠️ **The tags are not this section's index, and cannot cheaply become one.** They are used on the
bullet-list catalogs and are largely absent from the prose-form ones — most of the Svelte
catalog's divergence fixtures and nearly all of the comment catalog's carry no `◆reason` at all, by the
same design the [Reasons tsv Differs](#reasons-tsv-differs) note already states for
`◆comment_preservation`. So `grep ◆stable_quirk` finds the CSS instances and almost none of the
Svelte ones — including the flagship
[inline_boundary_whitespace](../tests/fixtures/svelte/elements/inline_boundary_whitespace_prettier_divergence/),
which is untagged. **This section is the index**; the tag is a hint. Two Svelte entries that are
convergence-count claims currently carry only `◆design_choice` — the authored-newline-after-a-
closing-tag rule and the space-only section-boundary trim — and should gain `◆stable_quirk` when
next touched.

#### Three warrants, and they are not interchangeable

What makes convergence legitimate at a site is a source **outside** tsv saying the spellings are
one document. That source differs per language, and so does how much is left for tsv to decide:

| language | who supplies the equivalence | who supplies the canonical form | what is left to taste |
| --- | --- | --- | --- |
| CSS | the spec (Syntax 3 tokenization, "not significant here") | often the spec too (CSS Variables 1 mandates `--x: ;`) | little — see [CSS §Empty custom-property value](./conformance_prettier_css.md#css-values) |
| TypeScript | the grammar (no significant whitespace) | prettier, and tsv follows it | one held whitespace signal: the object literal's `{`→first-property newline |
| Svelte | the **compiler** (`clean_nodes`), not the spec | **nobody** | everything — hence the exclusion set |

**Svelte is the hard case, and that is structural rather than accidental.** `clean_nodes`
deletes a fragment's boundary run and collapses an inter-sibling run to a single space, so it
tells tsv that space, tab, newline and (at a boundary) nothing at all are one program — and then
stops. It names no preferred spelling, and no other authority does either. So at every such site
tsv *must* pick, the pick is not derivable from the render, and the argument for a hold has to be
made on its own terms. Read the Svelte catalog's whitespace rules as a single decision procedure
spending that licence, not as a list of independent quirks — [§Svelte: Inline content
block-style](./conformance_prettier_svelte.md#svelte-inline-content-block-style) is where it is
worked out.

**A render-free licence licenses two incompatible actions, and only one may be taken.** Where the
compiler deletes a run, *trimming* it and *breaking* it are both render-correct — and doing both
is a period-2 cycle, not a compromise (`<svelte:body … />b` trims to the glued form, whose next
pass re-breaks it). F1 forces the choice; it does not make it.
The hoisted-node family is where that shows most sharply: a declaration tag and a `{#snippet}`
spend the licence on the break and take their own line, while `{@debug}` and a `<title>` beside
text spend it on the trim — [§Svelte: Inline content
block-style](./conformance_prettier_svelte.md#svelte-inline-content-block-style).

#### In Svelte the doctrine reduces to one axis

Across every fragment site, the three whitespace spellings do **not** each get their own answer:

- **space ↔ tab — always converge**, at every site, in every container, for every neighbour kind.
  No exception outside `<pre>` / `<textarea>`. A rule that lets these two part is a bug against
  the compiler's rule 1, not a divergence from prettier ([inline_separator_tab](../tests/fixtures/svelte/elements/inline_separator_tab_prettier_divergence/)).
- **hug ↔ space** — converge at a **content boundary**, where the compiler deletes the run
  ([inline_boundary_whitespace](../tests/fixtures/svelte/elements/inline_boundary_whitespace_prettier_divergence/));
  never between **siblings**, where the run's *presence* is render-significant and gluing is a
  different document.
- **newline ↔ space** — the only live axis, and the entire exclusion set below lives on it.

So "does tsv converge here?" is, in practice, always the single question **when does an authored
newline count?** — and the answer is: by default it does not, except in the enumerated cases.

#### Forced exclusions vs taste exclusions

These read identically in the per-language prose today and they are **not the same kind of
claim**. A forced exclusion is one where the converging alternative does not have a fixed point
at all: taking it produces a document that formats to one form and reformats to another, so
there is nothing to decide. A taste exclusion is one where both behaviors are stable, render
alike, and lose nothing mechanical — tsv holds because it has decided the discarded spelling
carries meaning. **Only a taste exclusion can be re-litigated.** When adding or changing an
entry, say which it is.

| exclusion | kind | why |
| --- | --- | --- |
| `<pre>` / `<textarea>` content | **not an exclusion at all** | the spellings are not one document — the run renders |
| an inter-sibling run's *presence* (glued never split) | **forced by render** | breaking injects a rendered space |
| hoisted trim vs hoisted break (only one) | **forced (F1)** | taking both is a 2-cycle |
| body-expand keyed on width, never on head-wrap | **forced (F1)** | the welded body reflows at the head's end column |
| a flowing newline emitting the space arm verbatim | **forced (F1)** | a parallel form is re-read as flowable next pass |
| two boundaries on one element resolving outside-in | **forced (F1)** | the fused measurement reads a column its output deletes |
| every reader of "did the author break this content?" sharing one answer | **forced (F1)** | a reader left out re-reports the break the fill just wrote |
| a **blank line** (Tier-2) | **taste** | preserved as an authoring signal *independent of render* |
| a **comment**'s own two boundaries | **taste** | the price [§Comment Position Philosophy](#comment-position-philosophy) is already paid for |
| a **`<br />`**'s own two boundaries | **taste** | the source newline mirrors a rendered break; prettier agrees |
| a **prose-free / one-word label** run | **taste** | a fill needs a phrase to reflow into; measured against the corpus |
| **content-boundary air** (the Tier-2 air request) | **taste** | want air, author multiline |
| `{@debug}` taking the trim where a declaration takes the break | **taste** | a transient aid is welded out of the way of the code it inspects |

⚠️ **Nothing in tsv's current output distinguishes the two columns.** Every held pair below is
render-identical *and* individually F1-stable — that is what "dual-stable" means. The forced ones
are forced only in the **counterfactual**, which no gate evaluates and no reader can reconstruct
from the output. That is the reason this column has to be written down rather than inferred.

#### The dual-stable remainder, enumerated

These are the documents tsv deliberately gives more than one fixed point. Everything not listed
here converges.

1. **Content-boundary air (Tier-2).** An authored newline at a fragment's content boundary holds
   the multiline form beside the collapsed one — [inline_boundary_air](../tests/fixtures/svelte/elements/inline_boundary_air/).
   The **arity** and the **content kinds** that qualify are per fragment family:

   | fragment | air arity | text-only content |
   | --- | --- | --- |
   | inline element, component | both boundaries | denied — width alone decides |
   | block element | the leading boundary alone | denied — width alone decides |
   | block body (`{#if}` / `{#each}` / `{#key}` / `{#await}` phases / `{#snippet}` / every branch) | **either boundary alone** | **granted** |

   ⚠️ The third row is stated in **two vocabularies and one place**, which is why it reads as
   missing. Its *arity* is the block catalog's "hug is all-or-nothing" rule — a one-sided weld
   normalizes to the fully expanded form, pinned from both sides by
   [if/hugged_boundary_convergence](../tests/fixtures/svelte/blocks/if/hugged_boundary_convergence_prettier_divergence/)'s
   `unformatted_ours_head_weld` / `_tail_weld`, where prettier holds a form per authoring. Its
   *content eligibility* — a text-only body grants air where a text-only **element** is glued
   regardless — is the one place the two fragment families answer this question differently, and
   is pinned by [boundary_air_text_content](../tests/fixtures/svelte/elements/boundary_air_text_content/),
   which holds the content kind fixed against the family. ⚠️ On that split **prettier agrees with
   tsv on both sides** (`<div>⏎text⏎</div>` collapses, `{#if c}⏎text⏎{/if}` holds), so it is not a
   divergence and not a bug — but neither formatter records an argument for it, so it is inherited
   rather than reasoned, and the fixture exists so that changing it would be a decision rather
   than an accident.
2. **A comment's own two boundaries**, held on each side independently, so all four newline
   authorings of `text <!-- c --> text` are fixed points — [inline_separator_comment_newline](../tests/fixtures/svelte/elements/inline_separator_comment_newline/).
3. **A `<br />`'s own two boundaries**, on the same terms — [void_br_newline](../tests/fixtures/svelte/elements/void_br_newline/).
4. **A prose-free or one-word-label run's authored lines** — [inline_sibling_newline_label_hold](../tests/fixtures/svelte/elements/inline_sibling_newline_label_hold_prettier_divergence/).
5. **An authored blank line**, everywhere it bounds two nodes — [declaration_blank_line](../tests/fixtures/svelte/tags/declaration_blank_line/),
   [body_blank_break](../tests/fixtures/svelte/blocks/body_blank_break_prettier_divergence/).
   The one place a blank is *not* held is the hoisted-edge trim, which deletes the run that would
   have carried it — [hoisted_boundary_convergence](../tests/fixtures/svelte/blocks/hoisted_boundary_convergence_prettier_divergence/).
6. **A control-flow block's own line**, which is a consequence of a missing whole-unit drop for a
   glued block rather than a property of blocks — the flow rule's exclusion list in
   [§Svelte: Inline content block-style](./conformance_prettier_svelte.md#svelte-inline-content-block-style)
   states what admitting them is gated on.
7. **TypeScript: the object literal's `{`→first-property newline**, the one Tier-2 newline tsv
   keeps outside Svelte, inherited from prettier's fixed `objectWrap: "preserve"` —
   [objects/multiline_source](../tests/fixtures/typescript/expressions/objects/multiline_source/).
   Arrays, call arguments, parameters, patterns and import lists all converge.
8. **TypeScript: authored pairs in an open type-argument region.** A `(`
   the printer invents there can turn two comparisons into a generic call, so tsv never adds
   that pair and keeps one the author wrote. The rule reads which `<` regions are open, a
   superset of what any parser's list grammar takes, so it also reaches comparisons the pair
   could not have harmed — `a < b && c > await d` and `a < b && c > (await d)` are both fixed
   points. Not an authoring signal tsv chose to honor: the cost of a key that errs on the
   sound side. The same key keeps an authored pair around a non-last comma-list element holding a
   `<` / `<<` when a later sibling holds a flagged closer: `f((a < b), c > d)` and `f(a < b, c > d)`
   are both fixed points. No pair is invented on a bare element. The pair around a node holding the
   closer is kept the same way (`f(a < b, (c > d) && e)` beside `f(a < b, c > d && e)`), and so is
   one inside a chain of one logical operator, which converges everywhere else
   (`f(a && (b && c < d), e > g)` beside `f(a && b && c < d, e > g)`). From such an element to the
   closer, a pair the author wrote behind `typeof` or a unary `-` stays too, so where a later token
   already ends the type both spellings are fixed points: `f(a < b, typeof (c) === 's', d > e)`
   beside `f(a < b, typeof c === 's', d > e)`, `f(a < b, -(c), d > e)` beside `f(a < b, -c, d > e)`.
   So does one around a member's object: `f(a < (c).d(), e > f)` beside `f(a < c.d(), e > f)`.
   The same holds inside one comparison chain whose right operand holds a flagged closer:
   `(f < A) < C >> t` beside `f < A < C >> t` —
   [conformance_prettier_ts.md §TypeScript (Relational chain type-argument parens)](./conformance_prettier_ts.md),
   [relational_region_inner_gt_clarity_pair](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_clarity_pair_prettier_divergence/),
   [relational_sibling_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_prettier_divergence/),
   [relational_sibling_authored_pair_logical_chain](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_logical_chain_prettier_divergence/),
   [relational_region_closer_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_prettier_divergence/),
   [relational_region_prefix_shell](../tests/fixtures/typescript/expressions/binary/relational_region_prefix_shell_prettier_divergence/),
   [relational_region_member_shell](../tests/fixtures/typescript/expressions/binary/relational_region_member_shell_prettier_divergence/),
   [relational_chain_shift_region_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_chain_shift_region_authored_pair_prettier_divergence/).
9. **TypeScript: a class field key's quotes.** `'a' = 1` and `a = 1` are both fixed points, as
   are the two spellings of every other field form. For an annotated instance field with no
   initializer the pair is not one document at all — tsc's `strictPropertyInitialization` check
   reads a string-named field and an identifier-named one differently — so there nothing is
   held. Where the check does not reach (an initialized, optional, definite, `static`, ambient
   or `abstract` field) the two spellings are one program and tsv keeps both anyway: a **taste**
   exclusion, the cost of a rule keyed on the position rather than on the checker's reach.
   Prettier holds the same pair for a plain field and converges an auto-accessor, an abstract
   field and any field in a Svelte template expression onto the bare spelling —
   [conformance_prettier_ts.md §TypeScript (Class field key quotes)](./conformance_prettier_ts.md),
   [field_key_quoted](../tests/fixtures/typescript/declarations/class/field_key_quoted/),
   [field_key_quoted_accessor_abstract](../tests/fixtures/typescript/declarations/class/field_key_quoted_accessor_abstract_prettier_divergence/).

#### What enforces this, and where the enforcement is blind

[`authoring:audit`](./audits.md#authoring-independence-audit-authoringaudit) is the gate: it
re-spells each boundary and asks whether the authorings reach one tsv fixed point. Three blind
spots bound what a green run means, and all three are structural:

- **It grades only half the doctrine.** The audit fails on **non-idempotency** alone. A site that
  settles on two fixed points is bucketed `diverge (dual-stable)` and **never fails the run**, and
  that bucket carries no ratchet file — so every sanctioned hold above and every accidental one
  land in the same ungraded pile, indistinguishable, and a new split can appear without any gate
  moving. The bucket is a substantial fraction of all probed sites, not a rounding error.
- **It never mutates structure, so it sees only shapes the corpus already holds.** The gate scans
  `tests/fixtures` only. A rule that decides whether to *force* a break is invisible to it and to
  F1 alike whenever the already-broken authoring is a fixed point either way — only the **hugged**
  authoring discriminates, and if no fixture is hugged there, nothing looks.
- **It varies spelling at one width.** Rules keyed on column 100 are reached by
  [`razor:audit`](./audits.md#print-width-razor-sweep-razoraudit) instead, and only for the two
  properties that sweep grades.

`render:audit` and the fixture validator's render-equivalence check are what keep the *licence*
honest — that the re-spellings really are one document. ⚠️ `ast_diff --render` is **not** a
substitute: its normalizer implements Svelte's three published whitespace rules and knows nothing
about the `clean_nodes` hoist, so it reports a whitespace change beside a hoisted node as
semantic. Reach for `canonical_compile` or `render_compare` when triaging that class.

#### State the rule, then the consequence — in that order

A rule in this family is reachable through more than one emitter (a whitespace-only separator
between two non-text siblings, and a content text's own edge run, are different code paths asking
the same question). The catalogs must say which sentence is the **rule** and which is a
**consequence of where the code happens to ask it**, because a reader who generalizes the wrong
one derives a different set.

The worked instance is the hoisted-edge trim. The rule is *a node that owns its own line keeps
it*, asked of **both** ends of the run. The consequence is that a `<title>` beside a text sibling
still trims — that boundary is reached through the content-text path, which asks only whether it
is at the fragment's content edge and never asks the hoisted node's kind. Read as a principle,
"a `<title>` owns its line" predicts a hold in both shapes; read as an emitter, only the sibling
shape holds. Both readings agree with the code today **only because** the catalog's phrasing is
narrowed to "owns a line *among sibling elements*" — a scope clause derived from the emitter, not
from the principle. Say so where it is written: [hoisted_boundary_sibling_kinds](../tests/fixtures/svelte/blocks/hoisted_boundary_sibling_kinds_prettier_divergence/)
pins the sibling half and [hoisted_boundary_convergence](../tests/fixtures/svelte/blocks/hoisted_boundary_convergence_prettier_divergence/)
the content-text half.

### Print Width Philosophy

**Prettier treats `printWidth` as a soft target.** Lines may exceed it in various edge cases (fill algorithm boundaries, block expressions, template literals, certain constructs that "don't look good" when wrapped).

**tsv treats `printWidth` as a hard limit.** If content exceeds 100 characters, tsv breaks it when possible. This is a deliberate design choice affecting many divergences in this document:

- Block expression conditions (`{#if}`, `{#each}`, etc.) with logical operators
- Template literal interpolations
- Fill algorithm edge cases (101-char boundaries)
- Various "short expression" tolerances

The benefit: predictable output that respects the configured line length. The tradeoff: some constructs may break where Prettier would keep them inline.

**"When possible" has systematic exceptions.**

*Whitespace-sensitive content.* Inside `<pre>` / `<textarea>` a line break *is* content, so print width yields to render semantics and an over-width line stands — those elements never reach the shared layout analysis (see [§Svelte: Inline content block-style](./conformance_prettier_svelte.md#svelte-inline-content-block-style)). Both formatters agree the *content* never re-wraps; the plain overflowing fill is pinned by [fill_tail_after_expr_pre_long](../tests/fixtures/svelte/elements/fill_tail_after_expr_pre_long/), whose two cases are the same overflowing fill in a `<pre>` and a `<textarea>`, and both formatters leave it intact. Where the over-width line carries a welded run with a tag in it, both find the one render-free break *inside tag syntax*: a closing tag whose content ends on a visible byte splits and dangles its `>` (`…<b>welded</b⏎\t>tail …`) to duck under printWidth — the whitespace-sensitive family's own delimiter rule (each delimiter reads its content edge; see [ws_sensitive_head_content_edges](../tests/fixtures/svelte/elements/ws_sensitive_head_content_edges/)), not the inline-content dangling tsv declines elsewhere. One end tag is exempt from that break: a nested `<script>` / `<style>`'s closing tag never splits, because Svelte ends a nested raw-text body at the first literal `</script>` / `</style>` — `</script⏎>` does not parse, and beside a second element of the same name it merges the two. The break moves to the element's opening `>` instead, when its body opens on a visible byte (on whitespace, neither delimiter moves and the line stands over-width) — [pre_raw_text_close_long](../tests/fixtures/svelte/elements/pre_raw_text_close_long_prettier_divergence/), cataloged in [conformance_prettier_svelte.md §Svelte: Elements](./conformance_prettier_svelte.md#svelte-elements). At exactly 100 columns the run stays intact and an authored dangle rejoins, on both formatters: [ws_sensitive_welded_dangle_long](../tests/fixtures/svelte/elements/ws_sensitive_welded_dangle_long/).

*A `{tag}` welded to a preceding word* is an instance of the rule, not an exception. When a `{expr}` / `{@html}` / `{@render}` tag is glued to the end of a text word with no whitespace (`… tsv is ~{ratio}`), the word and its tag are the **smallest welded unit**: they share one fit check, and when the pair does not fit, tsv breaks at the whitespace boundary *before* the word — the pair travels to the fresh line together, holding ≤ 100. Prettier keeps the tag *outside* the text fill, so its fill never sees the tag's width and never breaks before the word it is welded to: the word stays put and the tag rides past printWidth after it — a cataloged divergence, pinned by [fill_glued_tag_travel_long](../tests/fixtures/svelte/elements/fill_glued_tag_travel_long_prettier_divergence/) (the exact 100/101 boundary, a spaced follower packing after the traveled pair, a tag whose expression must break — the pair travels first and the expression breaks internally on the fresh line — and a conditional tag at the same boundary, which stays flat on the fresh line at 101 where prettier opens it mid-line). Breaking *between* the word and the tag is never an option — the glued boundary is render-significant. A tag *separated* from the preceding word by whitespace breaks before the tag itself ([fill_break_before_expr_long](../tests/fixtures/svelte/elements/fill_break_before_expr_long_prettier_divergence/)): there the whitespace boundary sits *directly before the tag*, and tsv breaks it (its hard limit outranks prettier, which overflows to 101). That boundary measures the tag as a **whole flat unit**, so a spaced tag whose expression itself must break travels the same way: it starts on the fresh line — collapsing flat there when it fits, breaking internally there when even a full line cannot hold it — and never opens mid-line at the end of the text line (the wide-element drop's tag analog). Prettier's boundary measurement stops at the expression's first internal break, so it keeps such a tag on the text line and opens it mid-line — a stable form the travel fixtures pin as a `prettier_variant_midline`, while prettier also keeps tsv's traveled form, making the divergence one of normalization (`fill_expr_travel_boundary_long` pins prettier's width overflow as `output_prettier` instead). Pinned by [fill_spaced_tag_travel_long](../tests/fixtures/svelte/elements/fill_spaced_tag_travel_long_prettier_divergence/) (the exact 100/101 pack/travel boundary, plus travel-and-collapse and travel-then-break-internally), [fill_expr_travel_continuation_long](../tests/fixtures/svelte/elements/fill_expr_travel_continuation_long_prettier_divergence/) and [fill_expr_travel_middle_long](../tests/fixtures/svelte/elements/fill_expr_travel_middle_long_prettier_divergence/) (text and further tags flowing after the traveled tag), [fill_expr_travel_middle_before_long](../tests/fixtures/svelte/elements/fill_expr_travel_middle_before_long_prettier_divergence/) (a second wide tag mid-run after it, which takes the same boundary break — travelling whole and breaking internally on its own line), and [fill_expr_travel_boundary_long](../tests/fixtures/svelte/elements/fill_expr_travel_boundary_long_prettier_divergence/) (the continuation line's own width boundary). The rule is uniform over runs holding **multiple** breakable expression tags ([fill_multi_expr_travel_long](../tests/fixtures/svelte/elements/fill_multi_expr_travel_long_prettier_divergence/)): every welded unit shares one fit check, a unit that fits at its position stays flat, and the first that does not travels whole — no expression is torn open while a whitespace boundary could still absorb the overflow. Text *following* a leading tag packs under the same limit — the fill's leading `line` is measured together with the word it stands before, so a word joins the tag's line only while the line holds ≤ 100, where prettier packs one word past the limit ([fill_leading_tag_pack_long](../tests/fixtures/svelte/elements/fill_leading_tag_pack_long_prettier_divergence/), the pack decision's own 100/101 boundary; contrast [fill_leading_line](../tests/fixtures/svelte/elements/fill_leading_line/), where the tag line sits at exactly 100 and both formatters break the leading line). A tag welded *onward* — into an **inline** element or component, glued text, or another tag — extends the unit through the weld, and the whole unit travels the same way (see [§Svelte: Inline content block-style](./conformance_prettier_svelte.md#svelte-inline-content-block-style), [inline_break_before_glued_long](../tests/fixtures/svelte/elements/inline_break_before_glued_long_prettier_divergence/) and [inline_welded_run_travel_long](../tests/fixtures/svelte/elements/inline_welded_run_travel_long_prettier_divergence/)); a tag glued to a following **block** element does not extend it — the block detaches to its own line regardless (render-free at a block boundary), so the weld survives only in the source and the measured unit stays the word+tag pair (the block-follower cases in inline_break_before_glued_long).

*A lone braced module list.* Two `{ … }` lists in the module grammar hold one line at any width, because breaking them buys a worse shape than the overrun: a **single named specifier** (`import { <name> } from '…'`, `export { <a> as <b> } from '…'`, either with a per-specifier or declaration-level `type`) and a **lone `type` import attribute** (`with { type: 'json' }`, the clause nearly every real import carries). Both formatters agree — these are Prettier's `canBreak` (`printModuleSpecifiers`) and `removeLines`-over-`isSingleTypeImportAttributes` (`printImportAttributes`) — so neither is a divergence; they are pinned by [imports/single_specifier_long](../tests/fixtures/typescript/modules/imports/single_specifier_long/), [exports/single_specifier_long](../tests/fixtures/typescript/modules/exports/single_specifier_long/) and [attributes_single_type_long](../tests/fixtures/typescript/modules/imports/attributes_single_type_long/). The rule is narrow on purpose and every way out of it restores ordinary width-driven breaking: a second specifier or attribute, a leading default/namespace binding, a non-`type` attribute key, a non-string attribute value, or a comment on the specifier / attribute (including one in a header gap, which Prettier attaches to the specifier — [type_keyword_comment_long](../tests/fixtures/typescript/modules/imports/type_keyword_comment_long_prettier_divergence/)).

*A test call's name.* `it` / `test` / `describe` and their member forms (`.only`, `.skip`, `.fixme`, `.step`, `test.describe.*`, plus `xit` / `fit` / `xdescribe` / …), called with a string or template name and a callback, keep their head on one line at any width — the name is an identifier a human reads, and wrapping it buys a worse shape while making every test in a suite taller. Both formatters agree (prettier's `isTestCall`, `utilities/test-libraries.js`), so this is not a divergence; it is pinned by [test_functions](../tests/fixtures/typescript/expressions/calls/test_functions/). **The head is the whole callee**, not just its name: the call's own type arguments ride it (`it<T>('…', fn)`, prettier's `typeArgumentsDoc` in the same branch), as does a comment in the callee→`<` gap — pinned by [test_call_type_arguments](../tests/fixtures/typescript/expressions/calls/test_call_type_arguments/), because a layout that assembles its own callee is exactly where they go missing. The rule is narrow the same way the module-list one is, and every way out restores ordinary width-driven breaking: an **optional** callee (`describe?.(…)`) is excluded outright ([test_functions_optional](../tests/fixtures/typescript/expressions/calls/test_functions_optional/)), as are a non-string first argument, a second that is neither a callback nor an Angular wrapper, a third argument that is not a numeric timeout, and any callee outside the pattern list — an ordinary call with the same shape breaks all its arguments out at 101, pinned at the exact boundary by [trailing_arrow_long](../tests/fixtures/typescript/expressions/calls/trailing_arrow_long/). The callback's own **parameters** ride the same rule, value and type alike: they are part of the head a reader takes in as one unit, and the line is already licensed to overrun, so breaking them buys a worse shape without restoring the limit. Prettier agrees, reaching it from the other side — its parameter printers ask `isTestCall` of the callback's *parent* (`print/function-parameters.js` `isParametersInTestCall`, `print/type-parameters.js` `isParameterInTestCall`). What goes flat is the **list**, never its contents: a single destructured parameter still expands on its own (`({⏎a,⏎b⏎}) => {}`), which both formatters reach through their hug path, and a line comment in the list, or a block comment on a line of its own, still opens it (a block comment sharing a parameter's line leaves it flat). Pinned by [test_functions_params](../tests/fixtures/typescript/expressions/calls/test_functions_params/). That licence belongs to the flat **layout**, not to the callee's name, and so lapses with it: when a call gives up the flat layout because a comment is attached to one of its arguments (in an argument gap, or directly before an arrow callback's `=>` or in its empty parameter list, where prettier attaches it to the arrow; prettier's `isTestCall` refuses such a call, and tsv follows it — [test_call_arg_comment](../tests/fixtures/typescript/expressions/calls/test_call_arg_comment/)), both halves of the argument fail — the name and the callback already sit on separate lines, and breaking the list now *does* restore the limit — so the parameters break at the ordinary 100/101 boundary like any other call's, value and type alike, in both formatters. Pinned at both boundaries by [test_call_expanded_params_long](../tests/fixtures/typescript/expressions/calls/test_call_expanded_params_long/). The **3-argument** form is narrower than the 2-argument one in both formatters — its callback must have a block body and at most one parameter — so `test('<long>', (a, b) => {}, 2500)` and `test('<long>', (a) => fn(a), 2500)` are ordinary calls that break every argument out and hold 100, pinned by [test_functions_timeout](../tests/fixtures/typescript/expressions/calls/test_functions_timeout/). An Angular wrapper (`async`, `inject`, `fakeAsync`, `waitForAsync`) stands in for the callback, and as the only argument of `beforeEach` / `beforeAll` / `afterEach` / `afterAll` it makes that a test call too. The wrapper stays on the head's line, but its callback's parameters break at the print width like any other function's: prettier's parameter printers look one call up, at the wrapper. Pinned by [test_call_angular_wrappers](../tests/fixtures/typescript/expressions/calls/test_call_angular_wrappers/) and [test_call_angular_wrappers_long](../tests/fixtures/typescript/expressions/calls/test_call_angular_wrappers_long/).

Everywhere else — the welded pair included — a line tsv *can* break is a line tsv *does* break.

## Prettier bug index

The fixture-pinned `◆prettier_bug` cases — where Prettier produces output that is non-idempotent, fails to re-parse, throws, or changes meaning, and tsv refuses to replicate. The catalogs carry more under the same tag than this index lists; grep `◆prettier_bug` for the full set in context.

**Cataloged** (pinned by a fixture oracle or marker):

- CSS URL-shaped custom-property value (`--a: https://a.fuz.dev/b`) — reads the `//` as an inline comment and moves the URL's tail out past the declaration's `;`; the output is not CSS and prettier's own parser throws on it (`Unknown word //a.fuz.dev/b`), so no fixed point exists — [colon_custom_property_url](../tests/fixtures/css/values/operators/colon_custom_property_url_prettier_divergence/)
- CSS escaped whitespace in a value (`50px\ ;`) — drops the escape's payload, stranding the `\` onto the `;` / `)` → output fails to re-parse; also splits an ident on an escaped `,` / `+`, and wraps a long value *inside* an escape — [escaped_whitespace](../tests/fixtures/css/values/escaped_whitespace_prettier_divergence/), [escaped_whitespace_long](../tests/fixtures/css/values/escaped_whitespace_long_prettier_divergence/)
- CSS `var()` fallback of a lone comma or ending in an escaped comma (`var(--a, ,)`, `var(--b, x\,)`) — deletes the comma, so `var(--a, )` substitutes nothing where the input substitutes a `,` token (a semantic change), and `var(--b, x\)` strands the `\` onto the closing paren → the `var()` never closes and the output fails to re-parse — [var_comma_fallback](../tests/fixtures/css/values/variables/var_comma_fallback_prettier_divergence/)
- CSS escaped whitespace ending an at-rule prelude (`@layer a\ ;`) — same, stranded onto the `;` → the at-rule never ends; alone the output fails to re-parse, in context two at-rules silently merge — [layer_escaped_whitespace](../tests/fixtures/css/at_rules/layer_escaped_whitespace_prettier_divergence/)
- CSS escaped whitespace ending a `url()` (`url(x\ )`) — same, stranded onto the url's closing paren → the token never terminates and the output fails to re-parse — [url_escaped_whitespace](../tests/fixtures/css/values/functions/url_escaped_whitespace_prettier_divergence/)
- CSS comma list ending in an empty element (`transition: a,,`, `linear-gradient(red,,)`, `--x: a,,`) — writes one comma too few, so its own next pass reads the element as gone and deletes it (non-idempotent); the shortened list is a **semantic** change — an invalid gradient the UA discards becomes a valid one that paints, and a custom property's substituted token sequence loses a token — [comma_trailing_empty_element](../tests/fixtures/css/values/lists/comma_trailing_empty_element_prettier_divergence/)
- CSS `-` at an operand position before a byte postcss's word scan swallows but no token production opens (`+-[a]`, `+-#a`, `+-~a`; the full fifteen-byte set is enumerated in the CSS catalog's entry) — not idempotent on its own pass-1 output: from a spaced authoring pass 1 glues the head `-` onto the member (`+- [a]` → `+-[a]`), and pass 2 re-reads the glued text as postcss's single word `-[a]` and spaces the `+` off it (`+ -[a]`, prettier's fixed point). tsv reads the `-` as css-syntax-3 does at that position and holds pass 1's form — [hyphen_word_extent](../tests/fixtures/css/values/operators/hyphen_word_extent_prettier_divergence/)
- CSS empty `<media-query>` in `@import` position (`@import url('a.css'),;`) — deletes the list's only entry; that list is the single query `not all` (**false**, so the import never applies), and an *empty* `<media-query-list>` evaluates **true** (mediaqueries-4 §"Media Queries"), so the import now always applies — a semantic change — [media_query_empty](../tests/fixtures/css/at_rules/media_query_empty_prettier_divergence/)
- `<svelte:element this={/* c */ 'x'}>` — anything between the `{` and a string literal collapses the binding to the plain attribute `this="x"`, deleting a comment there — [svelte_element_this_string](../tests/fixtures/svelte/special_elements/svelte_element_this_string_prettier_divergence/)
- A space-only `{:catch}` body inside `<pre>` (`{:catch} {/await}`) — prints the space twice (`{:catch}  {/await}`), and inside `<pre>` that whitespace is rendered text, a content change; idempotent on its own output, so nothing reveals it — [empty_catch_no_binding](../tests/fixtures/svelte/blocks/await/empty_catch_no_binding_prettier_divergence/)
- A text-position expression tag whose expression prints first a regex literal written in a stripped pair (`{(/a/).test(b)}`) — prints `{/a/.test(b)}`, whose `{/` Svelte reads as a block close → output fails to re-parse — [regex_led_tag](../tests/fixtures/svelte/expressions/regex_led_tag_prettier_divergence/)
- An unprefixed `{…}`, in text or in an attribute value, whose expression prints first a decorated class (`{(@dec class {}).b}`) — prints `{@dec⏎class {}.b}`, whose `{@` Svelte reads as a tag's opener → output fails to re-parse — [decorated_class_led_tag](../tests/fixtures/svelte/expressions/decorated_class_led_tag_prettier_divergence/)
- `<svelte:element class="a  b">` — fails to collapse repeated whitespace — [svelte_element_class_whitespace](../tests/fixtures/svelte/special_elements/svelte_element_class_whitespace_prettier_divergence/)
- Space after block element — strands a leading space, non-idempotent — [space_after_block](../tests/fixtures/svelte/elements/space_after_block_prettier_divergence/)
- `style:` value whitespace — collapses every whitespace run in what is a CSS property value, so `'Font   Name'` is a different font-family name; where the attribute list breaks the collapsed run becomes a **line break**, and a raw newline inside a CSS string is a `<bad-string-token>` (Syntax 3 §4.3.5), so the declaration is dropped at runtime. Idempotent on its own output, so nothing reveals it — [value_whitespace](../tests/fixtures/svelte/directives/style/value_whitespace_prettier_divergence/)
- Comment after the last `<style>` — hoisted glued to the last template node, then given the section blank on the next pass, non-idempotent — [trailing_comments_after_style](../tests/fixtures/svelte/script/ordering/trailing_comments_after_style_prettier_divergence/)
- Space before an inline element after block-then-text — deletes the rendered space (`text1 text2 <span>x</span>` → `text1 text2<span>x</span>`), a content change, for every inline follower kind — a **void** or **replaced** element (`<br />`, `<input />`) included, where the render key is blind and only the compiled HTML shows it; idempotent on its own output, so nothing reveals it — [block_text_inline_space](../tests/fixtures/svelte/elements/block_text_inline_space_prettier_divergence/)
- Whitespace written only in front of a hoisted section (`<script>`, `<style>`, `<svelte:options>`) glued to what follows, or only inside its travelling comment run (`x <script>…</script>y`, `x<!-- c -->⏎<script>…</script>y`) — deletes the rendered space (`xy`), a content change; idempotent on its own output, so nothing reveals it — [lifted_run_text_whitespace](../tests/fixtures/svelte/script/ordering/lifted_run_text_whitespace_prettier_divergence/), [lifted_run_space_join](../tests/fixtures/svelte/script/ordering/lifted_run_space_join_prettier_divergence/), [lifted_run_comment_whitespace](../tests/fixtures/svelte/script/ordering/lifted_run_comment_whitespace_prettier_divergence/), [lifted_run_blank_inside](../tests/fixtures/svelte/script/ordering/lifted_run_blank_inside_prettier_divergence/)
- A hoisted section (`<script>`, `<style>`, `<svelte:options>`) glued between two texts that the join lets complete a character reference (`x&amp<script>…</script>;y`, which renders `x&;y`) — prints the join as written, `x&amp;y`, which renders `x&y`, a content change; idempotent on its own output, so nothing reveals it — [lifted_run_glued_entity](../tests/fixtures/svelte/script/ordering/lifted_run_glued_entity_prettier_divergence/), [lifted_run_glued_entity_long](../tests/fixtures/svelte/script/ordering/lifted_run_glued_entity_long_prettier_divergence/)
- Component sections written in an order that decides the language (`<script lang="ts">` above `<script module lang="js">`) — sorts the scripts, so another `lang` comes first and Svelte reads the component in the other language → output fails to re-parse, or parses as a different program — [ts_instance_first](../tests/fixtures/svelte/script/ordering/lang/ts_instance_first_prettier_divergence/), [js_instance_first](../tests/fixtures/svelte/script/ordering/lang/js_instance_first_prettier_divergence/)
- `//` comment in a `<pre>` / `<textarea>` attribute list — ejects the comment out of the element (`</pre> // c`, `</textarea // c⏎>`), so it renders as page text or is dropped on the next pass; non-idempotent either way — [ws_sensitive_attr_comment_line](../tests/fixtures/svelte/elements/ws_sensitive_attr_comment_line_prettier_divergence/); in a special element's head there it lands inside the closing tag (`</svelte:element // c`), which does not parse — [pre_special_element_comment](../tests/fixtures/svelte/elements/pre_special_element_comment_prettier_divergence/)
- Whitespace-only content of an inline element, a component or a special element inside `<pre>` — deletes the rendered run (`<pre>a<b>   </b>c</pre>` → `<pre>a<b></b>c</pre>`), a content change — [pre_special_element_whitespace_only](../tests/fixtures/svelte/elements/pre_special_element_whitespace_only_prettier_divergence/)
- Quoted auto-accessor key (`accessor 'a': string`) — unquotes it; tsc's `strictPropertyInitialization` check exempts a string-named field and not an identifier-named one, so the bare `accessor a: string` is `TS2564` where the quoted spelling checks clean — formatting creates a type error, and prettier is idempotent on its own output, so nothing reveals it — [field_key_quoted_accessor_abstract](../tests/fixtures/typescript/declarations/class/field_key_quoted_accessor_abstract_prettier_divergence/); in a Svelte template expression it unquotes every class field key the same way (`{new (class { 'a': string })()}`), with the same result — [class_field_key_quoted](../tests/fixtures/svelte/expressions/class_field_key_quoted_prettier_divergence/)
- Constrained `infer … extends` operand parens — strips required parens → output fails to re-parse — [constrained_extends_parens](../tests/fixtures/typescript/types/infer/constrained_extends_parens_prettier_divergence/)
- Negative literal type sign comment (`-/* c */ 1`) — *adds* parens to hold the comment (`-(/* c */ 1)`), but no such type exists: `-` is a negative literal type only when the next token is a numeric/bigint literal → output fails to re-parse — [negative_literal_sign_comment](../tests/fixtures/typescript/types/negative_literal_sign_comment_prettier_divergence/)
- Negative literal type as an array element or indexed-access object (`(-1)[]`, `(-1)[K]`) — strips the pair; tsc reads the stripped text as the same type, but acorn-typescript (and so Svelte) reads the literal with its expression parser, so `-1[]` fails to re-parse — a compiling component stops compiling, and prettier's own next pass over it throws — and `-1[K]` is the different tree `-(1[K])` — [negative_literal_postfix_parens](../tests/fixtures/typescript/types/negative_literal_postfix_parens_prettier_divergence/), [negative_literal_postfix_parens_comment](../tests/fixtures/typescript/types/negative_literal_postfix_parens_comment_prettier_divergence/)
- `this is T` predicate as an array element, an indexed-access object, a union or intersection member, a conditional's check type, an optional element or a type operator's operand (`(this is B)[]`, `keyof (this is B) | C`) — strips the pair, and the predicate's type takes the token that followed: `this is B[]` is the predicate over `B[]` to tsc and acorn-typescript, `keyof this is B | C` is `keyof (this is B | C)`, and `readonly this is B[]` a line acorn-typescript rejects — [this_predicate_operand_parens](../tests/fixtures/typescript/types/this_predicate_operand_parens_prettier_divergence/)
- TS instantiation parens — an optional chain the author sealed, instantiated (`(a?.b)<T>`) — strips the pair, or moves it around the whole instantiation (`(a?.b)<T>?.(c)` → `(a?.b<T>)?.(c)`), which moves the chain's end in acorn's tree (at a plain position that tree is the whole difference: runtime and tsc's types are identical), and a tag or `new` callee spelled that way does not parse — [instantiation_sealed_chain](../tests/fixtures/typescript/typescript_specific/generics/instantiation_sealed_chain_prettier_divergence/); an optional call over the instantiation of an open optional chain (`a?.b<T>?.(x)`) — adds a pair around the instantiation, which cuts the one chain in two in acorn's tree — [tests/instantiation_callee_tag_parens.rs](../tests/instantiation_callee_tag_parens.rs); the pair around one ahead of a second type argument list, from the bare argument-less spelling `f<T><U>` (tsc TS1109) — keeps it bare in a template — [instantiation_paren_type_args_follow](../tests/fixtures/typescript/typescript_specific/generics/instantiation_paren_type_args_follow_prettier_divergence/); the pair ahead of `as` / `satisfies` (`(f<T>) as T`) — stripped, acorn-typescript (and so Svelte) reads the word after the close as a comparison's operand, so `f<T> as T` fails to re-parse and `f<T> as [T]` is the comparison `f < T > as[T]`, where tsc reads both as the assertion — [instantiation_paren_assertion_follow](../tests/fixtures/typescript/typescript_specific/generics/instantiation_paren_assertion_follow_prettier_divergence/), and in a Svelte block head before the head's own `as` / `then` (`{#each (f<T>) as item}`, `{#await (c ? a : f<T>) then v}`) — [head_instantiation_paren](../tests/fixtures/svelte/blocks/head_instantiation_paren_prettier_divergence/); and the bare `new f<T><U>(x)` / `f<T><U>(x)` — tsc's comparison over a type assertion, which tsv reads in a template as in a `<script>` — prettier reads in a template with acorn-typescript, as the instantiation compared (`{((f<T>) < U) > x}`), a third program — [callee_comparison_over_assertion](../tests/fixtures/typescript/expressions/new/callee_comparison_over_assertion_prettier_divergence/), and from `f<A[K] | B><C>(x)` prints `((f<A[K] | B>) < C) > x` — [less_than_index_comparison_over_assertion](../tests/fixtures/typescript/syntax/disambiguation/less_than_index_comparison_over_assertion_prettier_divergence/)
- Relational chain printed into a type-argument list — the dual of the entry above, at the same `canFollowTypeArgumentsInExpression` seam: a comparison chain whose `<`…`>` region would parse as a type-argument list re-lexes as an instantiation the moment the printer touches a line break near it. Removing one does it (`fn<A⏎[T]>(t, u)` is the chain `(fn < A[T]) > (t, u)` only because the newline holds `[T]` to an index — folded, the output is a `CallExpression`), and so does adding one (a break after the `>` settles the list). The repair is the pair around the `>`'s left operand, which prettier 3.10 prints too (a clarity pair at every `<` under a `>`), so the plain chain is not a divergence; what follows is where the region's `<` is not that operand. A `>` the region reaches BEFORE its own close is the same seam with a layout answer: tsc's list parse runs from the `<` with error recovery to the first token the type grammar cannot take, so a break after an inner `>` commits the list (`x <⏎(aaa… >⏎bbb…)`, and with no shell at all `fn(x < q, aaa… >⏎bbb…)`, which acorn-typescript and tsv reject too); prettier takes that break by width and throws on its own output, tsv breaks ahead of the `>` — [relational_region_inner_gt_break_long](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_break_long_prettier_divergence/). A `(` the formatter invents behind that `>` commits the list with no break at all: the clarity pair around an `await`, a mixed-arithmetic operand or a called function expression turns the two comparisons of `fn(a < b, c > await d)` into the one generic call `fn(a<b, c>(await d))`, which prettier's own second pass prints (and a `>>` does it behind two nested `<`); where the `>` sits inside a pair the region holds, the output is one tsc rejects. tsv prints the operand bare there — [relational_region_inner_gt_clarity_pair](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_clarity_pair_prettier_divergence/), [relational_region_inner_gt_clarity_pair_long](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_clarity_pair_long_prettier_divergence/), [relational_region_inner_gt_clarity_pair_recovered_list](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_clarity_pair_recovered_list_prettier_divergence/); the pair around a number that heads a chain is another such `(` (`fn(a < b, c > 1..toFixed())` prints as `c > (1).toFixed()`), and tsv prints the number bare — [relational_region_number_head](../tests/fixtures/typescript/expressions/binary/relational_region_number_head_prettier_divergence/), [relational_region_number_head_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_region_number_head_rejected_output_prettier_divergence/); prettier 3.10's pair around an instantiation operand does the same (`fn(a < b, c > (f<T>))`), and there the comparison takes a pair of its own exactly where the token past it joins the instantiation's `>` (`fn(a < b, (c > f<T>) >= d)`) — [relational_region_inner_gt_instantiation_operand](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_instantiation_operand_prettier_divergence/); an angle-bracket assertion operand, bare there, puts a `<` behind the `>` that acorn-typescript reads as following the list, so the comparison keeps a pair of its own, which prettier strips (`fn(a < b, (c > <U>x))` → `fn(a < b, c > <U>x)`) — [relational_region_inner_gt_assertion_operand](../tests/fixtures/typescript/expressions/binary/relational_region_inner_gt_assertion_operand_prettier_divergence/). A pair the AUTHOR wrote around an earlier comma-list element is what keeps the two apart, and stripping it does the same: `fn((a < b), c > (d, e))` prints as `fn(a < b, c > (d, e))`, which prettier's own second pass prints as the generic call `fn(a<b, c>(d, e))`; tsv keeps that pair — [relational_sibling_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_prettier_divergence/), inside a chain of one logical operator too, where prettier rebalances it away — [relational_sibling_authored_pair_logical_chain](../tests/fixtures/typescript/expressions/binary/relational_sibling_authored_pair_logical_chain_prettier_divergence/). The pair around the later comparison is the same guard from the other side: `{check(lo < hi, (max > (hi - lo) / 2) && ok)}` in a component with `lang="ts"` loses it on the first pass and prints as the generic call `check(lo<hi, max>(hi - lo) / 2 && ok)` on the second; tsv keeps it — [relational_region_closer_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_prettier_divergence/), [relational_region_closer_authored_pair_shift](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_shift_prettier_divergence/), [relational_region_closer_authored_pair_regex_follow](../tests/fixtures/typescript/expressions/binary/relational_region_closer_authored_pair_regex_follow_prettier_divergence/). Between such a `<` and a later sibling's `>` the same two moves reach the elements in between: a pair the author wrote behind `typeof` or a unary `-` stripped (`fn(a < b, typeof (c) > (d, e))` prints `typeof c`, a type query, and the next pass the generic call), and a pair prettier adds — around an arrow function's conditional body, an assignment, or an arrow's lone parameter (`fn(a < b, c = d, e > (f, g))` prints `(c = d)`, `check(lo < hi, [x => x > (lo + hi) / 2])` prints `(x) =>`) — opening on text tsc's recovering list parse completes, so prettier throws on its own output. tsv keeps the first and adds none of the second — [relational_region_prefix_shell](../tests/fixtures/typescript/expressions/binary/relational_region_prefix_shell_prettier_divergence/), [relational_region_prefix_shell_regex_follow](../tests/fixtures/typescript/expressions/binary/relational_region_prefix_shell_regex_follow_prettier_divergence/), [relational_region_prefix_shell_long](../tests/fixtures/typescript/expressions/binary/relational_region_prefix_shell_long_prettier_divergence/), [relational_region_member_shell](../tests/fixtures/typescript/expressions/binary/relational_region_member_shell_prettier_divergence/), [relational_region_member_shell_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_region_member_shell_rejected_output_prettier_divergence/), [relational_sibling_arrow_body_pair](../tests/fixtures/typescript/expressions/binary/relational_sibling_arrow_body_pair_prettier_divergence/), [relational_sibling_arrow_body_pair_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_sibling_arrow_body_pair_rejected_output_prettier_divergence/), [relational_sibling_value_tail_member_shell](../tests/fixtures/typescript/expressions/binary/relational_sibling_value_tail_member_shell_prettier_divergence/), [relational_region_style_pair](../tests/fixtures/typescript/expressions/binary/relational_region_style_pair_prettier_divergence/), [relational_region_style_pair_long](../tests/fixtures/typescript/expressions/binary/relational_region_style_pair_long_prettier_divergence/), [relational_region_arrow_param_pair](../tests/fixtures/typescript/expressions/binary/relational_region_arrow_param_pair_prettier_divergence/), [function_relational_region](../tests/fixtures/svelte/directives/bind/function_relational_region_prettier_divergence/). The same region inside one chain: a `<` whose left comparison the author paired and whose right operand holds a flagged `>>` (``(f < A) < C >> `t` ``) prints bare as the tagged template ``f<A<C>>`t` ``, which prettier's own second pass prints; tsv keeps the pair — [relational_chain_shift_region_authored_pair](../tests/fixtures/typescript/expressions/binary/relational_chain_shift_region_authored_pair_prettier_divergence/), [relational_chain_shift_region_authored_pair_rejected_output](../tests/fixtures/typescript/expressions/binary/relational_chain_shift_region_authored_pair_rejected_output_prettier_divergence/)
- Svelte destructuring rename-with-default key drop (`{ a: b = 1 }` → `{ b = 1 }`) — semantic change — [each](../tests/fixtures/svelte/blocks/each/destructure_rename_default_prettier_divergence/), [await](../tests/fixtures/svelte/blocks/await/destructure_rename_default_prettier_divergence/)
- Svelte `{#each}` head with no `as` binding that ends on an `as` assertion (`{#each () => (xs as A)}`) — strips the pair, so Svelte reads the assertion's type as the context binding (`{#each () => xs as A}`), a **semantic** change prettier is idempotent on — [no_as_trailing_assertion](../tests/fixtures/svelte/blocks/each/no_as_trailing_assertion_prettier_divergence/)
- Svelte `{#each}` head with no `as` binding that is an assignment (`{#each x = y}`) — adds the clarity pair, which Svelte rejects around every head with no `as` → output fails to re-parse — [no_as_assignment](../tests/fixtures/svelte/blocks/each/no_as_assignment_prettier_divergence/)
- Svelte `{#each}` head ending on a parenthesized operand under `lang="ts"` (`{#each a || (b as A) as item}`) — prints the head from canonical's unwound `end`, which stops before the `)`, so the paren is lost → output fails to re-parse — [ts_head_paren_tail](../tests/fixtures/svelte/blocks/each/ts_head_paren_tail_svelte_prettier_divergence/)
- `x?.#a` (optional chain to private field) — throws on valid input (pinned by `prettier_rejects.txt`) — [private_fields_optional_chain](../tests/fixtures/typescript/declarations/class/private_fields_optional_chain_prettier_divergence/)
- A `prettier-ignore` above `;'use   strict'` where a directive prologue is open — freezes the bare string and drops the `;`, so an expression becomes a directive: a **semantic** change — [prettier_ignore_guard_semicolon_prologue](../tests/fixtures/typescript/syntax/asi/prettier_ignore_guard_semicolon_prologue_prettier_divergence/)
- `import source x from 'm'` — Prettier's TS printer throws (`'=' expected`; pinned by `prettier_rejects.txt`) — [source_phase](../tests/fixtures/typescript/modules/imports/source_phase_svelte_prettier_divergence/), [§Import-phase proposals](./conformance_prettier_ts.md#import-phase-proposals)
- `import.source('m')` — Prettier's TS printer throws (`'source' is not a valid meta-property for keyword 'import'`; pinned by `prettier_rejects.txt`) — [import_source_open_paren_comment](../tests/fixtures/typescript/expressions/calls/import_source_open_paren_comment_svelte_prettier_divergence/), [§Import-phase proposals](./conformance_prettier_ts.md#import-phase-proposals)
- JSDoc cast + an enclosing paren — emits the paren *between* the comment and its `(`, so the cast re-binds to the wider expression; non-idempotent, and a **semantic** change (oxfmt and biome share the bug) — [jsdoc_type_cast_enclosing_parens](../tests/fixtures/typescript/syntax/comments/jsdoc_type_cast_enclosing_parens_prettier_divergence/)
- Bundler annotation (`/* @__PURE__ */`) + an enclosing paren — same relocation, so the annotation ends up leading a paren instead of the call it marks and the call is no longer treated as side-effect-free; a **semantic** change, and unlike the cast prettier is *idempotent* on its own output, so nothing reveals it — [pure_annotation_enclosing_parens](../tests/fixtures/typescript/syntax/comments/pure_annotation_enclosing_parens_prettier_divergence/)
- Bundler annotation (`/* @__PURE__ */`) glued to a grouping `(` whose interior opens with a `//` — strips the pair, so the `//` lands between the annotation and the call and the annotation marks nothing (rollup keeps the call); a **semantic** change prettier is idempotent on. — [glued_block_paren_line_comment](../tests/fixtures/typescript/syntax/comments/glued_block_paren_line_comment_prettier_divergence/), [default_value_glued_block_paren_line_comment](../tests/fixtures/typescript/modules/exports/default_value_glued_block_paren_line_comment_prettier_divergence/), see [§Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation)
- Multiline block comment before a postfix `++`/`--` — strips the grouping parens that held it (`(d /* m1⏎m2 */)++` → `d /* m1⏎m2 */++`), putting a line break in a `[no LineTerminator here]` gap → output fails to re-parse — [update_postfix_paren_line_comment](../tests/fixtures/typescript/expressions/unary/update_postfix_paren_line_comment_prettier_divergence/)
- Multiline block comment before a non-null `!`, or before a type's `[no LineTerminator here]` token (a conditional's `extends`, a tuple `?`, an array `[]`, an indexed `[`, an arrow's return-type `=>`) — strips the grouping parens that held it (`(x /* m1⏎m2 */)!` → `x /* m1⏎m2 */!`, `(B /* m1⏎m2 */) extends C` → `B /* m1⏎m2 */ extends C`), putting a line break in a `[no LineTerminator here]` gap → output fails to re-parse; the array / indexed forms at the top of a type alias re-parse as a *different* program instead (`type Q = R;` plus an array expression). The same three failures arrive by a second route, with no paren to strip: the keyword→value **relocation** carries a multi-line block leading the value back ACROSS the keyword, and lands the break in the same forbidden gap — a conditional's `extends` (`A extends /* a⏎b */ /* c */⏎B` → `A /* a⏎b */ extends /* c */⏎B`, which no parser accepts) ([extends_paren_mixed_trailing_line_comment](../tests/fixtures/typescript/types/conditional/extends_paren_mixed_trailing_line_comment_prettier_divergence/)), a predicate's `is` (→ `x /* a⏎b */ /* c */ is A`, a type predicate no longer in return-type position) ([predicate_is_mixed_trailing_comment](../tests/fixtures/typescript/types/predicate_is_mixed_trailing_comment_prettier_divergence/)), and an indexed access's `[` (→ `type J = A /* a⏎b */ /* c */[K]`, which prettier's OWN next pass then writes out as the different program `type J = A;` plus `[K];` — pinned by that fixture's `audit_signature.txt`) ([indexed_access_line_comment](../tests/fixtures/typescript/types/indexed_access_line_comment_prettier_divergence/)) — [operand_paren_multiline_block_comment](../tests/fixtures/typescript/expressions/non_null/operand_paren_multiline_block_comment_prettier_divergence/), [retained_paren_shell_trailing_multiline_block_comment](../tests/fixtures/typescript/types/retained_paren_shell_trailing_multiline_block_comment_prettier_divergence/), [return_type_function_multiline_block_comment](../tests/fixtures/typescript/expressions/arrow/return_type_function_multiline_block_comment_prettier_divergence/), [return_type_nested_shell_comment](../tests/fixtures/typescript/expressions/arrow/return_type_nested_shell_comment_prettier_divergence/), [return_type_param_shaped_shell_comment](../tests/fixtures/typescript/expressions/arrow/return_type_param_shaped_shell_comment_prettier_divergence/), [return_type_edge_doubled_shell_comment](../tests/fixtures/typescript/expressions/arrow/return_type_edge_doubled_shell_comment_prettier_divergence/), [return_type_predicate_shell_comment](../tests/fixtures/typescript/expressions/arrow/return_type_predicate_shell_comment_prettier_divergence/), [last_operand_shell_multiline_block_non_null](../tests/fixtures/typescript/expressions/sequence/last_operand_shell_multiline_block_non_null_prettier_divergence/)
- Comment forcing a break after `yield` inside a cast operand's own shell (`yield (⏎/* a⏎b */ a⏎) as B`, the comment's text spanning a line) — strips the shell (`yield /* a⏎b */ a as B;`), so ASI ends the `yield` at the comment's line terminator and the operand becomes a separate statement: the `yield` **silently loses its argument**, a semantic change, and prettier's own next pass writes the split out (`yield;`). Every other break-forcing spelling and left-side position takes the parenthesized form in both formatters — [yield_hanging_comment_parens_left_side](../tests/fixtures/typescript/expressions/await_yield/yield_hanging_comment_parens_left_side_prettier_divergence/)
- Own-line JSDoc cast comment in a computed key — non-idempotent: pass 1 emits a broken mid-line form for every member kind, pass 2 reflows a property key but holds a method/accessor key broken — [objects/computed_key_jsdoc_cast_own_line](../tests/fixtures/typescript/expressions/objects/computed_key_jsdoc_cast_own_line_prettier_divergence/), [class/computed_key_jsdoc_cast_own_line](../tests/fixtures/typescript/statements/class/computed_key_jsdoc_cast_own_line_prettier_divergence/), [destructuring/computed_key_jsdoc_cast_own_line](../tests/fixtures/typescript/expressions/destructuring/computed_key_jsdoc_cast_own_line_prettier_divergence/) — see [§Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation)
- Frozen `for` init clause holding a bare `in` — emits the slice without the `[~In]` pair, giving a four-clause header (`for (⏎// prettier-ignore⏎ccc = 'aaa' in bbb;⏎;⏎) {}`) that no parser accepts; prettier's own second pass then throws on it (the Svelte plugin re-parses the script block and its TypeScript parser rejects), which F4b tolerates — no `audit_signature.txt` can represent a truncated chain — [init_clause_prettier_ignore_bare_in](../tests/fixtures/typescript/statements/for/init_clause_prettier_ignore_bare_in_prettier_divergence/)
- Frozen declaration ending in `}` (`export default function h(a) {} // prettier-ignore`) — prints a `;` behind it, an `EmptyStatement` the input did not have and one prettier deletes anywhere else (`class A {};` → `class A {}`) — [prettier_ignore_trailing_statement_list](../tests/fixtures/typescript/syntax/comments/prettier_ignore_trailing_statement_list_prettier_divergence/)
- Arrow-body leftmost decorated class — drops the pair a concise body needs around a leftmost `@dec class {}` (`() => (@dec class {}).bbb` → `() => @dec⏎class {}.bbb`), at every shape the leftmost rule reaches → output tsc and prettier's own TypeScript parser reject (acorn and tsv read it); prettier's own second pass then throws on it (the Svelte plugin re-parses the script block and its TypeScript parser rejects), which F4b tolerates — no `audit_signature.txt` can represent a truncated chain — [body_leftmost_decorated_class](../tests/fixtures/typescript/expressions/arrow/body_leftmost_decorated_class_prettier_divergence/)
- `new` callee headed by `import.meta`, in TypeScript — drops the pair (`new (import.meta.A)()` → `new import.meta.A()`), which tsc and prettier's own TypeScript parser reject → output fails to re-parse — [import_meta_callee_parens_ts](../tests/fixtures/typescript/expressions/new/import_meta_callee_parens_ts_prettier_divergence/)
- Empty object heading an `extends` expression, in TypeScript — drops the pair (`extends ({}).b` → `extends {}.b`), whose `{}` tsc and prettier's own TypeScript parser read as the class body → output fails to re-parse — [extends_leftmost_empty_object](../tests/fixtures/typescript/declarations/class/heritage/extends_leftmost_empty_object_prettier_divergence/)
- Frozen expression statement opening on `function` — drops the statement's pair around the frozen text (`(⏎// prettier-ignore⏎function  () {}()⏎);` → `// prettier-ignore⏎function  () {}();`), a declaration with no name → output fails to re-parse — [expression_statement_prettier_ignore_function_callee](../tests/fixtures/typescript/statements/expression_statement_prettier_ignore_function_callee_prettier_divergence/); the same at `export default` — [default_prettier_ignore_function_callee](../tests/fixtures/typescript/modules/exports/default_prettier_ignore_function_callee_prettier_divergence/)
- `yield` operand decorated class — strips the authored pair around a decorated class at the leftmost position of a plain `yield` operand (`yield (@dec class {}).x` → `yield @dec⏎class {}.x`), a spelling acorn rejects → Svelte rejects the output — [yield_operand_paren](../tests/fixtures/typescript/typescript_specific/decorators/yield_operand_paren_prettier_divergence/)
- Exponentiation type-assertion operand (`(<T>x) ** 2`) — strips the pair; tsc rejects the bare `<T>x ** 2` (so prettier throws on its own output) and acorn-typescript reads it as the different tree `<T>(x ** 2)` — [exponentiation_type_assertion](../tests/fixtures/typescript/expressions/exponentiation_type_assertion_prettier_divergence/)
- Compound-assignment literal target (`[a += b] += x`, `({ a: (b += c) } += x)`) — reads the compound operator's object or array literal left as a pattern, which has no slot for an operator, so an assignment the literal holds becomes a default (`[a = b] += x`): a **semantic** change, over two passes from the parenthesized spelling — [compound_literal_target_operator_value](../tests/fixtures/typescript/expressions/assignment/compound_literal_target_operator_value_prettier_divergence/)
- Function or class expression before `/` — as its left operand (`{(function () {}) / 2}`, `x = c ? y : (function () {}) / 2;`) or ending it (`!(async function () {}) / 2`, `a / (@dec class {}) / 2`) — strips the pair, and where acorn's tokenizer takes the keyword for a statement's it reads the `/` after the body as a regex → Svelte rejects the output — [division_after_function_parens](../tests/fixtures/svelte/expressions/division_after_function_parens_prettier_divergence/)
- Two `<` printed as one `<<` where tsc never splits it (`<<T>() => R>x`, `typeof f<<T>() => void>`, `class B implements I<<T>() => U> {}`) — glues an assertion's or a list's `<` onto a generic function type's, from a spaced, parenthesized or broken authoring alike; tsc reads a shift there, so the output fails to re-parse and prettier's own second pass throws (tsc's printer, oxfmt, biome, dprint and swc all share the bug). tsv keeps a space between the two — [shift_left_type_assertion](../tests/fixtures/typescript/expressions/binary/shift_left_type_assertion_prettier_divergence/), [shift_left_typeof_query](../tests/fixtures/typescript/expressions/binary/shift_left_typeof_query_prettier_divergence/), [shift_left_heritage](../tests/fixtures/typescript/expressions/binary/shift_left_heritage_prettier_divergence/), [shift_left_no_split_long](../tests/fixtures/typescript/expressions/binary/shift_left_no_split_long_prettier_divergence/)
- Statement-head cast operand (`(namespace) as T;`, `(accessor) as T;`, `(readonly) satisfies T;`, `for ((using) as T; ;)`) — strips the pair, and tsc reads each bare line as a declaration head → output fails to re-parse (tsv's own parser included, for `namespace`); an `async` cast operand (`a = (async) as T`) likewise, at every position, where acorn-typescript reads an async arrow head instead — [statement_cast_paren](../tests/fixtures/typescript/syntax/contextual_keywords/statement_cast_paren_prettier_divergence/), [async_cast_paren](../tests/fixtures/typescript/syntax/contextual_keywords/async_cast_paren_prettier_divergence/)
- A `//` run around a stripped shell at a statement's end (`const v = b && ([1]⏎// c⏎) // e`) — **welds the second `//` onto the first's line** (`// c // e`), so `// e` stops being a comment and becomes text of `// c`: a **content loss**, idempotent on its own output — [statement_end_paren_line_comment_run](../tests/fixtures/typescript/syntax/comments/statement_end_paren_line_comment_run_prettier_divergence/)
- `as` / `satisfies` keyword→type gap, a `//` TAIL on a run led by a multi-line block (`x as /* c6⏎d6 */ // c7⏎H`) — **welds the line comment into the block's first line** (`x as /* c6 // c7⏎d6 */ H`), so `// c7` stops being a comment and becomes text of the block: a **content loss**, and idempotent on its own output, so nothing reveals it. Specific to these two keywords — at `keyof`, `await`, `new`, a `case` test and `export default` the same run keeps the `//` separate — [as_satisfies_value_glued_run_broke_after_multiline_block_comment](../tests/fixtures/typescript/expressions/as_satisfies_value_glued_run_broke_after_multiline_block_comment_prettier_divergence/)
- Member chain with a flat-authored wide object-rooted last argument — non-idempotent: pass 1 expands the chain (the argument breaking inside it), pass 2 re-reads the multiline object as authored-expanded and collapses to the flat chain with the argument hugging (pass 3 holds — it settles there, it does not cycle); tsv prints that settled hug in one pass — [last_arg_hug_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/last_arg_hug_convergence_long_prettier_divergence/), see [§TypeScript](./conformance_prettier_ts.md#typescript)
- Member chain whose last call ends in a flat-authored wide object that isn't its sole argument (the last of several, under a cast, inside a call or `new` expression) — non-idempotent the same way, the object breaking on the expanded chain's line that holds it on pass 1 and the chain collapsing back to flat on pass 2; tsv prints that settled form in one pass — [last_arg_nested_object_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/last_arg_nested_object_convergence_long_prettier_divergence/), see [§TypeScript](./conformance_prettier_ts.md#typescript)
- Member chain of two calls whose last call takes a callback with a flat-authored wide object or mapped type on a parameter that does not hug the parentheses — non-idempotent: pass 1 expands the chain (the type breaking for width inside it), pass 2 re-reads the type as authored-expanded and collapses the chain back to flat around the broken-out arguments (pass 3 holds); tsv prints that settled form in one pass — [callback_param_literal_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/callback_param_literal_convergence_long_prettier_divergence/), see [§TypeScript](./conformance_prettier_ts.md#typescript)
- Member chain whose last call's sole type argument is a flat-authored object or mapped type — non-idempotent: pass 1 expands the chain (the type literal breaking for width inside it), pass 2 re-reads the multiline type literal as authored-expanded and collapses to the flat chain with the type literal hugging its `<…>` (pass 3 holds); tsv prints that settled hug in one pass — [type_arg_hug_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/type_arg_hug_convergence_long_svelte_prettier_divergence/), see [§TypeScript](./conformance_prettier_ts.md#typescript)
- Member chain whose last-argument arrow has a single-line block comment ending the `=>` line — non-idempotent: pass 1 expands the chain (the comment breaking onto its own line), pass 2 reads the comment's new leading newline as a hard break and collapses the chain flat (pass 3 holds); tsv prints that settled form in one pass — [last_arg_arrow_comment_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/last_arg_arrow_comment_convergence_long_prettier_divergence/), see [§TypeScript](./conformance_prettier_ts.md#typescript)
- Assignment value that is a short call whose sole type argument is a flat-authored mapped type — non-idempotent: pass 1 reads the call as poorly breakable and breaks after `=` (the mapped type breaking for width there), pass 2 reads the mapped type's break after `{` as forced and keeps the call on the `=` line with the mapped type broken inside the hug (pass 3 holds); tsv prints that settled form in one pass — [mapped_type_arg_hug_convergence_long](../tests/fixtures/typescript/expressions/assignment/mapped_type_arg_hug_convergence_long_prettier_divergence/), see [§TypeScript](./conformance_prettier_ts.md#typescript)
- Signature with one parameter whose return type holds a flat-authored wide object or mapped type — non-idempotent: pass 1 breaks the parameter out and then the object type for width, pass 2 re-reads the object type as authored-expanded and brings the parameter back to the signature's line (pass 3 holds); tsv prints that settled form in one pass — [return_type_brace_convergence_long](../tests/fixtures/typescript/declarations/function/return_type_brace_convergence_long_prettier_divergence/), [function_type_return_brace_convergence_long](../tests/fixtures/typescript/types/function_type_return_brace_convergence_long_prettier_divergence/)

**Prose-only** (no `output_prettier.*` oracle — Prettier drops or throws, so the bug can't be pinned as a fixture):

- `{@const y = /** @type {T} */ (z)}` — Prettier emits invalid `(z}` then throws on its own output — [§JSDoc / paren semantics](./conformance_prettier_ts_comments.md#jsdoc--paren-semantics)

---

## Catalogs

Each catalog is self-contained and governed by the decision framework above.

| doc | covers |
| --- | --- |
| [conformance_prettier_css.md](./conformance_prettier_css.md) | at-rules, selectors, values, layout, comments, CDO/CDC |
| [conformance_prettier_svelte.md](./conformance_prettier_svelte.md) | elements, foreign-language embedded bodies, inline content block-style, attributes, blocks, root section ordering, destructuring, form feed |
| [conformance_prettier_ts.md](./conformance_prettier_ts.md) | expressions, types, modules, import-phase proposals, template literals, prettier rejects, sloppy-script literals, tsv rejects, statement-position `let` |
| [conformance_prettier_ts_comments.md](./conformance_prettier_ts_comments.md) | comment relocation, multi-word keywords, JSDoc / paren semantics, normalization |
| [conformance_prettier_ignore.md](./conformance_prettier_ignore.md) | the `format-ignore` / `prettier-ignore` freeze rule, across all three languages |

One catalog entry is a single rule with one bullet per language, so it stays here rather
than repeating three times.

## Whitespace: BOM Handling

**◆bom_stripping.** Prettier preserves byte-order marks. tsv strips a BOM with nothing
load-bearing behind it (it serves no purpose in UTF-8).

- Svelte — [bom](../tests/fixtures/svelte/syntax/whitespace/bom_prettier_divergence/)
- CSS — [bom](../tests/fixtures/css/tokens/whitespace/bom_prettier_divergence/)
- TypeScript — [bom](../tests/fixtures/typescript/syntax/whitespace/bom_prettier_divergence/)
- TypeScript, behind a hashbang — [hashbang_bom](../tests/fixtures/typescript/syntax/comments/hashbang_bom_prettier_divergence/): the BOM is the file's encoding mark, so the `#!` after it still opens the source text and stays a hashbang

Format-side only. The **parse** wire is no divergence: each language's offsets follow its
canonical parser's reading of the BOM — Svelte's `parse` and `parseCss` strip it before
parsing, so the Svelte and CSS wires index the BOM-less string (every offset one UTF-16 unit
below the file's, a line-1 column one lower); acorn counts it as whitespace, so the
TypeScript wire keeps file coordinates (`Program.start` 0, the first statement at 1). Each
of the three `bom` fixtures pins that through its BOM-led `prettier_variant_bom.*` and the
`expected_prettier_variant_bom.json` beside it — the input itself carries no BOM, since the
format side strips one with nothing load-bearing behind it and the input must be its own
fixed point.

The hashbang case is the exception on the parse side: acorn-typescript reads its input as a
string, takes the U+FEFF as `WhiteSpace` and rejects the `#!` behind it, as tsc's
`createSourceFile` does on a string that still holds the BOM (TS18026), while tsv reads it as
Node and tsc's file reader do, with the BOM stripped as an encoding mark. That accept is a
deliberate parse divergence with no canonical wire to pin, so the fixture carries no
`expected_prettier_variant_bom.json`; it is cataloged in
[conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections).

**◆content_preservation — the load-bearing BOM.** The one BOM tsv writes. When a Svelte or
CSS document's formatted output would begin with a U+FEFF that is **content** — template
text, or a character the CSS printer keeps — tsv writes a BOM ahead of it
(`tsv_lang::printing::encode_leading_zwnbsp`). A UTF-8 decode strips exactly one leading
BOM (WHATWG Encoding), so `BOM` + `U+FEFF` is the only lossless spelling of a text that
begins with U+FEFF; without it the next read takes the character for a BOM and drops it —
in Svelte a text node that renders (U+FEFF is not HTML whitespace), in CSS an ident code
point (css-syntax-3 §4.2). The form is its own fixed point, and it is why these inputs carry
a BOM. TypeScript has no such case: U+FEFF is ECMAScript `WhiteSpace` (ecma262 §12.2), so
the formatter drops it. Prettier drops the content U+FEFF — its Svelte printer trims it as
template whitespace (a render change), and postcss strips it after the BOM (a different
selector).

- Svelte — [leading_zwnbsp](../tests/fixtures/svelte/syntax/whitespace/leading_zwnbsp_prettier_divergence/)
- CSS — [leading_zwnbsp](../tests/fixtures/css/tokens/whitespace/leading_zwnbsp_prettier_divergence/)

A content U+FEFF the section reorder moves to the **end** of a Svelte document instead is
protected by a character reference, not a BOM — see
[conformance_prettier_svelte.md §Svelte: Root section ordering](./conformance_prettier_svelte.md#svelte-root-section-ordering).

## Width: Bare Emoji Modifier Bases

**◆design_choice.** Prettier measures a text-default emoji at one column bare and two with
U+FE0F (`⚠` 1, `⚠️` 2), and tsv matches it, keycaps (`1️⃣`) included. Prettier's table of
one-column emoji leaves out the text-default emoji that also take a skin-tone modifier
(`☝ ⛹ ✌ ✍ 🏋 🏌 🕴 🕵 🖐`), so it measures those at two columns bare. tsv measures them like
every other bare text-default emoji: one column, as their East Asian Width says and as the
rule that table is built from selects them (single code points that also have a U+FE0F
variant). With U+FE0F or a skin tone, both formatters measure two. One width function serves
all three languages; pinned in TypeScript:

- TypeScript — [callback_arg_emoji_modifier_base_width](../tests/fixtures/typescript/expressions/calls/callback_arg_emoji_modifier_base_width_prettier_divergence/)

---

## Tooling

**Corpus comparison** validates formatting against Prettier on real codebases:

```bash
npm run corpus:compare:format -- --all --explain          # The gates corpus view (the ../corpora snapshot + prettier suites)
npm run corpus:compare:format -- ../project --explain # Single project (scans all files recursively)
```

**Divergence audit** runs every pattern against each documented divergence fixture's committed prettier forms and reports which are actually detected (coverage is partial by design; exit 1 on a genuine detection gap):

```bash
npm run divergence:audit    # Detection measured over the documented fixtures; fixtures[] drift reported as bookkeeping
```

Every pattern in `benches/js/lib/divergence/patterns.ts` links to:

- `conformance_sections` — Section names from this document family (the shared frame here plus the per-language catalogs its §Catalogs table indexes)
- `fixtures` — Fixture paths the pattern detects (enforced by the behavioral
  fixture-coverage audit in `npm run test:node`)

See ./divergence_detector.md for implementation details.

**Triage caveat — prettier-plugin-svelte's verbatim fallback**: when the
embedded formatter throws on any construct in a `<script>` block,
prettier-plugin-svelte emits the **whole block verbatim** instead of failing.
For `<script lang="ts">` the plugin formats the embedded script through
prettier's real **`typescript`** parser (`embed.ts` →
`textToDoc(content, {parser: 'typescript'})`), so a construct that path throws
on — e.g. `x?.#a` (`An optional chain cannot contain private identifiers.`) — **does**
trigger the verbatim fallback in `.svelte`, exactly as on a pure-`.ts` run. (A
`<script>` with **no** explicit `lang` is formatted through `babel-ts` instead,
whose stricter TC39 decorator grammar rejects forms like `@(f()).g` that tsc
and the `typescript` parser accept.) **Both tsv pipelines disarm this with
`PRETTIER_DEBUG=1`** (the tsv_debug sidecar sets it on the sidecar spawn; the
`corpus:compare:format:run` task sets it in its env), which makes the plugin
and prettier-core rethrow — so `compare`, fixture validation,
`fixtures_update`, and corpus runs all report a hard prettier error (with a
code frame) instead of fake-stable output. The caveat applies when probing
prettier **outside** these pipelines (a bare `prettier` invocation, editor
integrations, upstream issue repros): there the fallback silently "preserves"
the whole script. Confirm by re-running the suspect construct in a single-form
file or as pure `.ts`, where no fallback exists so it fails visibly. (Also see
[fixture_overview.md §Common Pitfalls](./fixture_overview.md#common-pitfalls) —
the fallback can fake a "prettier-stable" fixture input.)

---

## Related

- ./conformance_svelte.md — Svelte parser differences (./conformance_svelte_ts.md for the TypeScript parser)
- ./fixture_overview.md — Fixture system details
