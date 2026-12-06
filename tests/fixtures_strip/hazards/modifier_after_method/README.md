# modifier_after_method

A blanked first modifier before a method's generator `*`, computed key or key named `in` / `instanceof` starts with a `;` after JS whose last byte is not `;` — here a method's `}` — as ts-blank-space writes it; after a field ending in `;` it blanks plain. Where a field left open does need it, see `modifier_generator` and `modifier_operator_key`.

## Divergence

Node writes the `;` after a field ending in `;` as well. The same program; tsv follows ts-blank-space's bytes.
