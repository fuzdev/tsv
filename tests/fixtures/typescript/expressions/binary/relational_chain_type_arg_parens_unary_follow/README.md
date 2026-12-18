# relational_chain_type_arg_parens_unary_follow

A comparison chain whose right operand opens with a unary `+` or `-` — `f < T > +c` — keeps a paren pair around its `<` operand: `a1 = (f < T) > +c`, `a4 = (new f() < T) > -c`.

tsc takes a type argument list in an expression only where the next token can follow one (`canFollowTypeArgumentsInExpression`), and it refuses `+` and `-` there before it asks about a line break: in that position they are unary operators, not binary ones. So to tsc, and to tsv, `f<T>⏎+c` is the comparison `(f < T) > +c` whatever its spacing, after a name, a member, a `new` callee or inside an argument list. acorn-typescript — the parser Svelte uses — agrees on one line but holds the list past a line break, reading `(f<T>) + c`: an instantiation added to `c`, which a type strip turns into `f + c`. That reading is its own miss, not a grammar tsv follows: see [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections) (the entry "A `<`, `+` or `-` after a would-be type-argument close").

A bare `f < T > +c` keeps the ambiguity: tsc reads it as the input, but once a break lands past the `>`, acorn-typescript reads the instantiation again. The pair around the `<` operand is the spelling every parser reads as the same comparison — tsv's relational-chain rule, and prettier's own rule for a `<` comparison on the left of a `>`, which prints the same pair.

The `b` cells bound the class from the other side: past a line break every other follower keeps the list — a free-standing next statement, a call, a tagged template, a binary operator — for all three parsers.

## Variants

`unformatted_line_break` writes every cell bare with the follower on its own line (`f<T>⏎+c`) — the spelling whose reading tsc and acorn-typescript split on. tsv and prettier read tsc's comparison and normalize it to `input.svelte`. The Svelte-side reading of that variant has no fixture shape (a variant carries no parse divergence), so tsv's tree is pinned in `tests/instantiation_line_break_unary_follow.rs`.

`unformatted_same_line` writes the `a` cells bare on one line (`f<T> + c`), where all three parsers already read the comparison.
