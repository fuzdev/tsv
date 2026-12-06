# signature_first_member

A class's first member reads the `;` state the class head left: the statement before the class (`f()`, no `;`), or the superclass (`extends B`). A bodiless first member after either starts with a `;`, as ts-blank-space writes it; after a statement ending in `;` (`let a = 1;`) it blanks plain. The class's own name sets no state, as ts-blank-space never visits it.

## Divergence

Node writes no `;` at a first member. The same program; tsv follows ts-blank-space's bytes.
