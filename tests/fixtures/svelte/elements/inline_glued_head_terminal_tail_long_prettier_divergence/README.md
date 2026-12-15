# inline_glued_head_terminal_tail_long_prettier_divergence

tsv: when an element glued to the word before it must wrap, the text that ends the run follows the
intact closing tag on its line, however the boundary between them is spelled. Prettier: the same for
a space, but an authored newline keeps the text on its own line.

```
text1<span class="class1">
	…
</span> text2 text3
```

## Reason

The text after an element is a run of its own, led by its own boundary and measured from the closing
tag's actual column. Being glued to a word in front does not change that: the same element without
the word lays out the same way
([inline_wide_content_trailing_long](../inline_wide_content_trailing_long_prettier_divergence/)).

The divergence is the newline spelling alone (`prettier_variant_tail_newline`). An authored newline
after an element that renders multiline is normally kept, and a glued-headed unit is that rule's
cataloged exception: it keeps the per-width answer.

## Cases

- **100** — the whole line fits (control).
- **101** — the element's line is one character too wide, so its content goes block-style and the
  text follows `</span>`.
- **wrapped attributes**, **a component**, **in an inline element** — the same boundary after each
  other way the unit comes to be multiline, and in a container of the other kind.

`unformatted_compact` is the one-line authoring, which both formatters take to `input`.

See
[conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style).
