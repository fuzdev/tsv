# signature_first_member_nested_in_key

A class nested in a member reads, at its first member, the `;` state the member's key left: ts-blank-space visits a field's key — an identifier, a string, a private name, a number, after `static` or `accessor`, before a blanked `!` and annotation — and a method's key, so a bodiless first member (or a first member whose blanked modifier precedes a computed key or a generator's `*`) of a class in the field's initializer or in the method's parameter pattern starts with a `;`, though the member before ends in one. A constructor has no key node in ts-blank-space's AST, so a class in its parameters reads the state the member before left (`d = 1;`) and blanks plain.

## Divergence

Node writes no `;` at a first member. The same program; tsv follows ts-blank-space's bytes.
