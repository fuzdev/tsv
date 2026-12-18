# Parser correction: comments around a decorated rest parameter

The comment gaps a decorated rest parameter opens, each printed where the author wrote it:
after the decorator, before it, inside its parens, between two decorators, after the `...`,
and a line comment trailing the decorator — and a `// prettier-ignore` before the decorator,
which freezes the whole parameter, decorators included, as for a decorated identifier
([params_prettier_ignore_member](../../../declarations/function/params_prettier_ignore_member/)).
A comment before the `...` leads the `RestElement` on the wire, as one before a decorated
identifier's binding leads the identifier; one after the `...` leads the argument, as on an
undecorated rest.

acorn-typescript rejects a decorated rest parameter outright, so this is a parser
divergence (`expected_ours.json`; `expected_svelte.json` the canonical parser's error) —
the correction [parameter_rest](../parameter_rest_svelte_divergence/) states. prettier
formats every case to the input.

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections).
