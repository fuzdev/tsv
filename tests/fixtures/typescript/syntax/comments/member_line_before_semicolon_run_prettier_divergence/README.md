# member_line_before_semicolon_run_prettier_divergence

A line comment written between a member's last token and its `;` trails **after**
the `;` in both formatters — that much is the non-divergence
[`line_before_semicolon`](../line_before_semicolon/). The divergence starts with
whatever the author put on the `;`'s own line behind it.

Because the member's doc now ends with that deferred comment, nothing may share
its output line. tsv hands the second comment to the next member's leading run, so
it takes the line below — both comments distinct, both in source order. Prettier
does the same in a class body, but in an interface or type-literal body it appends
the second comment to the same line instead: two line comments **merge** into one
(`a = 1; // c1 // c2`, the second `//` becoming text of the first, so a comment
stops existing), and a block is **reordered** ahead of the comment it was written
after (`a = 1; /* c2 */ // c1`).

`input.svelte` is dual-stable — both formatters keep it — so the split rides
`unformatted_ours_semi_own_line.svelte`, the same members authored with the `;` on
its own line: tsv reflows it to `input.svelte`, prettier keeps the class arms distinct and
merges and reorders the interface and type-literal arms (`variant_semi_own_line.svelte`,
a form tsv keeps too).

The fully merged form, every arm as prettier merges the type arms, is pinned as
`variant_merged.svelte`, and it is **dual-stable**: once `// c2` has become text inside `// c1` there is no comment left
to split back out, so both formatters keep the merged form verbatim. That is the
whole argument for the divergence — prettier's fixed point here is one comment short
of the input, and the loss is not recoverable by reformatting.

What the member deferred may equally be an own-line **block** rather than the
trailing `//` (`a: A // c1⏎/* c2 */; /* c3 */`, the `T3` case). The rule does not
change — the block takes the line below and the trailing comment follows it there —
and neither does prettier's answer in the type bodies, which still hoists the trailing comment onto
the `//`'s line and pushes the block beneath it.

On the **last** member of a body the rule is the same but a different emitter answers
it: there is no following member to lead the comment, so the body's own end-of-run
emitter claims it (the `C3` / `I3` / `T4` cases). Prettier answers there as it does
mid-body.

A type member's separator may equally be a `,` — tsv normalizes either spelling to the
`;` the member prints — so the same rule holds for the comma authoring, pinned by
`unformatted_ours_comma_separator.svelte` (the class arms keep `;`, which is their only
separator). Prettier reaches the same fixed point from both authorings, so both variants
land on `variant_semi_own_line.svelte`.

Which line terminator ends the `//` ahead of the `;` does not matter: the `_line_separator`
and `_paragraph_separator` variants spell it U+2028 and U+2029.

The divergence is **member bodies only**. At statement level and in a class body prettier
keeps the pair distinct too; interface and type-literal bodies take the member rule here,
and tsv applies it to class bodies alike. The face of the same seam
where what trails the `;` is a `//` is
[`member_deferred_gap_trailing_comment`](../member_deferred_gap_trailing_comment_prettier_divergence/),
where the three containers agree with prettier save for a deferred run in a class body.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
