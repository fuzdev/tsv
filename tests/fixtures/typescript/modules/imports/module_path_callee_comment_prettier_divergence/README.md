# module_path_callee_comment_prettier_divergence

A module path call as an assigned value, with a comment between `require` and `.resolve`, or a `//`
between `await` and `import`.

tsv breaks at the comment and keeps the head on the `=` line, as it does for any call:

```ts
const v1 = require
	// c
	.resolve('x');

const v4 = await // c
	import('x');
```

Prettier moves an own-line comment in `require.resolve` ahead of the value, breaks after the `=` for a
same-line `//`, and keeps the call whole behind a block. It leaves `import` flush with the statement:

```ts
const v1 =
	// c
	require.resolve('x');

const v4 = await // c
import('x');
```

## Reason

◆comment_preservation. Prettier prints a module path call by a special case that never reaches its
member chain, so the comment has no break of the chain's to sit at. tsv prints it through its member
chain.

The indented `import` is the
[uniform forced-continuation indent](../../../../../../docs/conformance_prettier.md#uniform-forced-continuation-indent).

See [conformance_prettier_ts.md §TypeScript](../../../../../../docs/conformance_prettier_ts.md#typescript) (Module path calls) and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
