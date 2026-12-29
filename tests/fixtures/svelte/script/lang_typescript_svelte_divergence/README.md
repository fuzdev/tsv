# Parser divergence: a script labelled `lang="typescript"`

Svelte reads a component as TypeScript where its first `lang` is `ts`, and `typescript` isn't, so
`fn<A | null>(null)` in the script is two comparisons to it. Only a preprocessor reads the label, and
it hands Svelte the script with its types gone.

**tsv parses that script as TypeScript** (`expected_ours.json`): the same text is a generic call, and
prints as one, as prettier prints it. The template takes no language from the label. It stays
JavaScript, as Svelte reads it, so `fn(a < b, c > d)` there passes two comparisons.

See [conformance_svelte_ts.md §TypeScript-mode gating](../../../../../docs/conformance_svelte_ts.md#typescript-mode-gating-tracked-over-acceptance).
