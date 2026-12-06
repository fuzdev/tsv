# field_named_modifier

A field named `get`, `set` or `static` with no initializer: once its `?` / `!` and annotation blank, the name would prefix the next member as that keyword (`get⏎foo() {}` reads a getter named `foo`). The first of them blanked becomes a `;` — the `?` / `!` when there is one, else the annotation's `:` — whatever ends the field, as ts-blank-space writes it.

## Divergence

Node writes the `;` after a blanked `?` / `!` rather than in place of it, one column later. The same program; tsv follows ts-blank-space's bytes.
