# signature_after_brace

A blanked bodiless member — an overload, an abstract method, an index signature — after a member ending in `}` (a method, an arrow-valued field, a static block) starts with a `;`, as ts-blank-space writes one after any JS whose last byte is not `;`. Nothing continues a `}`, so the `;` is redundant there but harmless; after a field ending in `;` (the last overload) the blank stays plain. Where a field left open does need it, see `signature_before_computed_key`.

## Divergence

Node writes no `;` after a `}`. The same program; tsv follows ts-blank-space's bytes.
