# signature_first_member_nested_in_template

A class substituted into a template, or passed to a dynamic `import(`, reads at its first member the state of the token before it, which ts-blank-space visits as a node: a template's head or middle, ending in the `{` of its `${` (whatever its text ends with, `b;` included), and the `import` callee. A bodiless first member starts with a `;` there, though the statement before the template ends in one. A tagged template's tag already leaves that state.

## Divergence

Node writes no `;` at a first member. The same program; tsv follows ts-blank-space's bytes.
