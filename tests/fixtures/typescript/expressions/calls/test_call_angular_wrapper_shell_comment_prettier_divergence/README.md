# test_call_angular_wrapper_shell_comment_prettier_divergence

A comment in the grouping parens around the name of an Angular test wrapper (`fakeAsync`,
`inject`) that stands in for a test call's callback:

```ts
it('text', (/* c */ fakeAsync)(() => {
	a();
}));
```

The parens strip, so the comment prints ahead of the wrapper. There it is attached to the argument,
and a test call with a comment on an argument is laid out like any other call:

```ts
it(
	'text',
	/* c */ fakeAsync(() => {
		a();
	})
);
```

- **tsv**: one pass to `input.svelte`.
- **prettier**: its first pass still attaches the comment to the wrapper's name and keeps the test-call
  layout (`it('text', /* c */ fakeAsync(() => {`, `prettier_intermediate_shell.svelte`). Its second
  pass reads the comment on the argument and settles on `input.svelte`, the same fixed point.

A `//` settles there in a setup call only (`beforeEach`, the last cell). Behind a title prettier trails
it on the comma (`'text', // c`), where tsv keeps it on a line of its own ahead of the wrapper.

Without the parens both formatters print this form in one pass
([test_call_angular_wrappers_comment](../test_call_angular_wrappers_comment/)).

Reason: pass count — prettier reaches the same fixed point in two passes. See
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
(Angular test wrapper, comment in the parens around its name).
