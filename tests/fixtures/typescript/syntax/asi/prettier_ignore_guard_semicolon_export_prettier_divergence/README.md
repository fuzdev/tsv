# prettier_ignore_guard_semicolon_export_prettier_divergence

Two directives, one on each side of an exported declaration: the first, in the `export`→declaration
gap, freezes the declaration, and the second, ahead of the `;` that ends it, freezes the next
statement.

```ts
export
	// prettier-ignore
	const a  =  x
// prettier-ignore
;[b,   c].map( fn )
```

Both formatters freeze both, printing the declaration's `;` back glued (`const a  =  x;`), as below any
frozen body ([prettier_ignore_guard_semicolon_body](../prettier_ignore_guard_semicolon_body/)).

The divergence is the first directive's place: prettier moves it onto the `export` line
(`export // prettier-ignore`), where it still honors it. tsv keeps the line the author gave it, since a
directive on another token's line is inert there — the divergence
[named_declaration_prettier_ignore_head](../../../modules/exports/named_declaration_prettier_ignore_head_prettier_divergence/)
pins for the declaration forms.

## Reason

◆comment_preservation. See
[conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
