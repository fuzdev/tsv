# inline_closing_text_prettier_divergence

An inline component preceded by same-line text, followed by glued trailing text (`.`). tsv
breaks at the whitespace boundary before the `<Comp>` so it starts a **fresh line** and
collapses inline (`<Comp>MDN</Comp>.`), rather than dangling its opening tag at the end of the
text line and opening the content beneath it. The glued `.` stays with `</Comp>`.

tsv: `<Comp>` moves to its own line and collapses; the opening tag never dangles after a space.
Prettier: stable on `input`, but from the compact authoring (`unformatted_ours_compact.svelte`)
and the dangled one (`unformatted_ours_dangle.svelte`, `<Comp …"⏎\t\t>MDN</Comp⏎\t>.`) it keeps
the opening tag at the end of the text line and opens the component there, its content
block-style beneath (`… text6 <Comp …">⏎\t\tMDN⏎\t</Comp>.`) — `prettier_variant_compact.svelte`,
prettier-stable, which tsv normalizes to `input.svelte`. Both forms fit within printWidth; tsv's
keeps the component intact on one line.

The boundary before `<Comp>` is inter-node whitespace (render-free under Svelte 5), so the break
is render-equivalent.

See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style)
and its [§Moving a run](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units).
