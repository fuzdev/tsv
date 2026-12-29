# tail_nbsp_style_first_prettier_divergence

The first `<script … lang=…>` is text in a CSS comment, so the `<style>` is the section that names
the language and prints first. The template then ends the document although the component has a
`<style>`, and a non-breaking space at its end would be trimmed by the next read: it is spelled
`&#xA0;`, as in
[template_tail_nbsp](../../template_tail_nbsp_prettier_divergence/).

tsv: the `<style>` stays above the script and the template
Prettier: prints the `<style>` last, which makes the component JavaScript, and empties the script,
which it mistakes for a part of the comment's text (`output_prettier.svelte`)

## Files

- `unformatted_ours_before_script.svelte` — the template written above the script, its text ending
  in the character itself; tsv prints `input.svelte`.
- `variant_before_script.svelte` — prettier's output from that source. Both formatters keep it: it is
  in the canonical order, and the `<style>` below the text keeps the character.

## Reason

◆prettier_bug. See
[conformance_prettier_svelte.md §Svelte: Root section ordering](../../../../../../../docs/conformance_prettier_svelte.md#svelte-root-section-ordering).
