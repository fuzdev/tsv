# Parser correction: a decorated rest parameter where tsc's checker refuses the decorator

The positions where tsv parses a parameter decorator but tsc's checker reports TS1206
(`Decorators are not valid here`), such as a function declaration or expression, an object-literal
method, an ambient `declare function`, an overload signature, a class method overload and
an abstract method. A rest parameter takes its decorators in each of them exactly as the
other parameters there do ([parameter_bodyless_signature](../parameter_bodyless_signature_prettier_divergence/)):
the placement rule is the checker's, which tsv defers to the diagnostics layer. Several of
these positions print through the signature parameter path rather than the value one, so
both carry a decorated rest. A callback whose decorator argument breaks
(`foo(x, function (@dec(() => { … }) ...i) {})`) forces its parameter list open, so it does
not hug into the call — the decorated sibling's answer; `unformatted_ours_inline` authors the
call on one line, the form a hug would keep, and normalizes to the input with tsv alone.

`fn8` adds the optional marker, `...h?` — invalid (TS1047), deferred too, and kept, as on an
undecorated rest ([rest_optional_param](../../rest_optional_param_prettier_divergence/)).

**Svelte's parser** rejects a decorated rest parameter in every position
(`expected_ours.json`; `expected_svelte.json` the canonical parser's error) — the correction
[parameter_rest](../parameter_rest_svelte_divergence/) states.

**prettier** rejects the file, as it rejects a decorated identifier parameter in these
positions: `prettier_rejects.txt` pins the first error it draws, and rule F6 live-verifies
that it still rejects. The format side is tsv's own: each decorated rest prints as its
decorated sibling does, with the `...` before the binding.

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections)
and [conformance_prettier_ts.md §Prettier rejects valid input](../../../../../../docs/conformance_prettier_ts.md#prettier-rejects-valid-input),
and the frame's decision rules in [conformance_prettier.md](../../../../../../docs/conformance_prettier.md).
