# Hex escape terminator beside a comment in a selector

A hex escape owns one whitespace, its terminator, and the descendant combinator is the next
one (CSS Syntax 3 §4.3.7), also in a selector that holds a comment. Both formatters keep the
two spaces: prettier prints a comment-bearing selector from its source.

Svelte's `parseCss` rejects a comment inside a selector; tsv accepts it. See
[conformance_svelte.md §CSS Corrections](../../../../../docs/conformance_svelte.md#css-corrections).
