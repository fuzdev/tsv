# opening_newline_only_prettier_divergence

A component whose content boundary was broken on **one** side only — a newline after `<Comp>`, but
none before `</Comp>`.

Content-boundary whitespace is render-free under Svelte 5 (whitespace at the start and end of a
tag's content is removed at compile), so a break on one side alone carries no expansion signal:
tsv's rule is that a component expands when the author broke **both** boundaries
([expr_child_multiline](../expr_child_multiline/), [multi_expressions_multiline](../multi_expressions_multiline/)),
and otherwise the content collapses back inline ([expr_child](../expr_child/),
[multi_expressions](../multi_expressions/)). The half-authored break lands in the second group.

Prettier instead reads the lone break as an expansion signal and **expands both boundaries**
(`<Comp>⏎\t{expr}⏎</Comp>`, with one child per line) — the form `variant_expanded` pins, which a
newline-authored boundary on both sides keeps under both formatters. So both formatters converge
the one-sided authorings onto a single form, and pick a different one: prettier lets a character the
compiler deletes select the expanded layout, tsv lets only a break on **both** sides do so.

The `unformatted_ours_*` variants are the one-sided authorings of the same document; tsv collapses
each to `input`, prettier expands each to `variant_expanded`:

- `unformatted_ours_opening_newline` — the dangled authoring: the opening break with the closing
  delimiter dangled to hold the content against it (`{expr}</Comp⏎>`).
- `unformatted_ours_newlines` / `unformatted_ours_spaces` — the same dangle with extra blank-line,
  newline and space padding around the content.
- `unformatted_ours_newline_trailing_space` — the lone break composed with a **render-free trailing
  space** (`{expr} </Comp>`): the space is trimmed, the break is still one-sided, so tsv collapses it
  the same.

◆design_choice — see
[conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style).
