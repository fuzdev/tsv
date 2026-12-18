# `let` leading an expression tag keeps its pair — Svelte + prettier divergence

`let` is no `ReservedWord`; as a name it is barred only by the strict-mode bullet of
ecma262's identifier early errors, which tsv defers, so `let` is an ordinary
`IdentifierReference` in every template expression (`{a + let}`, `title={let}`,
`{#if let}`) as it is in a `<script>`.

One position gives the word a second reading: the start of an expression tag. A tag that opens
on the word `let` (or `const`) is a **declaration tag** (`{let a = 1}`), whichever way it
continues — Svelte and tsv both test for the word before reading anything after it. So the
pair around a leading `let` is load-bearing: `{(let)}` is the expression `let`, while `{let}`
is a declaration tag with no declaration, which no parser accepts. The printer keeps one pair,
on the identifier alone, wherever `let` is the tag expression's leftmost token (`{(let) + 1}`,
`{(let).a}`, `{(let)[0]}`, `` {(let)`text`} ``, `{(let)++}`, `{(let)?.a}`, through a cast:
`{(let) as A}`, and inside a `<pre>`) — the same rule a for-of head applies to its left side —
and strips the redundant ones (`unformatted_ours_parens`). A `<textarea>` reads its content as a
sequence, where no declaration tag exists, so `{let}` stays bare there, as does a tag whose
`let` follows a comment (`{/* c */ let}`), which the word test does not skip, and a value that
opens on a pair of its own, an assignment's or a sequence's (`{(let = 1)}`, `{(let, a)}`).

## What each side does

- **Svelte** parses a template expression as module code, where the strict-mode bar holds, and
  rejects every tag here (`The keyword 'let' is reserved`). `expected_svelte.json` holds the
  parse-failure marker.
- **prettier** (via prettier-plugin-svelte) reaches the template through Svelte's parser and
  inherits that verdict, so no format oracle exists — `prettier_rejects.txt`.
- **tsv** accepts and formats the input as a fixed point — `expected_ours.json`.

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../docs/conformance_svelte_ts.md#typescript-corrections)
("A strict-mode-reserved word as a name") for the deferral, and
[conformance_prettier_svelte.md §Svelte: prettier inherits Svelte's parse verdict](../../../../../docs/conformance_prettier_svelte.md#svelte-prettier-inherits-sveltes-parse-verdict)
for the formatter half.
