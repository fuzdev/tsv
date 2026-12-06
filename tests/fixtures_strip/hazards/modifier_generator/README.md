# modifier_generator

A blanked modifier that opens a generator method after a field with no `;` becomes a `;`, or the `*` would multiply the previous initializer (`a = 1 * gen() {}`, a syntax error) — the computed-key hazard of `modifier_computed_key` with a `*` for the `[`.
