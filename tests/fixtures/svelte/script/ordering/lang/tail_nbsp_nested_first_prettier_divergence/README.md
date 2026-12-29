# tail_nbsp_nested_first_prettier_divergence

The template of [nested_script_first](../nested_script_first_prettier_divergence/), which prints
above the instance script to keep the component TypeScript, ending in text whose last character
is a non-breaking space. The script prints below it, so the text doesn't end the document, and
nothing trims the character when the output is read again.

tsv: the template stays above the script, and the character stays as written
Prettier: prints the instance script first, which makes the component JavaScript and leaves the
text at the end of the document, where the next read trims the character

[tail_nbsp_style_first](../tail_nbsp_style_first_prettier_divergence/) is the other half: there the
text does end the document.

## Reason

◆prettier_bug. See
[conformance_prettier_svelte.md §Svelte: Root section ordering](../../../../../../../docs/conformance_prettier_svelte.md#svelte-root-section-ordering).
