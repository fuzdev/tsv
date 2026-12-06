# members_prettier_ignore_comment_before_separator_prettier_divergence

A member frozen by a `// prettier-ignore`, whose separator `;` follows a comment: on the line below a line comment (`a  = 1 // c⏎;`), in an interface and in a class, and directly behind a block comment (`c  = 1 /* c */;`), in a class.

Both formatters freeze the interface member as written. They part on the class fields:

```ts
// tsv (input.svelte)
a  = 1 // c
;
c  = 1 /* c */;

// prettier
a  = 1; // c
c  = 1; /* c */
```

Prettier 3.10 prints a frozen class property up to its content end and then a `;`, as it does a frozen statement. The comment between the content and the `;` is pushed past the terminator.

## Reason

◆comment_preservation. A `//` owns the rest of its line, so the `;` cannot be pulled up behind the comment without either swallowing it or moving the comment past it; a block comment can be stepped over, but only by moving it past the terminator, out of the position the author put it in. tsv freezes the whole member as authored, `;` included. This is the rule a frozen statement follows ([prettier_ignore_semicolon_detached_comment](../../../syntax/asi/prettier_ignore_semicolon_detached_comment_prettier_divergence/)). A class property with no comment there takes its `;` back on both formatters.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
