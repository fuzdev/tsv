# no_lang_line_break_prettier_divergence

Two shapes a line break ends in TypeScript and not in JavaScript, in a plain `<script>`.

- `a = b < c >⏎d` is one chain of comparisons. Prettier reads the instantiation `b<c>` and a
  second statement, and prints `a = b<c>;`, which Svelte refuses.
- `global⏎{ a; }` is the name and a block. Prettier reads a `global { … }` declaration and joins
  the lines, which Svelte refuses.

tsv reads both as Svelte does. `audit_signature_line_break.txt` holds prettier's output, which is no JavaScript.

See [conformance_prettier_svelte.md §Svelte: comparisons in a `<script>` with no `lang="ts"`](../../../../../docs/conformance_prettier_svelte.md#svelte-comparisons-in-a-script-with-no-langts).
