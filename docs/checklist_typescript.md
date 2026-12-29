# TypeScript Language Support

Comprehensive reference for TypeScript/JS language features supported by tsv's parser and formatter.

## Coverage

Every syntax feature of the published ECMAScript standard is supported, as enumerated below — through **ES2025**, the most recent edition that added grammar (import attributes; its two RegExp additions ride the opaque regex body, see [Regular Expressions](#regular-expressions)). ES2026 added library APIs only, no new syntax. The `using` declarations of the Explicit Resource Management proposal, not yet in a published edition, are supported too — see [Explicit Resource Management](#explicit-resource-management). On the TypeScript side every construct the `tsc` oracle parses is parsed here, down to its newest contextual keyword (`defer`); the `conformance:ts-fixtures` and `conformance:ts-repo` gates pin those oracles' versions, so this doc names none.

Annex B's web-browser-host grammar is excluded by design; core sloppy-mode constructs are parsed at a `Script` goal (see [Out of Scope](#out-of-scope)). ECMAScript conformance is measured against test262 (see [conformance_test262.md](./conformance_test262.md)). Constructs tsv does not parse — all of them TC39 proposals — are listed under [Future Work](#future-work).

**On proposal maturity**: this doc deliberately carries **no TC39 stage labels**. A stage can change at any TC39 meeting, and no gate here can catch a label that has gone stale — so a stage quoted in this file would be a claim nothing keeps honest. Year tags on shipped features (`- ES2020`) are a different thing: an edition is a historical fact and does not rot, so those stay. For a construct's current stage, read the oracle — the TC39 proposals repository.

**Spec References**:

- ECMAScript spec: `../../ecma262/spec.html` (see [CLAUDE.md](../../ecma262/CLAUDE.md))
- Test262 suite: `../../test262/test/` (see [CLAUDE.md](../../test262/CLAUDE.md))
- Test262 features: `../../test262/features.txt` (the upstream feature-flag list)

---

# Supported Features

## Lexical Grammar

Foundation for all parsing.

### Tokens & Whitespace

- Whitespace tokens — ECMAScript WhiteSpace (space, tab, VT, FF, NBSP, ZWNBSP/U+FEFF, other Zs)
- Line terminators (LF, CR, CRLF, LS/U+2028, PS/U+2029)
- Unicode BOM handling (intentional divergence: tsv strips BOM)
- Hashbang comments (`#!/usr/bin/env node`, terminated by any line terminator) - ES2023; read only at the start of a whole file (behind a leading BOM too), never in a Svelte `<script>` or template expression ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections))

### Comments

- Line comments (`// comment`)
- Block comments (`/* comment */`)
- JSDoc comments (`/** @param */`)
- Nested comment handling
- Comment preservation in AST
- Leading/trailing comment attachment
- Nestled pairs — two **indentable** block comments the author left byte-adjacent (`/** a⏎ *//** b⏎ */`, no separator at all) are ONE comment, so nothing may come between them at any position. Prettier merges them in its parse postprocess; tsv's parse is a drop-in wire that keeps reporting two, so the merge is the printer's comment view — see [comments.md §Two comments the author WELDED are one comment](./comments.md#two-comments-the-author-welded-are-one-comment-the-merged-view)
- `format-ignore` / `prettier-ignore` directive (`// format-ignore` emits the next construct, or the statement it trails, verbatim — see [directives.md](./directives.md))

### Identifiers

- ASCII identifiers (`foo`, `_private`, `$jquery`)
- Unicode identifiers (`π`, `日本語`) — full `ID_Start`/`ID_Continue` per UAX #31, including the `Other_ID_*` and NFKC-excluded code points (`゛` U+309B, …) that `XID_*` drops
- Escaped identifiers (`\u0041` = A) — a `UnicodeEscapeSequence` is an identifier character wherever `IdentifierStart` / `IdentifierPart` may appear, in both the `\uXXXX` and `\u{H+}` spellings, so an escaped name heads a construct exactly as its decoded spelling does (`fn<\u0054>(t, u)`, `{ [\u004B in U]: V }`, `\u0078 => 1`). Two consequences the *byte scans* must carry, not just the lexer: an escape does not end a name, so a keyword an escape follows is one longer identifier and no keyword at all (`keyof\u0041` is `keyofA`); and a lookahead resolves the escape through the LEXER's own decoder — so an escape the lexer rejects (a value past `U+10FFFF`, a lone surrogate) ends a name run there too — while leaving the decoded character's `ID_Start` / `ID_Continue` class unjudged, matching how it takes every byte `> 127` without that test. Prettier DECODES an escape it formats, so no plain fixed point holds one — a fixture pins the spelling with `// prettier-ignore` plus an `unformatted_*` variant
- Private identifiers (`#privateField`) - ES2022. `PrivateIdentifier :: # IdentifierName` is a single lexical token, so every reserved word is a valid name (`#default`, `#class`, `#true`) and nothing may sit between the `#` and the name (`# a` is not a private name). `#constructor` is the one reserved private name, by the `ClassElementName` early error. A private name is a member like any other, including under `new` (`new this.#a()`, `new A.#b()`, and on through the chain — `new this.#a.c()`)
- Contextual keywords as names — the type keywords (`string`, `number`, `boolean`, `any`, `unknown`, `never`, `object`, `symbol`, `bigint`, `undefined`) plus `async`/`from`/`as`/`satisfies` are ordinary `BindingIdentifier`s, so one names a variable, a `function` declaration OR expression, a `declare function`, a class, a type parameter, a rest parameter, and an import-equals module reference alike (`declare function string(): void`, `const f = function string() {}`, `class C { m<string>() {} }`, `function fn(...string: any[]) {}`, `import x = string`). `await` qualifies only at `Goal::Script`
- Strict-mode-reserved words as names — all nine of `implements` / `interface` / `let` / `package` / `private` / `protected` / `public` / `static` / `yield` are `BindingIdentifier`s in every position above, and `LabelIdentifier`s and `infer` type-parameter names besides (`var let = 1`, `function f(yield) {}`, `class implements {}`, `function f(private) {}`, `import x = let.y`, `interface A extends yield {}`, `private: for (;;) break private;`, `type T = X extends Y ? infer let : never`). One bullet of §sec-identifiers-static-semantics-early-errors bars the whole list, and it is a Static Semantics early error, not a production — `let` is no `ReservedWord`, and `BindingIdentifier[Yield, Await]` admits `yield` unconditionally — so tsv defers it. acorn rejects them; tsc's parser and prettier accept, and no `expected.json` oracle exists, so the shapes are pinned by [`tests/strict_reserved_word_as_name.rs`](../tests/strict_reserved_word_as_name.rs). Where a word has a competing syntactic role, one token of lookahead settles it exactly as tsc does: `implements` after `class` opens a heritage clause only before an identifier-or-keyword, and an accessibility keyword is a parameter modifier only before a same-line binding. Three grammar boundaries hold, each because the spec wrote a *production* rather than an early error: `IdentifierReference` and `LabelIdentifier` keep their `[~Yield]` / `[~Await]` guards, so `function* g() { o = { yield }; }` and `async function h() { await: ; }` reject while the binding channel admits both words inside those same functions; `ExpressionStatement`'s `[lookahead ∉ { let [ }]` keeps `let[0] = 1` and `for (let[0] of a)` rejected even though `let;` / `x = let` / `let.x = 1` parse — a for-head reads that same lookahead (`for (let in o)`, `for (let; ;)` are expression heads) while a for-of head's own `[lookahead ∉ { let }]` is wider and rejects `for (let of x)` / `for (let.x of y)`; and a labelled item is still never a lexical or function declaration (`label: let x = 1`, `lbl: function f() {}`, `lbl: function f(): void` reject — the `FunctionDeclaration` arm's own early error, whose Annex B relaxation is out of scope). Every other single-statement position bars a lexical, function or class declaration too (`if (a) const x = 1;` rejects). What every such position also settles is the reading of `let` — the reference there (`L: let ⏎ x = 1;` is two statements), with `let [` left no reading at all (`if (a) let [a] = b;` rejects). `await` additionally keeps its **goal** bullet in every channel — reserved as a name under `Goal::Module`, ordinary at `Goal::Script`. See [conformance_svelte_ts.md](./conformance_svelte_ts.md#typescript-corrections)
- Contextual keywords as labels and `infer` names — `async: for (;;) break async;`, `string: while (0) continue string;`, `type A<T> = T extends Array<infer string> ? string : never`; acorn accepts these too, pinned by [labeled/contextual_keyword_name](../tests/fixtures/typescript/statements/labeled/contextual_keyword_name/) and [infer/contextual_keyword_name](../tests/fixtures/typescript/types/infer/contextual_keyword_name/)
- Reserved word restrictions

---

## Literals

### Numeric Literals

- Decimal integers (`42`, `0`)
- Decimal floats (`3.14`, `.5`, `5.`)
- Exponential notation (`1e10`, `1E-5`)
- Hexadecimal (`0xFF`, `0XFF`)
- Octal (`0o77`, `0O77`)
- Binary (`0b1010`, `0B1010`)
- Numeric separators (`1_000_000`) - ES2021
- BigInt literals (`123n`, `0xFFn`)

### String Literals

- Single quotes (`'text'`)
- Double quotes (`"text"`)
- Escape sequences (`\n`, `\t`, `\\`, `\'`, `\"`)
- Hex escapes (`\x41`)
- Unicode 4-digit (`\u0041`)
- Unicode codepoint (`\u{1F600}`) — the spec caps the code point's VALUE (≤ U+10FFFF), not its digit count, so leading zeros are unbounded in both a string (`'\u{0000000000000041}'`) and an identifier (`const \u{0000061} = 1`)
- Surrogate pairs (`'\uD83D\uDE00'`) — a lead escape followed by a trail escape joins into one code point, and the pairing is a property of the code UNITS, so it is spelling-agnostic: the braced (`'\u{D83D}\u{DE00}'`) and mixed forms decode identically. An UNPAIRED half is well-formed grammar tsv cannot represent — see [conformance_svelte_ts.md](./conformance_svelte_ts.md#typescript-corrections)
- Line continuation (`\` at EOL)
- Null character (`\0`)

A **raw `LineTerminator` inside a string literal** other than `<LS>` / `<PS>` is rejected (`Unterminated string
literal`), as ECMA-262 §sec-literals-string-literals requires — `DoubleStringCharacter :: SourceCharacter but
not one of " or \ or LineTerminator`, beside which `<LS>` and `<PS>` are alternatives of their own — and as acorn and Svelte do; only a
`LineContinuation` (a `\` immediately before the terminator) may span lines.

### Template Literals

- Basic templates (`` `text` ``)
- Substitutions (`` `${expr}` ``)
- Nested templates
- Tagged templates (`` tag`text` ``)
- Raw strings (`String.raw`)

### Boolean & Null

- `true`, `false`
- `null`
- `undefined` (identifier, not literal)

### Regular Expressions

The pattern body and the flag run are **opaque** — carried verbatim as source slices, never
parsed. This is what the spec asks a lexer for, not a shortcut: the `RegularExpressionBody` /
`RegularExpressionFlags` productions exist so "the input element scanner [can] find the end of
the regular expression literal", and the text they cover is "subsequently parsed again using
the more stringent ECMAScript Regular Expression grammar"
(ecma262 §sec-literals-regular-expression-literals). So the lexer scans only far enough to find
the literal's end — tracking `\` escapes and `[…]` class nesting so a `/` inside either doesn't
terminate early, and rejecting an unterminated or empty literal. Everything below therefore
round-trips, at every flag and every pattern grammar, including ones newer than this list:

- Basic patterns (`/pattern/`)
- Flags: `d` (indices), `g`, `i`, `m`, `s`, `u`, `v` (unicodeSets), `y`
- Character classes (`[a-z]`, `\d`, `\w`), escapes in patterns
- Division vs regex disambiguation

That second, stringent parse is an **early error** — "It is a Syntax Error if
`IsValidRegularExpressionLiteral(RegularExpressionLiteral)` is false" — which places it with
the other early errors tsv defers (see [Out of Scope](#out-of-scope)). So an invalid flag
(`/a/qqq`), a duplicate flag (`/a/gg`), and an invalid pattern (`/(?zz:a)/`, `/a{2,1}/u`) all
parse here while acorn rejects them; prettier's parser is likewise regex-opaque and formats all
four. The formatter re-emits the body verbatim and never needs the pattern grammar, so the
whole check is one self-contained spec operation for the diagnostics layer to run: flags ⊆
`{d,g,i,m,s,u,v,y}` with no repeats, then `ParsePattern(patternText, u, v)`.

What the lexer *does* enforce is the flags production exactly — `IdentifierPartChar`, i.e.
`UnicodeIDContinue` or `$`. That admits no backslash, so a unicode-escaped flag (a `\u` escape
written in the flags position) is not a flags production at all and is rejected, matching acorn.

---

## Expressions

### Primary Expressions

- `this` keyword
- Identifier references
- Literal expressions
- Array literals (`[1, 2, 3]`)
- Object literals (`{a: 1, b: 2}`)
- Parenthesized expressions (`(expr)`)
- Regular expression literals

### Array Literals

- Empty arrays (`[]`)
- Element list (`[1, 2, 3]`)
- Trailing commas (`[1, 2,]`)
- Sparse arrays / elisions (`[1, , 3]`)
- Spread elements (`[...arr]`)
- Numbers-only arrays pack as a fill (prettier's `isConciselyPrintedArray`), each item measured WITH its comma — a line breaks where the next item's comma would pass column 100, and a glued block comment travels with its item; pinned by [arrays/fill_long](../tests/fixtures/typescript/expressions/arrays/fill_long/) and [arrays/fill_glued_comment_long](../tests/fixtures/typescript/expressions/arrays/fill_glued_comment_long/)
- A blank line the author left between two fill items survives, and its hard break expands the array ([arrays/fill_blank_lines](../tests/fixtures/typescript/expressions/arrays/fill_blank_lines/))
- A comment inside a signed literal's own argument (`-/* c */ 1`) refuses the fill — the array prints one per line — and a doubled sign (`- -1`) is not a signed number at all ([arrays/fill_signed_operand](../tests/fixtures/typescript/expressions/arrays/fill_signed_operand/))

### Object Literals

- Property definitions (`{a: 1}`)
- Shorthand properties (`{x, y}`)
- Computed properties (`{[expr]: value}`)
- Spread properties (`{...obj}`) - ES2018
- Method definitions (`{method() {}}`)
- Getter definitions (`{get x() {}}`)
- Setter definitions (`{set x(v) {}}`)
- Async methods (`{async method() {}}`)
- Generator methods (`{*gen() {}}`)
- `__proto__` property

### Member Expressions

- Dot notation (`obj.prop`)
- Bracket notation (`obj["prop"]`)
- Computed access (`obj[expr]`)
- Chained access (`a.b.c`)
- Private field access (`obj.#field`)
- Optional chaining (`obj?.prop`) - ES2020
- Optional bracket (`obj?.[key]`) - ES2020

### Call Expressions

- Function calls (`fn()`)
- Method calls (`obj.method()`)
- Chained calls (`a().b()`)
- Arguments list
- Spread arguments (`fn(...args)`)
- Optional call (`fn?.()`) - ES2020
- Tagged template calls (`` tag`str` ``)

### New Expressions

- `new Constructor()`
- `new Constructor` (no parens)
- Chained new (`new a.b()`)
- `new.target` meta-property

### Super

- `super()` in constructors
- `super.method()` in methods
- `super[prop]` computed access

### Unary Operators

- `delete expr`
- `void expr`
- `typeof expr`
- Unary `+` and `-`
- Bitwise NOT `~`
- Logical NOT `!`
- `await expr` (in async)
- `yield expr` (in generators)
- `yield* expr` (delegation)
- Operand parenthesization preserved where dropping parens would merge tokens — a same-sign `+`/`-` operand stays wrapped (`+(+x)` not `++x`, `-(--x)` not `---x`, `+(++x)` not `+++x`)

### Update Expressions

- Prefix increment (`++x`)
- Prefix decrement (`--x`)
- Postfix increment (`x++`)
- Postfix decrement (`x--`)
- Operand parenthesization preserved for every operand looser than a member access — `(a * b)++`, `(-b)++`, `(a = b)++`, `((a) => a)++`, `(a as T)++`, and postfix-only for an instantiation (`(f<T>)++`)

### Binary Operators

- Arithmetic: `+`, `-`, `*`, `/`, `%`
- Exponentiation: `**` - ES2016
- Comparison: `<`, `>`, `<=`, `>=`
- Equality: `==`, `!=`, `===`, `!==`
- Bitwise: `&`, `|`, `^`, `<<`, `>>`, `>>>`
- Logical: `&&`, `||`
- Nullish coalescing: `??` - ES2020; a bare `||` / `&&` operand on either side is a syntax error, parenthesized it parses — [nullish_mix_invalid](../tests/fixtures/typescript/expressions/logical/nullish_mix_invalid/)
- `in` operator
- `instanceof` operator

### Assignment Operators

- Simple assignment: `=`
- Compound: `+=`, `-=`, `*=`, `/=`, `%=`, `**=`
- Compound: `&=`, `|=`, `^=`, `<<=`, `>>=`, `>>>=`
- Logical assignment: `&&=`, `||=`, `??=` - ES2021
- Destructuring assignment

### Conditional Operator

- Ternary (`a ? b : c`)
- Nested ternaries
- Operator precedence

### Comma Operator

- Sequence expressions (`a, b, c`)
- Operand breaking on print width, keyed on the parent position (statement / `for` head indent their continuations, a `return`/`throw` argument and an arrow body hang inside the parens, everything else aligns)

### Arrow Functions

- Expression body (`x => x + 1`)
- Block body (`x => { return x; }`)
- Single parameter (`x => x`)
- Multiple parameters (`(a, b) => a + b`)
- No parameters (`() => expr`)
- Rest parameters (`(...args) => {}`)
- Default parameters (`(x = 1) => x`)
- Destructured parameters
- Async arrows (`async () => {}`, `async <T>(a: T) => a`). Without the `=>` behind its parameters, `async` is a name, and what follows is a call, type arguments or a comparison (`async<T>(a)`, `async < 1`), or ends one (`f(async < a, b > (c))` is a call with type arguments behind `async`)
- Return-type annotation in a conditional's consequent — kept only when a second `:` follows the arrow (`a ? (b): c => d : e`); otherwise the `:` is the conditional's and the head is a parenthesized expression (`a ? (b) : c => d`), tsc's rule (acorn rejects the latter). A head tsc reads as a signature without asking (`()`, `(...a)`, `(a: T)`, `(a?: T)`, `(public a)`, and each behind `async`) is committed instead, which lifts the rule inside its body — see `tests/fixtures/typescript/expressions/arrow/return_type_ternary_consequent/`. A parameter list is a fresh frame, so a default there may be an annotated arrow with no second `:` (`a ? (x = (y): T => z) => w : v`, tsc's `parseInitializer`) — see `tests/fixtures/typescript/expressions/arrow/return_type_ternary_consequent_param_default/`

### Function Expressions

- Anonymous (`function() {}`)
- Named (`function name() {}`)
- Generator (`function*() {}`)
- Async (`async function() {}`)
- `async [no LineTerminator here] function` — across a line break `async` is a plain identifier at every site that recognizes the shape (the primary expression, the `new` callee, a heritage atom): `new async⏎function f() {}` is `new async;` plus a declaration, `class A extends async⏎function () {} {}` a syntax error (acorn `canInsertSemicolon`)
- Async generator (`async function*() {}`)

### Class Expressions

- Anonymous (`class {}`)
- Named (`class Name {}`)
- With extends (`class extends Base {}`)

### Dynamic Import

- `import()` expression - ES2020
- `import.meta` meta-property
- Phased dynamic import (`import.source(…)` / `import.defer(…)`) — the Source Phase Imports / Deferring Module Evaluation proposals, not yet standard; tsv-native, acorn rejects (see [conformance_svelte_ts.md](./conformance_svelte_ts.md#import-phase-proposals))

---

## Statements

### Block & Empty

- Block statement (`{ }`)
- Empty statement (`;`)
- Expression statement

### Control Flow

- `if` statement
- `if...else`
- `else if` chains
- `switch` statement
- `case` clauses
- `default` clause — at most one per `switch` (`CaseBlock` holds one `DefaultClause`); a second is a syntax error, as it is for acorn and tsc (TS1113), while a nested switch keeps its own — [default_duplicate_invalid](../tests/fixtures/typescript/statements/switch/default_duplicate_invalid/)
- Fall-through handling

### Loops

- `while` loop
- `do...while` loop
- `for` loop — its head is `[~In]` (`LexicalDeclaration[~In]` / `VariableDeclarationList[~In]` / `Expression[~In]`), so a bare `in` ends a declaration's initializer or the expression head rather than extending it (`for (let a = b in c; ;)`, `for (let a = () => b in c; ;)` reject, as for acorn). Any bracketing position under the head restores `[+In]` — including every parameter list, since a parameter default is an `Initializer[+In]` and `ArrowParameters` takes no `[In]` (`for (let a = (x = b in c) => {}; ;)` parses)
- `for...in` loop — its declaration takes no initializer (`for (var a = 0 in b)` is Annex B, below)
- `for...of` loop - ES2015; the iterable is an AssignmentExpression, so a bare comma sequence there is a syntax error (a for-in object, a full Expression, takes one) — [of_sequence_invalid](../tests/fixtures/typescript/statements/for/of_sequence_invalid/)
- `for await...of` loop - ES2018 — `await` heads the of-form alone (`ForInOfStatement`'s `for await ( … of … )`), so `for await (x in o)` and `for await (x; ;)` are syntax errors, as they are for acorn; the loop is an `[+Await]` production, so at `Goal::Script` a top-level `for await` is refused as a goal gate (only a module takes the loop there), and one in a non-async function body is refused at both goals, as acorn and tsc (TS1103) refuse it — [await_outside_async_invalid](../tests/fixtures/typescript/statements/for/await_outside_async_invalid/). A class static block is `[+Await]` and takes it, the static-semantics bar on `await` there deferred

### Jump Statements

- `break` statement
- `break` with label
- `continue` statement
- `continue` with label
- `return` statement
- `throw` statement

### Labeled Statements

- Labels on statements
- Labels on blocks

### Try/Catch/Finally

- `try...catch`
- `try...finally`
- `try...catch...finally`
- Catch binding (`catch (e)`)
- Optional catch binding (`catch { }`) - ES2019

### Debugger

- `debugger` statement

### Automatic Semicolon Insertion (ASI)

- Before `}`
- Before EOF
- After line terminator
- Restricted productions (`return`, `throw`, `break`, `continue`)
- Postfix `++`/`--` restrictions (no line terminator before; and no subscript after — an update expression is not a `LeftHandSideExpression`, so `a++[b]`/`a++.c`/`a++()` are rejected)
- Arrow function handling
- Hazardous patterns (`[`, `(`, `/`, `+`, `-`)

---

## Declarations

### Variable Declarations

- `var` declarations
- `let` declarations - ES2015
- `const` declarations - ES2015
- Multiple declarators (`let a, b, c`)
- Initializers (`let x = 1`)
- Destructuring patterns — a pattern binds only with an initializer (`BindingPattern Initializer`), so `let {a};`, `const [a]: T;` and a C-style `for (let {a}; ;)` head are syntax errors, as they are for acorn and tsc (TS1182). A for-in/of head's binding takes none, and neither does an ambient declaration (`declare const {a}: T;`, any declaration inside a `declare` namespace, module or global). tsv has no declaration-file mode, so a `.d.ts`'s pattern with neither an initializer nor `declare` rejects — [destructuring_initializer_invalid](../tests/fixtures/typescript/statements/variable_declaration/destructuring_initializer_invalid/)

### Destructuring Patterns

- Object patterns (`const {a, b} = obj`)
- Array patterns (`const [a, b] = arr`)
- Nested patterns
- Default values (`{a = 1} = {}`)
- Renaming (`{a: b} = obj`)
- Rest patterns (`{...rest}`, `[...rest]`)
- Rest parameter as a binding pattern (`function f(...[a, b]) {}`, `(...{ a }) => {}`)
- Computed properties in patterns
- Binding vs assignment targets: a declaration's, parameter's or catch clause's pattern
  holds only identifiers and nested patterns, so a parenthesized target (`let [(a)] = x`)
  or a member target (`let [a.b] = x`) is a syntax error; an assignment pattern takes both
  (`[(a)] = x`, `[a.b] = x`), including one nested in a binding default
  (`let { a = [(b)] = x } = y`). A Svelte block or `{@const}` pattern is read as an
  assignment target and takes both too —
  [paren_target](../tests/fixtures/typescript/expressions/destructuring/paren_target/),
  [member_target](../tests/fixtures/typescript/expressions/destructuring/member_target/)

### Function Declarations

- Named functions
- Generator functions (`function*`)
- Async functions (`async function`)
- Async generators (`async function*`)
- Default parameters
- Rest parameters

### Class Declarations

See [Classes](#classes) section for full details.

---

## Modules

ES2015 module syntax with ES2025 additions.

### Import Declarations

- Default import (`import x from 'mod'`)
- Named imports (`import {a, b} from 'mod'`)
- Namespace import (`import * as ns from 'mod'`)
- Combined (`import x, {a} from 'mod'`)
- Renamed imports (`import {a as b} from 'mod'`)
- String import name (`import {'str' as b} from 'mod'`) - ES2022
- Side-effect import (`import 'mod'`)
- Import attributes (`import x from 'y' with {}`) - ES2025
- Phased import (`import source x from 'mod'` / `import defer * as ns from 'mod'`) — the Source Phase Imports / Deferring Module Evaluation proposals, not yet standard; `defer` is TypeScript's newest contextual keyword. tsv-native, acorn rejects (see [conformance_svelte_ts.md](./conformance_svelte_ts.md#import-phase-proposals))

### Export Declarations

- Named exports (`export {a, b}`)
- Renamed exports (`export {a as b}`)
- Declaration exports (`export const x = 1`)
- Default export (`export default expr`); the value is an AssignmentExpression, so a bare comma sequence is a syntax error — [default_sequence_invalid](../tests/fixtures/typescript/modules/exports/default_sequence_invalid/)
- Default function (`export default function() {}`)
- Default class (`export default class {}`)
- Default interface (`export default interface Foo {}`)
- Re-exports (`export {a} from 'mod'`)
- String export name (`export {a as 'str'}`, `export {'str'} from 'mod'`) - ES2022
- Re-export all (`export * from 'mod'`)
- Re-export as namespace (`export * as ns from 'mod'`, `export * as 'str' from 'mod'`)

---

## Classes

### Class Structure

- Class declaration
- Class expression
- `extends` clause — any `LeftHandSideExpression` superclass (`extends Base`,
  `extends getMixin(B)`, `extends class {}`, `extends (a + b)`, `extends null`). A bare
  type-argument list is the class's super type arguments (`extends Base<T>`) unless the
  expression goes on past it — a call (`extends f<T>(b)`), a tag (`` extends f<T>`t` ``, the
  class's own list after it: `` f<T>`t`<U> ``) or a member past a line break
  (`extends f<T>⏎[0]`); on the list's own line `[`, `.` and `!` reject, as for tsc and acorn
  ([heritage/extends_instantiation_follower](../tests/fixtures/typescript/declarations/class/heritage/extends_instantiation_follower/))
- `constructor` method
- Instance methods
- Static methods
- Getter/setter methods
- Computed method names
- Generator methods
- Async methods
- Empty members (stray `;` skipped, matching acorn — prettier strips them)

### Field Declarations (ES2022)

- Public fields
- Private fields (`#field`)
- Static fields
- Static private fields
- Private methods
- Static initialization blocks (`static {}`) — `[+Await, ~Yield, ~Return]`: a `return` in the block itself is a syntax error, as it is for acorn and tsc (TS18041), while a function, method or arrow inside it takes one — [static_block_return_invalid](../tests/fixtures/typescript/declarations/class/static_block_return_invalid/)
- `#x in obj` (private field check) — the one production where a private name is an operand rather than part of a member access or a declaration, and it is in the grammar unconditionally. ⚠️ What confines it is `AllPrivateIdentifiersValid`, a *whole-Script* early error about **binding, not containment** — so `class C { m(y) { return #nope in y } }` is a syntax error too, and the Script rule even carries a direct-eval carve-out that re-runs it against the caller's private environment. Nothing local decides it, so tsv defers it, as tsc's parser and prettier do; acorn rejects. See [conformance_svelte_ts.md](./conformance_svelte_ts.md#typescript-corrections)

### TypeScript Class Features

**Accessibility Modifiers**:

- `public`
- `private`
- `protected`
- `readonly`

**Abstract Classes**:

- `abstract class`
- `abstract` methods
- `abstract` properties

**Class Modifiers**:

- `implements` clause
- Multiple `implements`
- `declare class`

**Decorators** (a TC39 proposal — not in any ECMAScript edition):

- Class decorators (`@decorator class C {}`)
- Decorated class expressions (`x = @dec class {}`)
- Method decorators
- Property decorators
- Accessor decorators
- Decorator factories (`@decorator()`)
- Type arguments on a decorator, with a trailing call (`@g<number>()`, `@a.b<T>()`) or without one across a line break (`@a.b<number>⏎class C {}`, a `TSInstantiationExpression` — prettier parenthesizes it, `@(a.b<number>)`, since it is no decorator member expression); on the same line `@a.b<number> class` is a comparison and rejects ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections))
- Parameter decorators (`fn(@dec x: T)`)
- Decorators on ambient class members (`declare class C { @dec m() {} }`)
- Decorators on ambient class declarations (`@dec declare class C {}`, `@dec declare abstract class C {}`)
- Decorators after `export` (`export @dec class C {}`) — position preserved relative to `export`
- Decorated class expression at an arrow body's leftmost position (`() => (@dec class {}).k`) — parenthesized, since a concise body cannot start with `@`

Note: Parameter decorators are legacy-TypeScript syntax (not part of the TC39 decorators proposal), but tsv parses them — the parser attaches them to the parameter's `decorators`, covered by `tests/fixtures/typescript/typescript_specific/decorators/parameter/`. They are accepted in the positions acorn's `parseAssignableListItem` reaches — function declarations/expressions, class methods and the constructor, object-literal methods, and ambient `declare function`s — on a rest parameter too, which acorn rejects because its `parseBindingList` takes a leading `...` before that decorator loop (see `tests/fixtures/typescript/typescript_specific/decorators/parameter_rest_svelte_divergence/`). They are **rejected** on arrow-function parameters (`(@dec a) => a`) and in type-member signatures (interface / type-literal method, call, construct, and accessor signatures) — acorn and prettier reject both, and tsc rejects the arrow form in its parser and the type-member one in its checker (TS1206) — covered by `tests/fixtures/typescript/typescript_specific/decorators/{parameter_arrow,type_member_signature}/`. The other divergence on this boundary is `async <T>(@dec a) => a`, which acorn alone accepts — that form takes a separate path through its arrow parsing where the decorator check is never reached; tsv rejects it to match tsc (see `tests/fixtures/typescript/expressions/arrow/async_generic/param_decorator_svelte_divergence/`).

Note: A DECORATED class expression cannot open an arrow's concise body — `@` is not a token `ConciseBody` admits, so `() => @dec class {}.k` is a syntax error for tsc and for prettier's own parser (tsv parses it, as acorn does, and prints the pair). The pair goes around the class alone, the same leftmost-token rule a leading object literal takes (`leftmost_arrow_body_parens_span`, prettier's `startsWithNoLookaheadToken`), and reaches every shape that rule does — member, call, ternary test, non-null, `as`, computed member, binary — plus the bare class body. An *undecorated* `class {}` opens a concise body fine and stays bare. Prettier drops the pair at all of them; see `tests/fixtures/typescript/expressions/arrow/body_leftmost_decorated_class_prettier_divergence/`.

Note: An ambient class *declaration* is a decorator target like its concrete counterpart — tsc reports nothing at all for `@dec declare class C {}` (parser and checker), unlike `@dec declare namespace`/`function`, which are TS1206. Covered by `tests/fixtures/typescript/typescript_specific/decorators/declare/`. The modifier keeps its `[no LineTerminator here]` binding: behind a decorator, a break before `class` leaves the decorator with nothing to attach to and tsv rejects with tsc (see `tests/fixtures/typescript/typescript_specific/decorators/declare_line_break_svelte_divergence/`). Because acorn assigns the `declare` flag on two different routes, its position in the wire JSON varies — before `decorators` for the statement route, after `body` for `declare abstract` and for `export declare` — reproduced in `write_class_declaration`.

Note: An ambient (`declare class`) member parses decorators exactly like a concrete member — TS's "decorators are not valid here" (TS1206) is a config-dependent early-error (tsc accepts `@dec declare field` under `experimentalDecorators`, rejects it under ES decorators), so the parser accepts structurally and defers the check to the diagnostics layer. Covered by `tests/fixtures/typescript/typescript_specific/declare/class/member_decorators/`.

Note: Two class members no decorator grammar reaches still keep a decorator list, because acorn keeps it: a **static block** (`@a static {}`, `decorators` after `body`) and a class **index signature** (`@a [k: string]: T;`, `decorators` after `typeAnnotation`). tsc reports TS1206 for both from its checker, so tsv parses and prints them, deferring the error (prettier drops the static block's list and throws on the index signature's — `tests/fixtures/typescript/typescript_specific/decorators/{static_block,index_signature}_prettier_divergence/`). A decorated constructor **implementation** (`@a constructor() {}`) is rejected, as acorn rejects it; a bodiless constructor signature keeps its decorators. A modifier on a static block (`public static {}`, `declare static {}`, `readonly static {}`) is rejected: the drop-in wire has no field for it, so it cannot be reprinted (the representability floor); acorn rejects it too.

**Other Features**:

- `override` modifier, including the `abstract override` pair. `abstract override` is tsc's canonical order and the only one it accepts; tsv prints that order (as prettier does) whichever way the source spells it
- Class-member modifiers in any ORDER and REPEATED (`readonly static x`, `async static m() {}`, `public public x`, `declare declare readonly x`) — tsc's parser reads any run of modifiers and leaves the order (TS1029) and the repeat (TS1028, TS1030) to its grammar checker, so tsv defers both: each modifier is a flag on the member, a repeat folds into it, and the printer prints each once in the canonical order, as prettier does — each comment staying after the keyword it followed in the source, so a line break stays after `static` (where prettier's relocation changes the program). Rejected still: two different accessibility modifiers (`public private x`, the representability floor), a second `static` (the member's name in tsc's parser, so `static static x` rejects at `x`), any modifier on a static block, and `accessor` on a method (the `accessor` bullet below). The name test runs on every modifier, so a trailing repeat is the name (`readonly readonly;`). Repeated or reordered parameter-property modifiers (`constructor(readonly public x)`) still reject, a known gap ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections), [conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line))
- `accessor` keyword on a field (`accessor x = 1`, an auto-accessor). On a method — a `get` / `set` and a constructor included, bodied or not, in any modifier order — or on an index signature it rejects, as prettier does and as tsc's checker reports (TS1275 / TS1071): acorn keeps `accessor: true`, a key tsv's wire does not carry ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections); [statements/class/accessor_method](../tests/fixtures/typescript/statements/class/accessor_method_svelte_divergence/), [declarations/class/index_signature_accessor](../tests/fixtures/typescript/declarations/class/index_signature_accessor_svelte_divergence/)). `async`, `*`, `get` and `set` before a class index signature reject too ([declarations/class/index_signature_modifier](../tests/fixtures/typescript/declarations/class/index_signature_modifier/))
- Parameter properties (`constructor(public x: T)`) — all modifiers: `public`/`private`/`protected`, `override`, `readonly` (canonical order `accessibility → override → readonly`); a non-canonical order (`readonly public x`) rejects, as acorn does — the known gap the modifier bullet above names

---

## TypeScript Types

### Basic Type Annotations

- Variable annotations (`const x: number = 1`)
- Parameter annotations (`function f(x: number) {}`)
- Return type annotations (`function f(): number {}`)
- Property annotations (`class C { x: number }`)
- Optional properties (`x?: number`)

### Primitive Types

- `any`, `unknown`, `never`, `void`
- `boolean`, `string`, `number`
- `symbol`, `bigint`
- `null`, `undefined`
- `object`

### Literal Types

- String literals (`'value'`)
- Numeric literals (`42`)
- Boolean literals (`true`)
- Template literal types (`` `prefix_${T}` ``)

### Array & Tuple Types

- Array type (`T[]`)
- Postfix array/indexed `[` respects `[no LineTerminator here]` — `T⏎[K]` splits via ASI (`T` then a `[K]` statement), never a `T[K]` suffix (acorn `tsParseArrayTypeOrHigher`)
- Generic array (`Array<T>`)
- Readonly array (`readonly T[]`)
- Tuple types (`[T, U]`)
- Named tuple members (`[name: string]`), including a **keyword** label — the label is an `IdentifierName`, so every reserved and contextual keyword spells one (`[function: string]`, `[string?: number]`, `[this?: T]`). Only the three keywords that need a *following* operand can't head a label under a postfix `?` (`[typeof?]` / `[new?]` / `[import?]` reject, as in tsc and acorn)
- Optional tuple elements (`[T, U?]`)
- Rest elements in tuples (`[T, ...U[]]`)

### Union & Intersection

- Union types (`A | B`)
- Intersection types (`A & B`)
- Discriminated unions
- A **redundant paren carries no layout signal**: a paren'd member formats exactly as the bare
  spelling does — `({ … }) & B` keeps the `&` hugged to the object's `}` like `{ … } & B`, and
  `G<({ … }) | null>` hugs the `<` like `G<{ … } | null>`. The rule is uniform across every
  `isObjectType` gate (the intersection separator, the sole-parameter hug, the parameter
  grouping, both slots of the union hug), and it is why `is_huggable_type` reads through
  `unwrap_parenthesized` — prettier's TS AST carries no paren node, so matching its check means
  unwrapping, never reading the raw member
- The rule holds for a **commented** member too, and the union hug is where it takes a second
  clause to keep: prettier drops the paren node, so a comment written inside a member's shell
  (`({ … } /* c */) | null`) attaches to that member like the bare spelling's own
  (`{ … } /* c */ | null`) and bails `shouldHugUnionType` the same way — prettier's output for
  the two is byte-identical. `Printer::union_member_shell_holds_comment` is what makes tsv
  agree: it is the half of `types.some((t) => hasComment(t))` the between-member scan cannot
  reach, and without it the unwrap above would hug the paren'd spelling while the bare twin
  expands
- A block comment **glued ahead of the first member** (`/* c */ { … } | null`, the
  leading-operator `| /* c */ { … } | null`, and a block glued to an AUTHORED leading pipe —
  `/* c */ | { … }`, `/* c */ |⏎{ … }` — which prettier's union span starts at) binds to that
  member and bails the hug in both formatters, at every enclosing seam — the value seams (`:`, `=`, `=>`, the mapped value),
  the containers (`<`, a tuple's or indexed access's `[`, a paren shell's `(`, `keyof (`), and
  the keywords (`as` / `satisfies`, a type parameter's `extends` / `=`, a conditional's
  `extends` / `?` / `:`, a mapped `in`). The seam hands the run into the union
  (`Printer::build_union_value_doc`, `UnionLeadingGap::Seam`), so it lands after the pipe
  the broken layout synthesizes (`| /* c */ {`), and reads its own glue answer off
  `UnionValueDoc::hugged`. Two parent positions keep hugging behind it, as prettier does
  (`UnionLeadingGap::Parent`): the type predicate's `is` and a conditional's check type. A
  block the author *separated* from the member by a newline binds to the union and leaves the
  hug intact; the seam then hangs it on its own line — in tsv whether or not a leading pipe
  was authored (prettier reads an own-line block AFTER an authored pipe as the member's — a
  cataloged divergence, like the flush layout prettier gives a separated block at `:` / `=>`). Two glued shapes keep the hug in both formatters: a
  MULTI-LINE block ahead of the union's span (`: /* c⏎d */ { … } | null` — the union's, so it
  stays glued at the seam and, in a union that does not hug, ahead of the first pipe; after an
  authored pipe it is the member's like any other), and the sole member of a single-member
  union, which is its member (`union_hug_gap_block_comment` and its `_container` / `_cast` /
  `_keyword` / `_leading_pipe` / `_multiline` siblings, `union_hug_gap_broke_after_block_comment_prettier_divergence`)

### Function Types

- Function type (`(x: T) => U`)
- Construct signatures (`new () => T`)
- Call signatures (`{ (): T }`)
- Overloaded signatures

### Object Types

- Object type literals (`{ x: T }`)
- Optional properties (`{ x?: T }`)
- Readonly properties (`{ readonly x: T }`)
- Index signatures (`{ [key: string]: T }`)
- Method signatures (`{ method(): T }`)

### Advanced Type Operators

- `keyof T`
- `typeof x`
- `readonly T`
- `unique symbol`
- Indexed access (`T[K]`)
- Conditional types (`T extends U ? V : W`)
- Mapped types (`{ [K in keyof T]: V }`)
- `infer` in conditionals (incl. constrained `infer U extends C`)

### Type References

- Simple references (`SomeType`)
- Qualified names (`Namespace.Type`) — the HEAD is a word at minimum (`typeof 5` is a syntax error, not an `Identifier` named `"5"`), narrowed further per position; every segment after a `.` is a full `IdentifierName`, reserved words included (`ns.delete`, `A.false`, `typeof C.prototype.delete`, `typeof this.this`); tsc spells the same rule `parseEntityName(allowReservedWords: true)`. An import-equals **module reference** is the opposite (`import x = A.delete` is a syntax error)
- Generic instantiation (`Array<T>`)

### Import Types

- Import type (`import('mod').Type`)
- Import attributes (`import('mod', { with: { type: 'json' } }).Type`) — the canonical
  parser rejects these, so they are pinned as a `_svelte_divergence`
- `typeof import('mod')`

---

## TypeScript Syntax

### Type Assertions & Modifiers

- `as` assertion (`expr as Type`)
- Angle-bracket assertion (`<Type>expr`)
- `as const` assertion
- Non-null assertion (`expr!`)
- `satisfies` operator

### Type Aliases

- `type Foo = T`
- Generic type aliases (`type Foo<T> = ...`)

### Interfaces

- `interface Foo { }`
- `extends` clause — a heritage element is a type **reference**, so its head is an `IdentifierReference`: the contextual type keywords and `let` are ordinary names there (`extends number`, `extends let`), reserved words are not (`extends void` / `null` / `true` / `this` / `super` reject — see [conformance_svelte_ts.md](./conformance_svelte_ts.md#typescript-corrections)). `class ... implements` shares the list and draws the same line
- Multiple `extends`
- Property signatures
- Method signatures
- Index signatures
- Call signatures
- Construct signatures

### Enums

- Numeric enums (`enum E { A, B }`)
- String enums (`enum E { A = 'a' }`)
- Heterogeneous enums
- Computed member values (`C = "x".length`); a computed member *name* (`["a"] = 1`) rejects
- `const enum`
- `declare enum`

### Ambient Declarations

- `declare const x: T`
- `declare function f(): T`
- `declare class C {}`
- `declare namespace NS {}`
- `declare module 'name' {}`
- `declare global {}`

### Namespaces

- `namespace Foo {}`
- `module Foo {}` (legacy)
- Nested namespaces (`namespace A.B {}`)
- Export from namespaces

### Module Augmentation

- `declare module 'mod' {}`
- `declare global {}`
- Bare `global {}` (no `declare`, top-level or nested in `declare module`)
- Interface merging
- **Shorthand (bodyless) ambient module** — the body is optional for the two names the
  ambient-module production takes: a **string literal** (`declare module 'a';`,
  `module 'b';`, `export declare module 'c';`) and **`global`** under `declare`
  (`declare global;`). Its terminator follows **ASI**, not a literal `;`: a line break,
  `}` or EOF closes it, matching tsc's `parseAmbientExternalModuleDeclaration`
  (`parseSemicolon`) and acorn-typescript's
  `tsParseAmbientExternalModuleDeclaration` (`semicolon()`) — both of which reach that
  branch for either name. An identifier-named namespace/module has no shorthand and
  always takes a block, so `declare namespace A;` / `declare module A;` /
  `namespace A;` are syntax errors in both oracles; a *bare* `global` is a declaration
  head only when `{` follows it, so `global;` stays an expression statement everywhere.
  Behind `export` the shorthand is rejected by all three oracles for both names.
  Covered by `tests/fixtures/typescript/declarations/namespace/module_string_shorthand/`
  (the ASI variant plus the three rejections), `…_comment/` (the name→`;` gap),
  `…/global_shorthand_prettier_divergence/` (the `global` name — tsc reads it as two
  expression statements) and `…/global_export_svelte_divergence/` (the `export` matrix)

### TypeScript-Only Imports/Exports

- `import type { T } from 'mod'`
- `import { type T } from 'mod'`
- `type` name-vs-modifier disambiguation (a two-token lookahead past the `as`,
  matching acorn/tsc): `import { type as age }` is a value import of a binding
  named `type` renamed to `age`; `import { type as as age }` is a type-only
  import of `as` renamed; `import { type as }` a type-only import of `as`;
  bare `import { type }` a value import of `type`. Same rules for `export { … }`.
- A doubled `type` modifier is rejected: `import type { type A }` /
  `export type { type A }` are syntax errors (tsc TS2206 / TS2207), matching
  acorn — the inner `type` disambiguation only runs inside a *value*
  `import { … }` / `export { … }`.
- `export type { T }`
- `export type * from 'mod'`
- `import X = require('mod')`
- `import X = Namespace.Name`
- `import type X = require('mod')` (valid — external module reference); the
  `type` modifier is rejected on an **entity-name** import-equals alias
  (`import type X = A.B` is a syntax error, tsc TS1392). The `export import`
  re-export form mirrors this: `export import type X = require('mod')` is valid,
  `export import type X = A.B` is rejected.
- `export = expr`; the value is an AssignmentExpression, as tsc reads it, so a bare comma sequence rejects — an over-rejection against acorn-typescript, cataloged in [conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections)

### Generics

**Basic Generics**:

- Type parameters (`<T>`)
- Multiple parameters (`<T, U>`)
- Constraints (`<T extends Base>`)
- Default types (`<T = string>`)

**Generic Contexts**:

- Generic functions
- Generic arrow functions (`<T>(x: T) => T`)
- Generic classes
- Generic interfaces
- Generic type aliases

**Advanced Generics**:

- Const type parameters (`<const T>`)
- Variance modifiers (`in`, `out`)
- Modifiers in any ORDER (`<const in T>`, `<in const T>`, `<out in T>`) — tsc's parser collects them order-free and leaves the ordering rules ("'const' modifier must precede 'in' modifier", TS1029 for the variance pair) to its grammar checker, so tsv defers them alongside the context one; prettier formats every spelling. A **repeat** defers alike (`<const const T>`, `<out out T>`): tsc's parser accepts it, its grammar checker raises TS1030 for `in`/`out` and nothing at all for `const`, and prettier collapses it, as tsv's printer does; acorn rejects it (`Duplicate modifier: 'out'`), a cataloged over-acceptance ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections)). The name test runs on every modifier, a repeat included, so a trailing repeat that IS the name is untouched (`<out out>`)
- `out` as a type parameter NAME (`<out>`, `<out, T>`, `<out = string>`, `<in out>`, `<out out>`) — the variance keyword is contextual, so it is a modifier only when a name can still follow it (tsc's `nextTokenCanFollowModifier`); the test is the next token's shape, which is why `<out extends string>` keeps `out` a modifier and then rejects for want of a name, in tsc, prettier and acorn alike
- Type instantiation expressions (`fn<T>`), and the paren pair around one — kept ahead of the followers that cannot come after a type argument list (`(fn<T>) + 1`, `(fn<T>) >= 1`, `(fn<T>) << 1`, `(fn<T>)!`, `(fn<T>)!.prop`, `(fn<T>)++`), wrapping the whole binary-left operand when that operand only ENDS on the close (`(-fn<T>) + 1`, `(<T>fn<U>) + 1`), and kept for the reader ahead of every other binary operator but the logical ones, on either side (`(fn<T>) * 1`, `x == (-f<T>)`; `x instanceof f<T>` stays bare; see [conformance_prettier_ts.md](./conformance_prettier_ts.md) §TypeScript, Instantiation expression parens). A unary or update OPERAND of an instantiation keeps its pair (`(typeof a)<T>`, `(-a)<T>`, `(!a)<T>`, `(a++)<T>`): bare, the operator takes the instantiation (`typeof a<T>` is `typeof (a<T>)`), and a postfix update has no bare spelling at all
- Type arguments on an argument-less `new` callee — the list goes to the `new` only when nothing extends the callee past it (`new f<T>` is `new f<T>()`), and stays on the callee as an instantiation otherwise: a template tags it (`new f<T>`x``), a member past a line break is part of it (`new f<T>⏎[x](y)` constructs `f<T>[x]`, printed `new (f<T>)[x](y)`), and an authored pair around it keeps it there ahead of a second list (`new (f<T>)<U>(x)`, as in the call `(f<T>)<U>(x)`). Bare, a second list is no list: tsc refuses one ahead of a `<` on any line, so `new f<T><U>(x)` is read as tsc reads it, the comparison `(new f < T) > <U>(x)` over a type assertion (acorn-typescript, whose tree Svelte compiles, reads two lists on one `new`), and printed with the relational-chain pair, `(new f() < T) > <U>x`; where tsc's parser rejects the bare spelling (`new a.b<T><U>()`, `new f<T><U>`, `new f<T><U, V>(x)`, the call twin `f<T><U>`), acorn-typescript's two lists are kept and the pair is added: `new (a.b<T>)<U>()`, `(f<T>)<U>` — except ahead of an open optional chain (`a?.b<T><U>()`), where a pair would move the short-circuit. The pair ahead of a second list holds in a member chain (`(f<T>)<U>(x).y`) and a class heritage (`extends (f<T>)<U>`). An optional chain after the argument-less `new` is a syntax error in every spelling (`new f<T>?.(x)`, `new f<T>⏎?.(x)`, `new f?.<T>(x)` — the last one acorn-typescript accepts; see [conformance_svelte_ts.md](./conformance_svelte_ts.md#typescript-corrections))
- A `<` kept off a first type that opens with its own `<` (a generic function type) where tsc never splits a `<<` token — an angle-bracket assertion (`< <T>() => R>x`), a `typeof` query's list, a heritage clause's — by a space, flat-only; glued everywhere tsc does split (`fn<<T>() => U>(x)`, `A<<T>() => U>`); the glued form is rejected at `implements` / interface `extends`, where acorn-typescript rejects it too (see [conformance_prettier_ts.md](./conformance_prettier_ts.md) §TypeScript, `<` `<` kept apart where tsc never splits a `<<`)
- An indexed-access type argument whose index OPENS with `|` / `&` (`fn<A[| B | C]>()`, `fn<A[& B & C]>()`), bare or in a paren shell (`fn<A[(| B | C)[]]>()`, `fn<A[(B)]>()`) — a leading bar opens only a type, never an array index, and the union printer's own broken layout puts one there (`fn<⏎A[⏎| B // c⏎| C]⏎>()`), so the lookahead must read its output back as the instantiation it printed. A `[` past a line terminator is no index in the lookahead either (`a <⏎B // c⏎[c] >⏎d` stays the comparison `a < B[c] > d`): the type parser takes no postfix `[` across one, so committing would hand it a list it cannot finish
- An indexed-access type argument continued past its `]` (`fn<A[K] | B>(x)`, `fn<A[0] & B>(x)`, `fn<A[K] extends B ? C : D>(x)`, `fn<this[K] | null>(x)`) — the index completes the operand, and the token after the `]` is graded as after any other operand: a union or intersection MEMBER is graded as a type by the same head dispatch the first argument is (tsc parses every argument with `parseType`), so `a < b[c] | d() > (e)` and `a < b[c] | d + 1 > (e)` stay comparisons; an indexed access takes no type arguments of its own, so `f<A[K]<C>>(x)` stays one too. A parenthesized `readonly` operand reads as a type only when its postfix run holds an array suffix `[]` (`fn<readonly (A)[]>(x)`, `fn<readonly (A)[K][]>(x)`, `fn<readonly (A)[]['k']>(x)`, the last a checker error to tsc, deferred); otherwise (`p < readonly (x) > (t, u)`, `a < readonly (d)[e] > (f)`) it is acorn's call in a comparison. A tuple operand follows the same rule over its own index run: `fn<readonly [A]['k']>(x)` is acorn's member access on `readonly` in a comparison, `fn<readonly [A]['k'][]>(x)` (an array type) and `fn<readonly []['k']>(x)` (TS1354 to tsc's checker, deferred) stay types. A line whose comparison reading then fails is rejected, as acorn-typescript rejects it — a tuple or parenthesized body that is no expression (`fn<readonly [a: A]['k']>(x)`, `[A?]`, `[...A]`, `[A[]]`, `[keyof A]`, `(A[])`, `(keyof A)`), a run followed by a conditional's `extends` (`fn<readonly [A]['k'] extends B ? C : D>(x)`), or a follower no comparison takes (an empty or spread argument list `fn<readonly [A]['k']>()`, an instantiation `fn<readonly [A]['k']>;`): tsc's parser reads the call and leaves TS1354 to its checker, and tsv keeps the line its parenthesized operand already draws ([conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line)) — accepting them would take grading the body as an expression. A negative literal type's sign may be spaced from its digits (`fn<A | - 1>(x)`)
- An indexed-access type argument's BODY is graded by the same walk as the list around it, to any depth — an index is an expression position too, so only the body tells `fn<A[() => B]>(x)`, `fn<A[new <T>() => T]>(x)`, `fn<A[keyof B | C]>(x)`, `fn<A[import('m')]>(x)` and `fn<A[(a) => asserts a is B]>(x)` (calls) from `f<A[a.b()]>(x)`, `f<A[() => b + 1]>(x)` and `a < b[c | d()] | e > (f)` (comparison chains, whatever follows the would-be closing `>`). A paren shell in an index is read by what it holds (`fn<A[((B))]>(x)`, `a < b[(c, d)] > (e)`). A body that opens on `{` or `[` is graded no further, as at the list's own head: `fn<A[{ a: 1 }]>(x)` is the call both parsers read, and `a < b[{ c: d + 1 }] > (t, u)` a known over-rejection (see [conformance_svelte_ts.md](./conformance_svelte_ts.md#typescript-corrections), a bracketed type-argument head that grades no body)
- Only a type NAME takes an argument list of its own inside a type-argument list — a reference, a qualified name, a type query, an import type (`fn<A | B<C>>(x)`, `fn<typeof b<C>>(x)`, `fn<readonly A<C>[]>(x)`). Behind a keyword type, a literal, an object or tuple type, a parenthesized type or an indexed access the `<` is the comparison operator (`f<A | string<C>>(x)` is `(f < A) | (string < C >> x)`), and so is a `<` past a line break from its name. The regions that stay claimed and are rejected instead — a paren shell or a broken-off name HEADING the region ahead of such a list, a negative literal's list, its glued member tail at the list's level, or any postfix of it (with an arrow function's parameter default and a meta-property) in an index whose body opens as a type, an import head that is no import type, a second list behind a nested one — are cataloged in [conformance_svelte_ts.md](./conformance_svelte_ts.md#typescript-corrections) (a region the lookahead claims and the type parse rejects) A type query of an import takes two — the import type's, then its own (`fn<A[typeof import('m')<C><D>]>(x)`) — and `readonly` stands over a type query's array as over a name's (`fn<A[B | readonly typeof b[]]>(x)`, printed `readonly (typeof b)[]`)
- A type-argument list is TRIED past its first separator — the lookahead grades the first argument and matches delimiters behind its first `,`, so `fn(a < b, c + d > (e, f))`, `{ p: a < b, q: c > (d - e) * 2 }` and `const p = a < b, q = c > (d, e)` pass it, and the parser rewinds to read the two comparisons tsc and acorn-typescript read where the type grammar stops there (the `<` and the first argument are read committed, so a region the lookahead claims stays rejected). Refused, and so still rejected, where the printer's own rewrite could complete the list: a `=>` with another `=>` in the source ahead of it (the hazard is an arrow's block body, read as a function type returning a type literal; an earlier expression-body arrow and a `=>` inside a string or a comment refuse too), a paren shell it strips ahead of a `<`, or ahead of a `.` in an arrow's block body or behind a type-cast comment no token owns, a `[` or a `<` past a line break (the first `=>` of the tail, a bare arrow parameter, is no refusal: between the two comparisons the printer keeps it bare) (see [conformance_svelte_ts.md](./conformance_svelte_ts.md#typescript-corrections), a type-argument list tried past its first separator)
- A numeric type argument may omit its integer part (`fn<.5>`, `fn<A[.5]>`, `fn<keyof .5>`) — the spec's `.`-led `DecimalLiteral` production is a literal type like any other, so acorn reads each as an instantiation. The `.` opens one only where a **digit** follows it: everywhere else it is a member tail on what precedes it, and after an operator keyword both readings are live — `p < keyof.a > (t, u)` is a comparison on the value `keyof.a` (prettier's tsc parser rejects that line outright, see [conformance_prettier_ts.md](./conformance_prettier_ts.md) §Prettier rejects valid input). A `.` behind a COMPLETE literal is a member access on it, which no type continues with — a literal holds one point, and none behind a radix prefix, an exponent or a BigInt suffix — so `a < 1..x > (e)`, `a < 1.5.x > (e)`, `a < 1e3.x > (e)`, `a < 0x1.x > (e)` and `a < 1n.x > (e)` are comparison chains

### Function TypeScript Features

**Return Types**:

- Type predicates (`x is T`), including a subject named `asserts` — an ordinary predicate outranks the `asserts` modifier, so `(asserts: unknown): asserts is string` reads the parameter, not the modifier
- Assertion signatures (`asserts x is T`)
- `asserts x`

**Overloads**:

- Function overloads
- Method overloads
- Constructor overloads

---

## Explicit Resource Management

A TC39 proposal whose grammar is settled but has not yet landed in a published edition. It is
absent from the `../../ecma262/` draft, and that proves nothing about its maturity either way.
Svelte's parser rejects it; tsv is native — see
[conformance_svelte_ts.md](./conformance_svelte_ts.md#typescript-corrections).

- `using` declarations
- `await using` declarations
- either as a `for` head: the for-of `ForDeclaration` and the C-style init (a declarator list, like `let`'s); never the for-in head
- `Symbol.dispose` (computed method syntax)
- `Symbol.asyncDispose` (computed method syntax)

---

# Future Work

Everything here is a TC39 **proposal** — no published ECMAScript syntax is missing (see
[Coverage](#coverage)). No stage is quoted, for the reason given there; the TC39 proposals
repository is the oracle. Each row below was verified against the binary rather than assumed.

## Not Parsed

Rejected outright — a parse error today:

| Proposal | Syntax |
| --- | --- |
| `throw` expressions | `const f = () => throw new Error()` |
| `do` expressions | `const x = do { 1; }`, `async do { … }` |
| Pattern matching | `match (x) { when 1: … }` |
| Pipeline operator | `a \|> f(%)` |
| `function.sent` metaproperty | `function* g() { const x = function.sent; }` |
| "Discard" (`void`) bindings | `const void = 1`, `const { a: void } = o` |
| Extractors | `const Foo(a) = x` |
| Module Expressions / Declarations | `const m = module { }` |
| Destructure Private Fields | `class C { #x; m(o) { const { #x: v } = o } }` |

## Parsed Generically, Not Modeled

RegExp modifiers (`(?i:pattern)`), duplicate named capture groups (`/(?<y>a)|(?<y>b)/`), and
the buffer-boundary proposal's `\A` / `\z` / `\Z` all **parse and round-trip today**: the
regex body is opaque, so no pattern grammar is ever consulted and no proposal can be "not
parsed" there — see [Regular Expressions](#regular-expressions) for what that costs on the
invalid-input side. The first two are in fact already standard (ES2025) and acorn accepts
them; they sit here rather than under Supported only because tsv models nothing about them.

## Not Coming

**Records and tuples** (`#{a: 1}` / `#[1, 2]`) was **withdrawn** — the TC39 proposals repository's
inactive list records it as "Withdrawn; subsumed by [Composites]", and Composites adds a library API, not
syntax. There is nothing here to parse, now or later. Named only so it is not re-added to the
list above.

---

# Out of Scope

## Strictness (with an explicit goal axis)

Module code is strict always, so all code in Svelte scripts is (ES modules); Script
code is strict iff its directive prologue holds a `"use strict"`. tsv parses the
syntactic grammar. The spec words its strict-mode rules as Static Semantics early
errors; tsv enforces three of them in the parser — the `with` statement, the leading-zero
literals and the legacy string escapes, listed below — because tsc reports all three
wherever it reads the file: its parser rejects the two literal rules (TS1121 / TS1489,
TS1487 / TS1488), and its binder reports a strict `with` (TS1101) among the grammar errors
it raises even in an unchecked JavaScript file (acorn rejects all three too; only the
informative Annex C restates the literal rules as disallowed productions). The other strict-mode
early errors still parse, with enforcement deferred to a future diagnostics layer. See [CLAUDE.md §Strictness](../CLAUDE.md#strictness-module-strict-script-by-directive).

Strictness and the *goal* (`Module` vs `Script`) are orthogonal, coupled only by
Module ⟹ strict. tsv defaults to `Module` (Svelte hard-wires it); a `Script` goal is
available (`JsonOptions::goal`, `--source-type script`), where `await` is an ordinary
identifier and top-level `import`/`export`, `import.meta` and a top-level `for await` are errors (a namespace body
keeps its `import`/`export`). See
[conformance_test262.md](./conformance_test262.md#design-decision-module-strict-script-by-directive-annex-b-out).

Rejected by the parser today — the first three only where the code is **strict**,
the rest at both goals:

- `with` statement — SyntaxError in **strict** code; parsed in a sloppy Script. The
  word stays a `ReservedWord` in every mode, so only the statement moves
- Leading-zero numeric literals (`0777`, `08`) — SyntaxError in **strict** code (use
  `0o777`); read in a sloppy Script, base 8 for the all-octal form. Strict code is read
  where the spec puts it and acorn's flag lags: a class's decorator list is part of the
  class (`@dec(010) class C {}` rejects), and a `"use strict"` prologue behind a hashbang
  still counts — both cataloged acorn divergences
  ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections))
- Legacy string escapes (`'\7'`, `'\101'`, `'\08'`, `'\8'`, `'\9'`) — SyntaxError in
  **strict** code (use `\x` or `\u`); read in a sloppy Script, base 8 for the octal form
  and the digit itself for `\8`/`\9`. A bare `'\0'` is the NUL escape and stays legal. A
  `"use strict"` directive re-grades the prologue literals ahead of it, so
  `'\7'; 'use strict';` is rejected too
- Annex B web-compatibility grammar (HTML-like comments, labelled function
  declarations, `if (a) function f() {}`, `for (var x = 1 in o)`) — out of scope at both
  goals, ecma262's own non-browser-host carve-out
- A lexical, function or class declaration as the single-statement body of an `if` arm, a
  loop or a `with` (`if (a) const x = 1;`, `for (;;) async function f() {}`,
  `while (a) class C {}`, a bodiless overload signature too) — those positions take a
  `Statement`, which no declaration is, a production rule; acorn rejects each. tsc's
  checker reports only the lexical case (TS1156) and accepts the function and class ones,
  a stated exception ([conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line)).
  The TypeScript declarations acorn accepts there stay accepted: a type alias, an
  interface, an enum, a namespace or module, an `abstract` class and every `declare` form.
  A labelled item takes the same rule under its own message (`label: let x = 1`,
  `lbl: function f() {}`, a bodiless `lbl: function f(): void` too, reject; `l: abstract class C {}`
  and `l: declare const x: number;` are accepted, tsc's "a label is not allowed here" being its
  binder's) — [single_statement_declaration_invalid](../tests/fixtures/typescript/statements/single_statement_declaration_invalid/),
  [labeled/typescript_declaration](../tests/fixtures/typescript/statements/labeled/typescript_declaration/)

Early errors that still parse (not yet enforced):

- A `"use strict"` directive in a function with a non-simple parameter list
  (`function f(a = 1) { "use strict"; }`) — tsv honors the directive rather than refusing
  the function (acorn rejects it); the params themselves are parsed under the *outer* mode
  on both sides, pinned at Script goal by
  [script_goal/nonsimple_params_directive](../tests/fixtures/typescript/script_goal/nonsimple_params_directive_svelte_prettier_divergence/)
- Duplicate parameter names (`function f(a, a) {}`)
- Duplicate `__proto__` in an object literal (`({ __proto__: 1, __proto__: 2 })`)
- A non-simple `=` target (`foo() = bar`, `1 >>= 2`, `this = x`, `(a => a) = 1`) — the
  `AssignmentTargetType` early error of §13.15.1; the target is kept as written, its
  pair included (`(-a) = 1` reprints with the pair). A BARE type assertion (`a as T = 1`,
  `<T>a += 1`) is a grammar error instead, no production deriving the assignment, as
  tsc's parser reads it; parenthesized it defers like the rest
  ([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections)).
  The no-declaration for-in/of head is NOT an assignment context and rejects the same
  targets, and the spellings with no faithful reprint reject in every position: a compound
  operator as a default (`[a += b] = xs` — the pattern node has no slot for the operator),
  a parenthesized assignment as the whole target (`(a = b) = 1`, `for ((a = b) of xs)`
  — an `AssignmentPattern` where the grammar has none), and a method, accessor or
  generator property in an `=` target (`({ get f() {} } = x)`, `[{ f() {} }] = x` — no
  pattern property carries one, and converting the value reprints a data property). See
  [conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections),
  the non-simple-target entry
- Reserved words as identifiers — the strict-mode-reserved list of ecma262 §sec-identifiers-static-semantics-early-errors (`var public = 1`, `var let = 1`, `function f(yield) {}`)
- `let` as an `IdentifierReference` (`let = 1`, `for (let in o)`, `L: let ⏎ x = 1;`) — the same bullet; the lookahead that separates it from a `LexicalDeclaration` is a grammar rule and is enforced (`let[0] = 1`, `for (let of x)` reject)
- `let` as a lexically bound name (`let let = 1`, `const let = 1`) — a rule of its own and *not* the strict-mode bullet above: §sec-let-and-const-declarations makes it a Syntax Error for a `LexicalDeclaration`'s `BoundNames` to contain `let`, unconditionally, so acorn rejects it at either goal — at `sourceType: 'script'` naming this rule (`let is disallowed as a lexically bound name`), at `'module'` the strict-mode bullet firing first — while `var let = 1` is only the strict-mode error
- A reserved word or string as an export specifier's LOCAL name with no `from` clause
  (`export { class };`, `export { type class };`, `export { 'str' };`) — the `ReferencedBindings` early error. With a
  `from` clause the same specifier is *valid* (`export { class } from 'm'` re-exports another
  module's binding), which is why the production accepts any `ModuleExportName` and the
  bar is an early error rather than a grammar rule
- `delete` of a plain name (`delete x`)
- An untagged template's decimal-digit `NotEscapeSequence` (`` `\08` ``, `` `\7` ``; `` `\xg` `` / `` `\u` `` reject) — a rule of its own,
  mode-independent (the string-literal forms above are the strictness-keyed ones), and
  rejected by acorn at both goals
- Invalid regular expressions — an unknown or repeated flag (`/a/qqq`, `/a/gg`), or a body the
  Pattern grammar rejects (`/(?zz:a)/`, `/a{2,1}/u`). This is the `IsValidRegularExpressionLiteral`
  early error; the lexical production is satisfied, so it is deferred like the rest, not a
  grammar hole. See [Regular Expressions](#regular-expressions)

Runtime-only (never a parse concern): `arguments.callee`, assigning to undeclared
variables.

The unenforced leaks only matter for standalone JS — Svelte/TS module context is
strict, so the real compiler would still flag them. When the diagnostics layer
lands, each early-error row gets an `input_invalid_*` fixture.

The list above is the ECMAScript side by hand; the TypeScript side is measured.
The `conformance:ts-repo` gate histograms every deferred `TS1xxx` grammar code over
the compiler's own corpus, and its ledgers record each construct tsv keeps rejecting
or still owes — [conformance_tsc.md](./conformance_tsc.md).

---

# Compatibility

Parse output matches acorn-typescript (the parser Svelte uses for `<script lang="ts">`) and formatting matches Prettier, except for the intentional divergences cataloged in [conformance_svelte.md](./conformance_svelte.md) and the `conformance_prettier*.md` family — for TypeScript, [conformance_prettier_ts.md](./conformance_prettier_ts.md) and [conformance_prettier_ts_comments.md](./conformance_prettier_ts_comments.md), over the shared frame [conformance_prettier.md](./conformance_prettier.md).

## Svelte AST Integration

- TypeScript blocks in `<script lang="ts">`
- Type annotations in expressions
- Generic components (`<script lang="ts" generics="T">`)

## Intentional Differences

**`<const T>` outside a class**: acorn-typescript takes `const` on a **class** type parameter (in any order beside `in`/`out`) but rejects the token on an interface or type alias, where tsc's parser accepts and defers to its TS1277 checker error. tsv accepts everywhere. See `typescript/typescript_specific/generics/const_type_param_interface_svelte_divergence/`.

**Parameter decorators**: Parsed as syntax (legacy-TypeScript, predating the TC39 decorators proposal) and attached to the parameter's `decorators` — see `tests/fixtures/typescript/typescript_specific/decorators/parameter/`. tsv accepts decorators in every member position (class, method, field, accessor, auto-accessor, static block, class index signature, a bodiless constructor signature — a constructor implementation excepted) and on parameters — a rest parameter included — in the positions acorn parses them (function/method/constructor/object-method/ambient params), while **rejecting** parameter decorators where acorn and prettier both reject — arrow parameters and type-member signatures (see the boundary note under **Decorators** in [TypeScript Class Features](#typescript-class-features)).

---

# Appendix: Test262 Feature Mapping

Key test262 features relevant to parser/formatter:

- `arrow-function` — Expressions; ES2015
- `async-functions` — Functions; ES2017
- `async-iteration` — Iteration; ES2018
- `BigInt` — Literals; ES2020
- `class` — Declarations; ES2015
- `class-fields-private` — Classes; ES2022
- `class-fields-public` — Classes; ES2022
- `class-methods-private` — Classes; ES2022
- `class-static-block` — Classes; ES2022
- `class-static-fields-private` — Classes; ES2022
- `computed-property-names` — Objects; ES2015
- `const` — Declarations; ES2015
- `decorators` — Classes; TC39 proposal (test262 flags it under "Proposed language features")
- `default-parameters` — Functions; ES2015
- `destructuring-assignment` — Patterns; ES2015
- `destructuring-binding` — Patterns; ES2015
- `dynamic-import` — Modules; ES2020
- `exponentiation` — Operators; ES2016
- `for-of` — Statements; ES2015
- `generators` — Functions; ES2015
- `hashbang` — Comments; ES2023
- `import-attributes` — Modules; ES2025
- `import.meta` — Modules; ES2020
- `let` — Declarations; ES2015
- `logical-assignment-operators` — Operators; ES2021
- `new.target` — Expressions; ES2015
- `numeric-separator-literal` — Literals; ES2021
- `object-rest` — Patterns; ES2018
- `object-spread` — Objects; ES2018
- `optional-catch-binding` — Statements; ES2019
- `optional-chaining` — Expressions; ES2020
- `regexp-dotall` — RegExp; ES2018
- `regexp-lookbehind` — RegExp; ES2018
- `regexp-match-indices` — RegExp; ES2022
- `regexp-named-groups` — RegExp; ES2018
- `regexp-unicode-property-escapes` — RegExp; ES2018
- `regexp-v-flag` — RegExp; ES2024
- `rest-parameters` — Functions; ES2015
- `super` — Classes; ES2015
- `Symbol` — Primitives; ES2015
- `template` — Literals; ES2015
- `top-level-await` — Modules; ES2022
- `explicit-resource-management` — Statements; a TC39 proposal not yet in a published edition. test262 still files it under "Proposed language features" because the spec draft has not merged it yet — that placement tracks the draft
