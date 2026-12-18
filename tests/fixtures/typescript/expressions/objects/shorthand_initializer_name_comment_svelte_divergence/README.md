# shorthand initializer, name comment - Svelte divergence

A shorthand property carrying an initializer (`{ a = 1 }`) with a block comment
between the name and the `=`. The comment keeps its authored position: the
property's own doc prints the whole `a1 = 1`, so the list's element→comma seam
must anchor past the initializer, not at the key.

## Why tsv Differs

`PropertyDefinition : CoverInitializedName` **is** a grammar production — it
exists so `ObjectLiteral` can cover `ObjectAssignmentPattern` — and the rejection
is layered on top as a Static Semantics early error: *"It is a Syntax Error if any
source text is matched by this production"*
([ecma262 §13.2.5.1](https://tc39.es/ecma262/#sec-object-initializer-static-semantics-early-errors)).
That wording is the one the reject-vs-defer line
([conformance_tsc.md](../../../../../../docs/conformance_tsc.md#the-reject-vs-defer-line))
otherwise reads as grammar in disguise, which rejects. A **cover** production is the
stated exception: it is not only an error hook but the parse of a valid pattern until a
later token proves otherwise (`({ a = 1 } = x)`), so the parse that builds it keeps it.
tsv's parser defers the error to the diagnostics layer, as tsc's parser does, so the
formatter keeps formatting everything well-formed.

**Acorn-typescript** (used by Svelte's parser) enforces the early error and rejects:

```typescript
({ a = 1 }); // ❌ acorn: "Shorthand property assignments are valid only in destructuring patterns"
```

acorn-typescript is tsv's AST-**shape** target but not its correctness oracle; for
validity the oracle is tsc, whose parser accepts and whose checker reports TS1312
(*"Did you mean to use a ':'?"*). See
[conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections).

## Expected behavior

- **tsv parser**: parses, as a `Property` with `shorthand: true` whose `value` is
  an `AssignmentPattern` spanning the whole `a1 = 1` — the shape acorn gives every
  shorthand initializer it reads (see `expected_ours.json`)
- **Svelte/acorn**: fails to parse (see `expected_svelte.json` with `{"error": "failed to parse"}`)
- **prettier**: formats to exactly this input — so the fixture also pins formatting
  agreement, which is the claim a Rust test cannot make against a live oracle

The **destructuring** spelling of the same binding (`const { a /* c */ = 1 } = x`)
is an ordinary pattern both parsers accept, and is covered by
[stripped_paren_interior_comment](../../destructuring/stripped_paren_interior_comment/);
every valid `{ a = 1 }` is refined to a pattern before it is printed, so the
*literal* one is reachable only where the early error is deferred: here, and on a
compound operator's left
([compound_literal_target](../../assignment/compound_literal_target/)).
