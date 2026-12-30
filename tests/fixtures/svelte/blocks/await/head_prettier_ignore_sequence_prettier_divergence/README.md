# Frozen sequence ahead of a shorthand `{#await}` head's `then`

A `// prettier-ignore` freezes the head of a shorthand `{#await … then}`. When the head is a
sequence, the pair the author wrote around it prints around the frozen text
(`(a  +  b, f<T>) then c`), as it does ahead of an `{#each}`'s `as`. Without it the head ends on
an instantiation's `>` with `then` on the same line inside `<pre>`, which acorn-typescript, the
parser Svelte hands the head to, reads as a comparison's operand, so the block does not parse.

tsv: the directive on its own line and `(a  +  b, f<T>) then c` below it
Prettier: keeps the pair but not the freeze. It reads no directive on a line of its own there and
reformats the head (`output_prettier`); from the shell spelling it freezes once, moves the
directive to the `{#await` line, and loses it on the next pass (`audit_signature_shell`)

## Reason

The pair is a sequence's own at every other head keyword, and frozen text has no printer to
give it another. The directive keeps its own line so that it stays honored.

See
[conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
