# prettier_ignore_trailing_statement_list_prettier_divergence

A `// prettier-ignore` trailing a statement freezes that statement in every statement list —
a function body, a block, a `case` consequent, a module's top level. Both formatters freeze
the same statement in every list.

They part on the exported declarations that end at their `}` and take no `;` — an
`export default` function and a decorated `export class`:

```ts
// tsv (input.svelte)
export default function  h( a ) {  } // prettier-ignore
@dec( a )
export class D  { x = 1 } // prettier-ignore

// prettier
export default function  h( a ) {  }; // prettier-ignore
@dec( a )
export class D  { x = 1 }; // prettier-ignore
```

## Reason

◆prettier_bug. Prettier prints a `;` behind the frozen declaration, and after a declaration
that ends in `}` a `;` is a statement of its own — an `EmptyStatement` the input did not have.
Prettier deletes that same empty statement anywhere it is not behind a frozen declaration
(`class A {};` prints `class A {}`), so its output holds a token its own printer treats as
removable. tsv prints the frozen declaration as written, with no statement after it.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive)
("A frozen declaration ending in `}`").
