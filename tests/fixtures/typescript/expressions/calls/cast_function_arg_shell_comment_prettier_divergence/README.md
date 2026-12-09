# cast_function_arg_shell_comment_prettier_divergence

A comment written inside the parens around a cast-wrapped function argument. Where the
printer keeps those parens — an arrow needs them under `as` / `satisfies`, and tsv keeps a
redundant shell around a `function` for its comments (a `//`, an own-line block, a run of
blocks, a multi-line block, a trailing `//`) — the comment stays inside them, printed after the
`(`, so it leads nothing and the argument still hugs. Prettier moves it outside the parens,
where it leads the argument, and its next pass breaks every argument out.

```
// tsv                            // prettier (fixed point)
fn((/* c */ (e) => {              fn(
	a(e);                             /* c */ ((e) => {
}) as T);                             a(e);
                                    }) as T
                                  );
```

A glued block in a **redundant** shell is the parity half: the shell is not printed, the
comment leads the argument, and tsv breaks the arguments out in one pass, landing on
prettier's fixed point. `unformatted_ours_redundant_shell` holds that spelling; prettier's
first pass hugs it and its second breaks it out (`audit_signature_redundant_shell.txt`).

## Reason

Which side of the paren the comment sits on is authorship: tsv keeps it where it was
written, as it does inside an arrow body's required parens, and the hug follows from
prettier's own rule read against that output — `shouldExpandLastArg` refuses only an
argument with a leading or trailing comment, and a comment after the `(` is neither.
Prettier's first pass hugs these arguments too; only the relocation makes its fixed point
break out.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
