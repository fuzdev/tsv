# nested_script_first_trailing_comment_prettier_divergence

The template of [nested_script_first](../nested_script_first_prettier_divergence/), which prints
above the instance script to keep the component TypeScript, followed by a comment. A comment that
ends the template then stands directly above the script, where it reads as the script's leading
comment, so it takes the blank line of a section in one pass, as a comment that ends the template
above a `<style>` does
([trailing_comments_after_style](../../trailing_comments_after_style_prettier_divergence/)).

tsv: template, comment, instance script
Prettier: prints the instance script first, which makes the component JavaScript

## Files

- `output_prettier.svelte` — from `input.svelte`, where the comment leads the script and travels
  above the template with it.
- `unformatted_ours_after_script.svelte` — the comment written below the script; tsv prints
  `input.svelte`.
- `variant_after_script.svelte` — prettier's output from that source. Both formatters keep it:
  its first `lang` is the instance script's `js`, and it is in the canonical order.

## Reason

◆prettier_bug. See
[conformance_prettier_svelte.md §Svelte: Root section ordering](../../../../../../../docs/conformance_prettier_svelte.md#svelte-root-section-ordering).
