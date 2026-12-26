# require_trailing_comment_long_prettier_divergence

A `require()` value with a comment behind its path, when the line up to `(` passes the print width.

tsv breaks after the `=`, as it does for any call:

```ts
const aaa… =
	require(
		'x' // c
	);
```

Prettier never breaks after the `=` ahead of a `require` call, so the line stays over width, or a
destructuring pattern breaks in its place:

```ts
const aaa… = require(
	'x' // c
);
```

At a width of 100 or less both formatters keep `require(` on the `=` line.

## Reason

◆print_width. tsv gives `require(…)` no special layout. `import()`, `await import()` and
`require.resolve()` break after the `=` in both formatters:
[module_path_call_comment_long](../../../declarations/variable/module_path_call_comment_long/).

See [conformance_prettier_ts.md §TypeScript](../../../../../../docs/conformance_prettier_ts.md#typescript) (Module path calls) and [§Print Width Philosophy](../../../../../../docs/conformance_prettier.md#print-width-philosophy).
