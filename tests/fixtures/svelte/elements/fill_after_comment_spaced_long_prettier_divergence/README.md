# fill_after_comment_spaced_long_prettier_divergence

A text run separated from a preceding HTML comment by a **space** keeps a break point at that
boundary: inter-node whitespace collapses to one rendered space at compile, so turning it into a
line break is render-equivalent. Once the run's first word no longer fits after the comment, the
whole run starts a fresh line and flows there as one fill — the boundary space is **spent on the
break**, never re-emitted at the head of the continuation line.

The glued sibling is `fill_after_comment_glued_long`: with no whitespace at that boundary the
break point does not exist at all, and both formatters keep the run welded to the comment.

Cases (in order):

1. **Whole line fits at exactly 100** — comment, space and run stay inline (control; both
   formatters identical).
2. **First word fits at exactly 100** — it stays on the comment line and the rest wraps.
3. **101** — the first word no longer fits, so the whole run moves to its own line and flows
   there as one fill, with no leading space.
4. **Long run after the break** — the run wraps again on its fresh line, greedily and within
   printWidth.
5. **The same boundary in an INLINE container** (`<span>`) — the container-class control. An
   inline container's content is collapsible, so it carries no multiline cause even when width
   forces the break; the boundary is the same question there and takes the same break.

⚠️ Case 5 is not redundant with 1–4. The rule is per-**boundary**, but the nearby machinery is
keyed on the *container's* `MultilineCause`, which is `None` for exactly this shape. Keyed on
that cause, the boundary is skipped here and the space is baked into the run's first word
instead — which then strands at the head of the continuation line (`-->⏎\t text1`) and shatters
the rest of the run onto a third line. That output is **not idempotent**: pass 2 repairs it,
because pass 1's output is newline-authored and hence multiline. So the damage shows up as a
lost fixed point on a shape no earlier case had, not as a visibly wrong layout.

tsv: as above, every line ≤100.

Prettier, on `input`: identical on cases 1, 3 and 5, and stable on the moved run. It differs
on case 2, where it packs the whole run onto the comment line and lets it run to 106 columns,
and on case 4, where it packs the run's last word onto the continuation line at 104; tsv treats
printWidth as a hard limit and wraps. See `output_prettier.svelte`.

Prettier, on the compact authoring (`unformatted_ours_compact.svelte`): it never moves the run
at all — on cases 3, 4 and 5 it keeps the first word on the comment line at 101 columns and
wraps the rest after it (`prettier_variant_compact.svelte`), a form it holds stable and tsv
normalizes to `input`. `unformatted_ours_first_word.svelte` is that same first-word authoring
with the `<span>`'s delimiters dangled (`<span⏎\t>…</span⏎>`); tsv normalizes it to `input`
too.

## Reason

Print width as a hard limit (cases 2 and 4, and the compact authoring's first word), and
render-free boundary layout for the rest. The whitespace boundary before the run collapses to a single rendered space at compile, so tsv is
free to spend it on the line break; what it must not do is break there *and* re-emit the space,
which strands a leading space at the head of the continuation line — a form the next pass reads
as indentation and drops, so the format would have no fixed point.
See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style)
and [conformance_prettier.md §Print Width Philosophy](../../../../../docs/conformance_prettier.md#print-width-philosophy).
