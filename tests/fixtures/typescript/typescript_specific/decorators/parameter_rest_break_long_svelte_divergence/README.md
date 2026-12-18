# Parser correction: a decorated rest parameter at the print width

Once the parameter list breaks, a decorator and its rest parameter are one group joined by a
`line`, as for any decorated parameter
([parameter_decorator_break_long](../parameter_decorator_break_long/)): the pair stays on
one line at exactly 100 columns and breaks after the decorator at 101. A sole rest parameter
never hugs — prettier's `shouldHugTheOnlyFunctionParameter` takes no rest, and a decorator
declines the hug anyway — so the list breaks before its object type expands.

acorn-typescript rejects a decorated rest parameter outright, so this is a parser
divergence (`expected_ours.json`; `expected_svelte.json` the canonical parser's error) —
the correction [parameter_rest](../parameter_rest_svelte_divergence/) states. prettier
formats every case to the input.

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections).
