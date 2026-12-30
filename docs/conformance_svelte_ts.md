# Svelte Conformance: TypeScript

Where tsv's TypeScript parser deliberately produces a different AST than acorn-typescript, the parser Svelte reads `<script>` and expression content with. This is the TypeScript half of the corrections catalog. Its frame is [conformance_svelte.md](./conformance_svelte.md): the mental model and classification every entry here uses, key order, the CSS and Svelte template corrections, comment attachment, the compat behaviors tsv replicates, and the depth limits.

Fixtures use the `_svelte_divergence` suffix, and each one's README links the catalog that holds its entry. How the corpus parse differential enforces the catalog at scale: [conformance_svelte.md §Corrections Catalog](./conformance_svelte.md#corrections-catalog).

## TypeScript Corrections

Svelte uses acorn + acorn-typescript, which lags behind TypeScript's parser. tsv implements the full spec.

**Oracle note.** acorn-typescript is tsv's AST-**shape** drop-in target, *not* its
correctness oracle — it is both over-lenient and over-strict versus the real
compiler. For **validity** (what is or isn't a TS error) the oracle is **tsc**, and
tsv's parser is deliberately **permissive**: it accepts the full syntactic grammar
and defers static-semantic early-errors (e.g. the ambient-context rules — a `declare`
member body, initializer, or decorator) to a future diagnostics layer, because tsv is
first a formatter and must format everything well-formed. Accept-vs-reject follows the
spec's layering — a production (grammar parameters included) rejects, a Static Semantics
early error defers ([conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line));
prettier is the formatting reference only, not an accept/reject signal. So a "correction"
below is tsv matching **tsc/spec**, not acorn.

Svelte ❌ / Prettier ✅ / tsv ✅ is the common case below; an entry that departs from it says so:

- `using` declarations (Explicit Resource Management — a finished/Stage 4 proposal, not ES2024; see [checklist_typescript.md](./checklist_typescript.md#explicit-resource-management)) — [basic](../tests/fixtures/typescript/typescript_specific/using/basic_svelte_divergence/)
- `await using` declarations — [await](../tests/fixtures/typescript/typescript_specific/using/await_svelte_divergence/); with a comment inside the keyword (`await /* c */ using`), which tsv preserves where prettier relocates it past `using` — [await_keyword_comment](../tests/fixtures/typescript/typescript_specific/using/await_keyword_comment_svelte_prettier_divergence/)
- A `using` / `await using` declaration as the **init of a C-style `for`** — `for (using a = x, b = y; cond; i++)`. A `UsingDeclaration` is a `LexicalDeclaration`, the production `ForStatement`'s init already takes, so the head parses as `let`'s does (declarator list included); the for-in head takes none — tsv rejects it, and acorn does at the pin, though not at `'latest'` (the fixture README carries what that means for its `input_invalid_*` variant). tsc parses it and prettier formats it. acorn reads `using` in a `for` head only from ES2026, one edition past the oracle's `ecmaVersion: 2025` pin — the same acorn accepts it at `'latest'` — so the rejection is the pin, like the two entries above — [for_head_c_style](../tests/fixtures/typescript/typescript_specific/using/for_head_c_style_svelte_divergence/)
- A C-style `for` head's using declaration binding **`of`** — `for (using of = a; ;)`, `for (using of: T = a, b = c; ;)`. The proposal's `[lookahead ≠ using of]` restricts only the for-of `ForDeclaration`, so one token past `of` decides (`=`, `;` or `:` continues a declaration, as tsc reads it) and `for (using of items)` stays a for-of over the identifier `using`. tsc parses it and prettier formats it; acorn rejects it at `'latest'` as well as at the pin, declining `using of` in every `for` head — [for_head_c_style_of_binding](../tests/fixtures/typescript/typescript_specific/using/for_head_c_style_of_binding_svelte_divergence/)
- A **for-of** head's using declaration binding **`of`**, written escaped — `for (using o\u{66} of y)`, `for await (using \u006ff of of)`. An escaped `of` matches no terminal, so it passes the `[lookahead ≠ using of]` and the head stays a declaration (babel reads it so; tsc's parser instead reads the escaped word as the for-of keyword and reports "Keywords cannot contain escape characters"). The decoded spelling is the for-of over the identifier `using`, which cannot continue with `of`, so tsv prints the binding as prettier does, `o\u{66}`, whatever escape was written; `await using` has no such reading and prints decoded. acorn rejects `using` at the pin — [for_of_escaped_of_binding](../tests/fixtures/typescript/typescript_specific/using/for_of_escaped_of_binding_svelte_divergence/)
- `const` type params in interfaces, in **either** modifier order (`<const in T>`, `<in const T>`) — [const_type_param_interface](../tests/fixtures/typescript/typescript_specific/generics/const_type_param_interface_svelte_divergence/). acorn allows `const` only on a **class** type parameter (there in any order beside a *single* variance modifier, pinned by the regular fixture [type_param_modifier_order](../tests/fixtures/typescript/typescript_specific/generics/type_param_modifier_order/)) and rejects the token on an interface; tsc's parser accepts both rules' violations and defers them — the context one to TS1277, the ordering one to its grammar checker — so tsv accepts and defers both alike. prettier formats every spelling
- A **reversed variance pair**, `<out in T>`, in every declaration kind — acorn enforces the order of `in` against `out` where it is order-free for `const` against either, so this is the one modifier spelling it refuses on a class too. tsc's parser accepts it with an empty `parseDiagnostics` and raises **TS1029** `'in' modifier must precede 'out' modifier` from its grammar checker — the same bucket as the TS1277 above — so tsv accepts and defers it with the rest of the family, and both formatters print the canonical `<in out T>`. It has no `input.*` form, since an `input.*` must be a formatting fixed point and `<out in T>` is nobody's: the normalization rides the `unformatted_reversed_modifier_order` variant of [type_param_modifier_order](../tests/fixtures/typescript/typescript_specific/generics/type_param_modifier_order/), which only the formatters read, and the accept and the wire keys are pinned by [type_param_modifier_order.rs](../tests/type_param_modifier_order.rs). **Deferred, not forgiven** — TS1029 is a diagnostic tsv's future checker should raise; the modifier run is re-readable from source between the parameter's span start and its name, so the parse product does not have to carry it
- A **repeated modifier** on a type parameter, `<const const T>`, `<in in T>`, `<out out T>`, in every declaration kind — acorn rejects every repeat (`Duplicate modifier: 'out'`). tsc's parser accepts it with an empty `parseDiagnostics`; its grammar checker raises **TS1030** `'out' modifier already seen` for a variance repeat and nothing at all for a repeated `const`, so tsv accepts and defers it with the rest of the family, and both formatters print each modifier once (`<const T>`). The repeat is nobody's fixed point, so it rides the `unformatted_repeated_modifiers` variant of [type_param_modifier_order](../tests/fixtures/typescript/typescript_specific/generics/type_param_modifier_order/); the accept and the wire keys are pinned by [type_param_modifier_order.rs](../tests/type_param_modifier_order.rs). **Deferred, not forgiven**, like TS1029 above
- The same modifier family in a **`{#snippet}` generic list**, which shares the type-parameter parser: `{#snippet s<const const T>(x: T)}` and `{#snippet s<out in T>(x: T)}` parse, the wire's `typeParams` keeping the author's text, and format to `<const T>` / `<in out T>`. Svelte rejects both (`Duplicate modifier: 'const'`; a variance modifier on a snippet's type parameter at all), and so does prettier-plugin-svelte, whose parse is Svelte's, so neither has a fixture form; the snippet list reads its modifiers through the same loop the entries above pin
- A **class member's modifiers in any order, repeated** — `readonly static x`, `accessor static x`, `async static m() {}`, `public public x`, `declare declare readonly x`, `private static private x`. tsc's parser reads any run of modifiers (`parseModifiers`) with an empty `parseDiagnostics`, raising the order (**TS1029**) and the repeat (**TS1028** for accessibility, **TS1030** for the rest) from its grammar checker, so tsv accepts and defers both: each modifier is a flag on the member, a repeat folds into it, and both formatters print every modifier once, in the canonical order — tsv with each comment after the keyword it followed in the source, so a line break stays after `static` (prettier moves the run's comments after the last keyword and so changes the program, [conformance_prettier_ts_comments.md §Comment relocation](./conformance_prettier_ts_comments.md#comment-relocation)). acorn rejects every repeat and some orders (`'static' modifier must precede 'readonly' modifier`); prettier formats every order and every repeat but an accessibility one (`Accessibility modifier already seen`). The reorders and the repeats prettier formats ride the `unformatted_reordered_modifiers` and `unformatted_repeated_modifiers` variants of [member_modifier_order](../tests/fixtures/typescript/declarations/class/member_modifier_order/), the rest is pinned by [class_member_modifier_repeat.rs](../tests/class_member_modifier_repeat.rs). Three readings stay rejected: two **different** accessibility modifiers (`public private x` — the wire holds one `accessibility`, the representability floor, as acorn and prettier also reject), a second `static` (which tsc's parser reads as the member's name, TS1434), and any modifier on a static block (TS1184, no wire field). **Deferred, not forgiven**
- Import type options — [dynamic_attributes](../tests/fixtures/typescript/modules/imports/dynamic_attributes_svelte_divergence/). The comments in the two gaps those options open — specifier→options and options→`)` — are ordinary and match prettier, but they can only be pinned behind the same rejection, so they ride a second fixture rather than a plain one — [options_comment](../tests/fixtures/typescript/types/import_type_options_comment_svelte_divergence/). The options slot takes tsc's attributes object only — one bare `with` / `assert` key over an object of `name: value` attributes; any other expression rejects, since it would print as a different input (a sequence takes a pair, a quoted or escaped `with` prints bare) — [options_grammar](../tests/fixtures/typescript/types/import_type_options_grammar_svelte_divergence/)
- **An escaped keyword where its position reads the keyword** (Svelte ✅ / Prettier ❌ / tsv ❌ for the type keywords; every other cell agrees with Svelte) — `x = th\u0069s`, `var v\u0061r`, `function \u0069f() {}`, `type X = \u0061ny`, `interface I { n\u0065w(): void }`. tsc's scanner reads an escaped word as the keyword token it spells, and consuming it AS the keyword raises TS1260 ("Keywords cannot contain escape characters"); read as a name — an IdentifierName (a key, a member, an export alias, a tuple label), or a contextual word in a name position (`let fr\u006fm`, `x = \u0061sync(y)`, a `this` parameter, the `\u0061ny.B` qualified head) — it stays a name. tsv lexes it the same way and refuses it exactly where the parse consumes it as the keyword, since its decoded reprint would be read as the keyword (`x = this`, `type X = any`). An escaped `await` follows the goal as its plain spelling does (a name at Script, reserved at Module). Two contextual words are never their keyword escaped: ecma262 recognizes `let` and `async` only as written, so `l\u0065t` and `\u0061sync` are always the plain identifier (`l\u0065t⏎a;` is two statements, `for (\u0061sync of xs);` a for-of — test262), where tsc's TS1260 reading of a declaration or an async head is outranked by the spec's layering. acorn-typescript rejects every escaped hard keyword but accepts an escaped type keyword as the whole type (`TSAnyKeyword`), so that half is an over-rejection — [escaped_keyword_type](../tests/fixtures/typescript/types/escaped_keyword_type_svelte_divergence/); the reject side and the name controls are [identifiers/escaped_keyword](../tests/fixtures/typescript/syntax/identifiers/escaped_keyword/). **Upstream candidate**: acorn-typescript — an escaped type keyword is no type (TS1260)
- An **invalid** v-flag regex (`/[a-z--[aeiou]]/v` — a range is not a `ClassSetOperand`, so V8 throws too): tsv accepts it by deferring the `IsValidRegularExpressionLiteral` early error, since regex bodies are opaque. Svelte is *correct* to reject; this is not a `v`-flag gap — [unicode_sets_advanced](../tests/fixtures/typescript/expressions/literals/regex/unicode_sets_advanced_svelte_divergence/)
- A **decorated rest parameter** — `m(@dec ...a) {}`, `constructor(@Inject(TOKEN) ...a: T[]) {}`, and every other position a parameter decorator parses (such as a function, an object-literal method, an ambient or overload signature, a class method overload, an abstract method). tsc's parser accepts it and its checker treats it as any parameter decorator (under `experimentalDecorators`, nothing in a class method or constructor and TS1206 elsewhere; TS1206 everywhere without the flag); prettier prints it where it prints any parameter decorator. acorn-typescript rejects it (`Unexpected token` at the `...`): its `parseBindingList` reads a rest before `parseAssignableListItem`'s decorator loop. The wire follows the decorated siblings: an optional `decorators` field on the `RestElement` after `typeAnnotation`, the node starting at the `...`, past its decorators, as a decorated identifier or pattern starts at its binding. A setter's rest and a rest parameter property stay rejected, for their own rules — [parameter_rest](../tests/fixtures/typescript/typescript_specific/decorators/parameter_rest_svelte_divergence/), [parameter_rest_comment](../tests/fixtures/typescript/typescript_specific/decorators/parameter_rest_comment_svelte_divergence/), [parameter_rest_break_long](../tests/fixtures/typescript/typescript_specific/decorators/parameter_rest_break_long_svelte_divergence/), [parameter_rest_checker_refused](../tests/fixtures/typescript/typescript_specific/decorators/parameter_rest_checker_refused_svelte_prettier_divergence/), [parameter_rest_own_line_comment](../tests/fixtures/typescript/typescript_specific/decorators/parameter_rest_own_line_comment_svelte_prettier_divergence/). **Upstream candidate**: acorn-typescript — a rest item should pass through the decorator loop too
- A **decorated class as `yield`'s operand** — `yield @dec class {}`, under a member, a call or an operator too (`yield @dec class {}.x`, `yield @dec class {} % 2`). The decorators proposal's `ClassExpression : DecoratorList? class …` makes it an `AssignmentExpression`, which `yield` takes, and tsc reads it so (`AtToken` is in its `isStartOfExpression`). acorn decides whether `yield` has an operand from the next token's `startsExpr`, which its `@` lacks, so it ends the `yield` there and fails; it accepts the `@` after `await`, after `yield*` and after a prefix operator. tsv's tree is acorn's for the parenthesized spelling, positions aside — [yield_operand](../tests/fixtures/typescript/typescript_specific/decorators/yield_operand_svelte_prettier_divergence/). An authored pair around the class, which acorn accepts, is kept by the printer rather than stripped as prettier strips it ([conformance_prettier_ts.md §TypeScript](./conformance_prettier_ts.md#typescript)). **Upstream candidate**: acorn-typescript — the `@` token should carry `startsExpr`.
- **`readonly` over an index behind an array suffix, as a type argument** — `fn<readonly (typeof a)[]['length']>(x)`, `fn<readonly 'a'[]['k']>(x)`, `fn<readonly (A | B)[]['k']>(x)`. tsc's parser takes `readonly` over any type (the array-or-tuple rule is its checker's **TS1354** `'readonly' type modifier is only permitted on array and tuple literal types`), so the line is a generic call. acorn-typescript refuses `readonly` over an indexed access inside the list, reads a comparison chain instead, and fails on the empty `[]`, which is no member access. That empty `[]` is what tsv's lookahead reads: a postfix run that holds one anywhere leaves the operand no value reading, so the list is a type whatever index follows the suffix — [call_type_args_readonly_index_behind_array_suffix](../tests/fixtures/typescript/typescript_specific/generics/call_type_args_readonly_index_behind_array_suffix_svelte_divergence/). The printed form of the bare query (`readonly typeof a[]['length']` prints as `readonly (typeof a)[]['length']`) reads back as the list it was. A `readonly` before a type NAME is never an expression, so that operand commits with no `[]` at all (`fn<readonly T['k']>(x)`, also TS1354, also an acorn reject) — the same family. So does an empty tuple, whose own brackets are the run's `[]` (`fn<readonly []['k']>(x)`, TS1354 again, an acorn reject). **Deferred, not forgiven** — TS1354 is a diagnostic tsv's future checker should raise
- `export default class implements I {}` (anonymous default class, implements-first heritage) — [export_default_implements](../tests/fixtures/typescript/declarations/class/export_default_implements_svelte_divergence/)
- `export default abstract class {}` (anonymous abstract default class) — acorn rejects it in every form (`Unexpected token` at `{`): its `parseExportDefaultDeclaration` parses the `abstract` class as a statement (`parseClass(cls, true)`), which demands a name, where acorn's own default-export path passes `"nullableID"`. tsc accepts it, as `export default` takes a class declaration with no name, and prettier prints it; tsv parses it as the `ClassDeclaration` acorn builds for the named class, with `id: null`. A block comment between `abstract` and `class` stays there (a prettier divergence too, cataloged in [conformance_prettier_ts_comments.md §Comment relocation](conformance_prettier_ts_comments.md#comment-relocation)) — [abstract/export_default_anonymous_comment](../tests/fixtures/typescript/declarations/class/abstract/export_default_anonymous_comment_svelte_prettier_divergence/)
- `export default @dec abstract class Foo {}` — an `abstract` modifier between the decorators and the `class` of a default-exported value. tsc reads that value as a class declaration, whose modifiers include `abstract`, and prettier prints it in the layout of `export default @dec class` and `export default abstract class` alike; acorn reads the decorated value as a class expression, which takes no modifier, and rejects at `class`. tsv parses it as the class expression it builds for `export default @dec class Foo {}`, with `abstract: true`, and ends the value at the class as tsc's declaration does — no `;` required, so `export default @dec abstract class Foo {} + 1;` is the export and then the statement `+1;`, prettier's reading, as every decorated `export default class` ends (the next entry), and a `;` right after the class is the export's own, ending it there (one statement, where tsc reads an empty statement after the declaration). The admission belongs to that position alone, gated by `[no LineTerminator here]` as the decorators-first `@dec export default abstract class` is: `x = @dec abstract class {}` (prettier rejects) and `export default @dec abstract⏎class Foo {}` (TS1146) stay rejected — [after_export_default_abstract](../tests/fixtures/typescript/typescript_specific/decorators/after_export_default_abstract_svelte_divergence/); a block comment glued to the first decorator stays glued, as for the class without `abstract` (a prettier divergence too, cataloged in [conformance_prettier_ts_comments.md §Comment relocation](conformance_prettier_ts_comments.md#comment-relocation)) — [after_export_default_abstract_lead_comment](../tests/fixtures/typescript/typescript_specific/decorators/after_export_default_abstract_lead_comment_svelte_prettier_divergence/)
- `export default @dec class Foo {} + 1;` — what follows a decorated default-exported class. tsc reads a decorated `export default class` as a class declaration, which ends at its `}`: what follows is the next statement, an operator (`{} + 1` is the export, then `+1;`) or not (`{} foo();`), and prettier prints each on its own line — `export default⏎@dec⏎class Foo {}⏎+1;` is its fixed point. acorn reads the decorated value as a class expression, the export's value, so an operator continues it (`(@dec class Foo {}) + 1`, one value) and a statement on the same line after it is a syntax error (`Unexpected token` at `foo`); across a line break a follower that continues no expression (`{}⏎foo();`) ends the value by ASI, and the two readings agree. tsv takes tsc's reading, as for the `abstract` form above: the class ends the export at its `}`, with no `;` required, and the wire keeps the `ClassExpression` acorn builds for the value alone. A `;` right after the class is the export statement's, as acorn's takes it (tsc reads an empty statement there, which carries nothing), so `export default @dec class Foo {};` keeps acorn's wire — pinned by [after_export_default](../tests/fixtures/typescript/typescript_specific/decorators/after_export_default/)'s `expected_unformatted_semicolon.json`. A follower that begins no statement (`{}.x`, which acorn's expression continues) is then a syntax error, as for tsc (TS1128) and prettier — a `tsv_rejects.txt` over-rejection against acorn, [after_export_default_member_follower](../tests/fixtures/typescript/typescript_specific/decorators/after_export_default_member_follower_svelte_divergence/); a parenthesized follower (`{}(x)`) begins a statement, so it is one, where acorn calls the class — [after_export_default_next_statement](../tests/fixtures/typescript/typescript_specific/decorators/after_export_default_next_statement_svelte_divergence/)
- A **bare comma sequence as the `export =` value** — `export = a, b;`. tsc reads the value as an AssignmentExpression (`parseExportAssignment`, the reading `export default` takes) and reports `';' expected` at the comma, and prettier throws with it; acorn-typescript reads a full Expression and accepts the sequence. tsv rejects, as tsc does: accepting would format to `export = (a, b);`, a valid program exporting a value the author never wrote. A `tsv_rejects.txt` over-rejection against acorn — [export_equals_sequence](../tests/fixtures/typescript/modules/exports/export_equals_sequence_svelte_divergence/); the parenthesized spelling parses alike everywhere — [export_equals_sequence_paren](../tests/fixtures/typescript/modules/exports/export_equals_sequence_paren/)
- A **reversed** class-member modifier pair, `override abstract` — acorn rejects it outright (`'abstract' modifier must precede 'override' modifier`) and so does tsc (TS1029), while prettier parses it and reorders it to the canonical `abstract override`. tsv accepts and reorders identically, so the canonical spelling round-trips and the reversed one is silently corrected rather than refused. Pinned by the regular fixture [abstract_override](../tests/fixtures/typescript/declarations/class/abstract_override/): the canonical order as `input` (which acorn accepts, so `expected.json` matches), the reversed order as its `unformatted_reversed_modifier_order` variant, since an input tsv rewrites cannot be `input`. That is the modifier-order family above: TS1029 is tsc's checker's, so tsv defers it with every other reordered member modifier rather than rejecting it
- A cast as the left operand of `**` (`x as number ** 2`) — see below; the rejection itself is not pinnable
- A **non-null assertion in a decorator expression** — `@x!`, `@x.y!`, `@x!.y`. The `!` is not in the TC39 decorator grammar and acorn rejects it, but tsc accepts all three with no diagnostic — TypeScript's grammar admits them — and prettier formats them. It is the one member of the decorator grammar's deliberate exclusion list (binary operators, `[…]`, `?.`, tagged templates, `++`/`--`) that carries no argument of its own: the others stay unconsumed so the construct *after* the decorator can parse — the `*` of `@fn *a() {}` being the motivating case — and nothing valid after a decorator begins with `!`. tsv prints the parenthesized form prettier does, so there is no formatting divergence; the bare and doubly-parenthesized spellings ride as `unformatted_*` variants — [non_null_expression](../tests/fixtures/typescript/typescript_specific/decorators/non_null_expression/)
- **A function body inside a `declare namespace` / `declare module`** — `declare namespace N { function f() {} }`. The function carries no `declare` of its own, so it is grammatically an ordinary declaration with a body; the ambient-context violation is tsc's **TS1183**, a static-semantic early error tsv defers, and prettier formats it. acorn enforces TS1183 and rejects. A *bodiless* signature in the same position stays a `TSDeclareFunction` (not a divergence — acorn accepts it), and a **top-level** `declare function f() {}` still rejects on both sides, the `declare` keyword grammatically forcing a bodiless signature — [function_body](../tests/fixtures/typescript/declarations/namespace/function_body_svelte_divergence/)
- **An ambient `async` signature** — `declare async function f(): Promise<void>;`, including the generator-combined `declare async function*` and the `export declare` spelling. TypeScript's **TS1040** ("'async' modifier cannot be used in an ambient context") is a *checker* grammar error, not a parse error: tsc's parser builds one signature carrying `[DeclareKeyword, AsyncKeyword]` modifiers and reports an empty `parseDiagnostics`, so tsv defers it with the rest of the ambient-context family. acorn here is **inconsistent** rather than strict — it rejects the bare form (`Unexpected token`) while *accepting* `export declare async function`, and emitting exactly the node tsv builds (`declare: true, async: true`). A verdict reached in one spelling and not the other is a slip, not a judgement, so tsv follows tsc's acceptance while still matching acorn's *shape*. The `[no LineTerminator here]` on `async` survives the widening, and is enforced before the ambient reading is committed to: `declare async⏎function f(): void;` is not one ambient signature (tsc splits it; tsv rejects it). prettier rejects the construct too, so the fixture pins both oracles' failures at once — [declare/function/async](../tests/fixtures/typescript/typescript_specific/declare/function/async_svelte_prettier_divergence/); the head's comment gaps ride a second fixture, since `declare`→`async` is a seam only this construct opens — [declare/function/async_keyword_comment](../tests/fixtures/typescript/typescript_specific/declare/function/async_keyword_comment_svelte_prettier_divergence/). The generator `*` **alone** is not a divergence here — acorn accepts `declare function* g()` — only prettier rejects it, catalogued in [conformance_prettier_ts.md §Prettier rejects valid input](./conformance_prettier_ts.md#prettier-rejects-valid-input)
- **`readonly` on a method signature** — `interface I { readonly x(): void }`, in an interface or a type literal, optional, generic and computed- or string-keyed alike. TypeScript's **TS1024** ("'readonly' modifier can only appear on a property declaration or index signature") is a *checker* grammar error: tsc's parser builds a `MethodSignature` carrying a `ReadonlyKeyword` modifier and reports an empty `parseDiagnostics`, so tsv parses it with the rest of the modifier early-error family and keeps the token — the formatter prints it, and the wire's `TSMethodSignature` carries `readonly: true`, a field no acorn-valid input reaches. acorn-typescript rejects it in the parser (`ReadonlyForMethodSignature`), and prettier rejects it too — [types/method_signature_readonly](../tests/fixtures/typescript/types/method_signature_readonly_svelte_prettier_divergence/). The modifier needs its member on the same line, as tsc's `nextTokenIsOnSameLineAndCanFollowModifier` reads it: across a line break `readonly` is a member of its own, which acorn reads too. The other modifiers tsc's parser takes on a type member (`public`, `static`, `async`, …; TS1070 at the checker) are rejected by tsv as by acorn.
- **A hashbang behind a leading BOM** — a file `⟨BOM⟩#!/usr/bin/env node`. A hashbang is read only at the start of the source text (`InputElementHashbangOrRegExp`, ecma262 §Hashbang Comments), and acorn-typescript, which reads its input as a string, takes the U+FEFF as `WhiteSpace` ahead of it and rejects the `#!` (`Unexpected character '!'`), as tsc's `createSourceFile` does on a string still holding the BOM (TS18026). But the BOM is the file's encoding mark, not its text: a UTF-8 decode strips it (WHATWG Encoding), as Node does before it reads the hashbang and tsc's file reader does before it parses, and tsv's lexer already skips it as such. So tsv reads the hashbang there, in a whole file only — inside a Svelte `<script>` a U+FEFF is content and no hashbang follows it. No hashbang is read in a Svelte `<script>` or template expression at all: an island is never the start of a source text, so a `#!` at its first byte is an error, as Svelte's parser reports it. The TypeScript wire keeps file coordinates, the BOM counted as everywhere else. No canonical wire exists to pin, so the fixture is format-side — [syntax/comments/hashbang_bom](../tests/fixtures/typescript/syntax/comments/hashbang_bom_prettier_divergence/) — and the positions are pinned in `tests/hashbang_leading_bom.rs`.
- **`export declare` split from its declaration** — `export declare⏎class B {}`, and the same for every head `declare` takes (e.g. `function`, `namespace`, `enum`, `const`, `interface`, `type`, `abstract class`). `declare` carries a `[no LineTerminator here]`, so behind `export` a break leaves `export` with nothing to attach to: **tsc rejects each with TS1128** ("Declaration or statement expected") and prettier rejects them too. acorn instead **welds across the break**, building the very tree it builds for the same-line spelling — one `ExportNamedDeclaration` over a `ClassDeclaration` with `declare: true` — so the line terminator simply vanishes. A tree that silently discards a break both other oracles treat as fatal is worse than no tree, the same call made for the decorated sibling below; the check sits once at the post-`declare` dispatch so the heads cannot drift apart — [declare/export_line_break](../tests/fixtures/typescript/typescript_specific/declare/export_line_break_svelte_divergence/). Only the modifier→declaration gap is restricted: `export⏎declare class B {}` stays valid (`export` carries no such restriction), as does the statement-path `declare⏎class B {}`, where `declare` demotes to an expression statement — both pinned in [declare/line_break](../tests/fixtures/typescript/typescript_specific/declare/line_break/). The `export abstract⏎class` and `export declare abstract⏎class` spellings are rejected by acorn too, so they ride as ordinary `input_invalid_*` files rather than divergences. acorn welds the same way one position over, at `export default abstract⏎class Base {}`, where tsc and prettier instead read two statements (`export default abstract;` then `class Base {}`) — the `[no LineTerminator here]` its `async` neighbour already honored. tsv follows tsc and **demotes** rather than rejecting there, since `abstract` is a perfectly good default-exported identifier; so the bare `export default abstract;` parses too, which an unconditional demand for `class` would refuse. The AST difference is reachable only from an input that is nobody's fixed point, so it is pinned as a formatting claim instead — the `unformatted_asi` variant of [abstract/export_default_line_break](../tests/fixtures/typescript/declarations/class/abstract/export_default_line_break/), which both formatters normalize to the two-statement form, with the trees themselves asserted directly in [class_modifier_line_break.rs](../tests/class_modifier_line_break.rs) — a variant tsv parses differently from the canonical parser has no pin shape ([fixture_overview.md §P4](./fixture_overview.md)). **Upstream candidate**: acorn-typescript — `isAbstractClass`'s `this.lookahead().type === tt._class` omits the `hasPrecedingLineBreak` test tsc's `nextTokenIsClassKeywordOnSameLine` makes, where its `async` neighbour in the same `parseExportDefaultDeclaration` already honours the restriction
- **The callee of an optional call with type arguments** — `a.b?.<T>(x)`, `fn?.<T>(x)`, `g()?.<T>(x)`. Only the call is optional: the `?.` belongs to it, and its callee is an ordinary member access, reference or call, as typescript-estree, tsc and acorn's own `a.b?.(x)` read it. acorn-typescript's `parseSubscript` sets `optional: true` on the callee, whatever its type, in its `?.<` branch (before it parses the type arguments; the call gets its own `optional: true` as for `?.(`), so a callee `MemberExpression` or `CallExpression` reads `optional: true`, and any other callee — an `Identifier`, `this`, `a!`, `new A()`, a tagged template, a parenthesized `(a?.b)` — carries an `optional: true` its node type does not have. That flag is not inert: Svelte's `remove_typescript_nodes` keeps it and esrap prints it, so stock Svelte compiles `a.b?.<string>(1)` to `a?.b?.(1)` — with `a` nullish, the source throws a `TypeError` where the compiled code yields `undefined`. tsv writes each node's own `optional`: a member or call callee is `optional: false` (any other carries no `optional`) unless it holds its own `?.` — `a?.b?.<T>(x)` keeps the member's `optional: true`. That field is the only difference, and every fixture that parses a `?.<` is a `_svelte_divergence` for it — [optional_chain_type_args](../tests/fixtures/typescript/expressions/calls/optional_chain_type_args_svelte_divergence/), [curried_callback_type_args_optional](../tests/fixtures/typescript/expressions/calls/curried_callback_type_args_optional_svelte_divergence/), [callee_comment_optional_args](../tests/fixtures/typescript/expressions/calls/callee_comment_optional_args_svelte_divergence/), [type_args_broken_last_arg_hug_long](../tests/fixtures/typescript/expressions/calls/type_args_broken_last_arg_hug_long_svelte_divergence/), [chained/type_arg_hug_convergence_long](../tests/fixtures/typescript/expressions/calls/chained/type_arg_hug_convergence_long_svelte_prettier_divergence/), [shift_left_vs_type_args](../tests/fixtures/typescript/expressions/binary/shift_left_vs_type_args_svelte_divergence/), [less_than_function_type_head](../tests/fixtures/typescript/syntax/disambiguation/less_than_function_type_head_svelte_divergence/), [less_than_escaped_identifier](../tests/fixtures/typescript/syntax/disambiguation/less_than_escaped_identifier_svelte_divergence/) — and the corpus differential classifies the field as `optional_call_type_args_callee` (`DOCUMENTED_MATCHERS`). **Upstream candidate**: acorn-typescript — drop the `base.optional = true` in `parseSubscript`'s `?.<` branch
- **An optional call with type arguments after an argument-less `new`** — `new f?.<T>(x)`. The `?.` can extend neither the callee of `new` nor the argument-less `new f` behind it, so **tsc rejects with TS1209** ("Invalid optional chain from new expression"), as prettier does in a `<script>` body; in a template prettier accepts it and prints `{new f()?.<T>(x)}`, inventing the argument list as acorn does. acorn-typescript accepts: inside a `new` callee its `parseSubscript` stops ahead of a `?.<` instead of refusing it, so the optional call attaches to the finished `new f` outside, and the tree is `new f()?.<T>(x)`'s — an argument list the author never wrote, which tsc calls an error. Without the type arguments (`new f?.(x)`) acorn refuses the same position ("Optional chaining cannot appear in the callee of new expressions"), and tsv rejects both — [new/callee_optional_call_type_args](../tests/fixtures/typescript/expressions/new/callee_optional_call_type_args_svelte_divergence/). Its mirror, type arguments first (`new f<T>?.(x)`, `new a.b<T>?.()`), every parser rejects, so it rides as the `input_invalid_*` files of [new/callee_type_args_follow](../tests/fixtures/typescript/expressions/new/callee_type_args_follow/), beside the valid spellings that settle the `new` first (`new f<T>()?.(x)`, `(new f<T>)?.(x)`) and the line-break reading that binds the list to the callee instead (`new f<T>⏎[x](y)` constructs `f<T>[x]`, printed `new (f<T>)[x](y)`).
- **An exported `global` augmentation** — `export global { }` and `export declare global { }`. **tsc parses both** (empty `parseDiagnostics`) and prettier formats both, byte-identically to tsv; acorn rejects both with `'export declare' must be followed by an ambient declaration.` The gate is acorn's `tokenIsTSDeclarationStart`, which backs its `shouldParseExportStatement` and enumerates every sibling ambient head — `abstract`, `declare`, `enum`, `module`, `namespace`, `interface`, `type` — omitting exactly one, `global`, while acorn's own statement path parses `global { }` happily and it accepts `export declare namespace N {}` / `export declare module 'a' {}`, the same production one name over. A verdict reached for every sibling and not for this one is an oracle slip rather than a judgement, the same call made for the ambient `async` signature above, so tsv follows tsc's acceptance. The **bodyless** spellings are rejected by all three and ride as `input_invalid_*` files in the same fixture — with no body the augmentation is not a declaration under tsc's `isDeclaration` and `export` is left with nothing to attach to. One check states it (`Parser::require_exported_global_body`) at both export arms, because tsv accepted `export declare global { }` while rejecting `export global { }`, a split neither oracle makes — [namespace/global_export](../tests/fixtures/typescript/declarations/namespace/global_export_svelte_divergence/). Without `export`, the bodyless `declare global;` is accepted by tsv and acorn and diverges from prettier instead, catalogued in [conformance_prettier_ts.md §TypeScript](./conformance_prettier_ts.md#typescript)
- **A reserved word as a local export specifier's name**, with or without the inline `type` modifier — `export { default };`, `export { type default };`, `export { type if as b };`. With no `from` clause the specifier's local name is an `IdentifierReference`, and a reserved word there is the `ReferencedBindings` Static Semantics early error (ecma262 §sec-exports-static-semantics-early-errors), not a production: **tsc's parser accepts** every spelling (empty `parseDiagnostics`) and prettier formats them unchanged, while acorn rejects them (`Unexpected keyword`). tsv defers the early error, as for the rest of the strict-mode list ([checklist_typescript.md §Strictness](./checklist_typescript.md)), and the `type` modifier does not change which name the grammar reads, so the modified and unmodified specifiers parse alike. Behind a `from` clause the same specifiers are valid to all three oracles — a reserved word there names another module's export, any `IdentifierName` — [type_modifier_reserved_word_local](../tests/fixtures/typescript/modules/exports/type_modifier_reserved_word_local_svelte_divergence/)
- **A cast target with a default, in a no-declaration `for`-in/of head** — `for ([(c as T) = 1] of arr)`. The inner `=` converts under *assignment* rules (a cast target is legal there, and its assertion node survives), then the for-head converts the whole pattern again under *binding* rules, where acorn raises "Unexpected type cast in parameter position". tsc accepts with no diagnostic, so tsv converts the inner `=` under assignment rules in a for-head too — [cast_target_destructure_default_for_head](../tests/fixtures/typescript/expressions/assignment/cast_target_destructure_default_for_head_svelte_divergence/). The **bare** cast target in the same position is the entry below
- **A type-assertion target in a no-declaration `for`-in/of head** — `for (a! of arr)`, `for (a.b! in obj)`, `for ([a!, { b: c! }] of arr)`, and the binary-level `for (a as T of arr)` / `for (a satisfies T in obj)` / `for (<T>a of arr)` / `for ([a as T] of arr)`, a JSDoc cast over any of them included. acorn-typescript converts a for-head target in *binding* mode, where every assertion kind raises "Unexpected type cast in parameter position" — the same head with the `!` one member deeper (`for (a!.b of arr)`) it accepts, so its rule admits the compound and refuses the atom. **tsc accepts every form**, parser and checker: `checkReferenceExpression` skips assertions and parens together and asks only that an identifier or an access expression remain, one rule for the `=` left and the for-head alike, and tsc's own suite asserts `for ((g satisfies number) of [10])` with a clean baseline (`compiler/referenceSatisfiesExpression.ts`); in TypeScript's grammar `a!` is a member-expression postfix (tsc's `parseMemberExpressionRest`), the same production that yields `a.b`. ecma262 makes the for-head's target rule a *Static Semantics: Early Error* (the LHS's `AssignmentTargetType` must be simple), the class tsv defers, and tsv already accepted the same assertions as parenthesized `=` targets (`(a as T) = 1`). prettier formats every form, printing the binary-level assertions **without** parens in a for head (it strips `(a as T)` to `a as T`, unlike the `=` target it keeps as `(a as T) = 1`), so the paren spellings ride as `unformatted_*` variants. The line stays where tsc's checker draws it: a target that is not a simple reference under its assertions — a call, `this`, and an **optional chain** (`for (a?.b of arr)`, `for (a?.b! of arr)`, TS2780 / TS2781; acorn rejects it too, `Optional chaining cannot appear in left-hand side`) — is a syntax error on both sides, pinned by the fixture's `input_invalid_*` files, and a binding position (`function f(a!)`, `const [a!] = x`) rejects on both sides as before. The head is a `LeftHandSideExpression` position but not an assignment context, so the deferral the non-simple assignment target and the optional-chain assignment target below take does not reach it: the chain rejects here though tsc's parser accepts it and the wire has a shape for it (a `ChainExpression` as `left`, the one an assignment carries) — [cast_target_for_head](../tests/fixtures/typescript/expressions/assignment/cast_target_for_head_svelte_divergence/). The JSDoc cast over a nested assertion (`for ([/** @type {T} */ (a as U)] of arr)`) has no fixture form — prettier's TypeScript parser strips a JSDoc cast's parens in a for head, so no input holds it as a fixed point — and is pinned by [`tests/nonsimple_assignment_target.rs`](../tests/nonsimple_assignment_target.rs) with the optional-chain seal (`for ((a?.b).c of arr)` is an ordinary member target)
- **A TypeScript import-equals at `Goal::Script`** — `import x = A.B`, `import x = require('y')`, `import await = foo.await`. Not an ES `ImportDeclaration` and so not a `ModuleItem`: it predates ES modules and is how a script or namespace aliases, which is why tsv's goal gate fires at the two `ImportDeclaration` construction sites rather than on the `import` keyword. tsc asserts the shape in `conformance/externalModules/topLevelAwait.2.ts` (commented *"await allowed in import=namespace when not a module"*, no `.errors.txt`). acorn's rejection is base acorn's ES-grammar check firing before the TS plugin sees the statement — a slip, not a judgement. Every genuine ES import shape still rejects at that goal — [import_equals](../tests/fixtures/typescript/script_goal/import_equals_svelte_divergence/)
- **An `export` or `import` inside a namespace or ambient-module body at `Goal::Script`** — `namespace N { export const a = 1; }` (a decorated `export class` there too), a `module M` body, `declare namespace D { export const c: number; }`, `declare module 'a' { import x from 'b'; }`. The goal gate is a rule about the *file's* top level: a namespace or module body is TypeScript's own module-item context at either goal, and tsc decides whether a file is a module from its top-level statements alone (`isFileProbablyExternalModule`), so a file whose exports all sit inside namespaces is a script, parsed with no diagnostic. tsv's two module-item gates fire at the `Program` top level for that reason, and a namespace body's `export` is no proof the file is a module (the format fallback reads that proof). acorn-typescript's `tsParseModuleBlock` reads the body as top level (`parseStatement(null, true)`), where base acorn's `sourceType` check fires before the plugin's own reading is consulted — the same slip as import-equals above. `import.meta` is not a module item and stays a gate in every position — [namespace_body_module_items](../tests/fixtures/typescript/script_goal/namespace_body_module_items_svelte_divergence/)
- A **`"use strict"` directive in a function with a non-simple parameter list** —
  `function fn(a = 010) { 'use strict'; }`, and the arrow and method spellings. ecma262
  makes the directive a Syntax Error there (sec-function-definitions-static-semantics-early-errors),
  a deferred early error in tsv like the rest of the strict-mode list; acorn enforces it.
  The parameters parse under the *outer* mode on both sides, which is what the fixture
  pins at `Goal::Script`: the default's legacy octal is legal while the same literal in
  the body is not. prettier rejects the octal outright (tsc's scanner), so the fixture
  is a prettier divergence too —
  [script_goal/nonsimple_params_directive](../tests/fixtures/typescript/script_goal/nonsimple_params_directive_svelte_prettier_divergence/)
- A **non-simple assignment target** — a call (`foo() = bar`, `foo() += 1`), a literal (`1 >>= 2`), `this` (`this = x`), a `new` expression (`new a() = 1`), or an instantiation expression (`f<T> += c`, `a.b<T> -= c`; a `+=` / `-=` after the type arguments is its own token, not the `+` / `-` ahead of which tsc and acorn read `<…>` as a comparison chain). The production is `LeftHandSideExpression = AssignmentExpression`; the "is it assignable?" refinement (`AssignmentTargetType`) is an early error layered on top, which tsv defers, so every one parses and prettier formats every one. acorn enforces it (`Assigning to rvalue`). A **parenthesized** left that is not a `LeftHandSideExpression` bare is the same class — `(-a) = 1`, `(a++) += 1`, `(await a) = 1`, `(a + b) = 1`, `(a ?? b) = 1`, `(a ? b : c) = 1`, `(() => b) = 1`, `(yield a) = 1`, `x = (function () {}) = 1`, whole or as a destructuring default's target (`[(-a) = 1] = x`): a `ParenthesizedExpression` is a `PrimaryExpression`, so the production derives it, and tsc's parser accepts every one. tsv parses them and keeps the pair (prettier strips it, a cataloged divergence: [conformance_prettier_ts.md §TypeScript](./conformance_prettier_ts.md#typescript), "Non-LHS assignment target parens") — [operator_target_paren](../tests/fixtures/typescript/expressions/assignment/operator_target_paren_svelte_prettier_divergence/), [assignment_tier_target_paren](../tests/fixtures/typescript/expressions/assignment/assignment_tier_target_paren_svelte_prettier_divergence/), [function_target_paren](../tests/fixtures/typescript/expressions/assignment/function_target_paren_svelte_prettier_divergence/). **Bare, the same operators are a grammar error, not the deferred class**: `-a = 1`, `typeof a = 1`, `++a = 1`, `a++ += 1`, `await a = 1` (so `await using [a] = x`, which reads as `await (using[a]) = x`), `a + b = 1`, `a ?? b = 1` — and a destructuring default's target, since the element is an assignment before any cover reparse (`[-a = 1] = x`, `({ a: -b = 1 } = x)`) — have no `LeftHandSideExpression` on the left, so no production derives them; tsc's parser (TS1005), acorn and prettier reject every one as written, and so does tsv (acorn skips the check for a compound operator inside a paren or a call argument list, and accepts `g(a + b >>= c)` there — the entry below). So does a bare type assertion, over any operand: over a non-simple one (`-a as T = 1`, `fn() as T = 1`, `<T>fn() = 1`) both oracles reject too — the `input_invalid_*` files of [operator_target](../tests/fixtures/typescript/expressions/assignment/operator_target/) and [cast_target](../tests/fixtures/typescript/expressions/assignment/cast_target/) — and over a simple one acorn accepts, the over-rejection two entries below. The deferral does **not** reach a no-declaration `for`-in/of head — that is a `LeftHandSideExpression` position but not an assignment context, so a non-simple target there stays a parse error in tsv as in prettier. Nor does it reach the shapes with no faithful reprint, which tsv rejects as acorn does: a compound operator covering a default (`[a += b] = xs` — the pattern node has no slot for the operator, so converting would delete it), a parenthesized assignment as the *whole* target (`(a = b) = 1`, `for ((a = b) of xs)` — target conversion turns the parenthesized `=` into an `AssignmentPattern`, a node acorn's grammar has only as a pattern child, so no assignment is left for a kept pair to wrap; a conditional, arrow or `yield` is never converted and survives as itself), a parenthesized object or array literal or assignment anywhere in an `=` or for-head target or a Svelte pattern (`({ a }) = x`, `[(a = b)] = xs`, `[({ a })] = x`, `for (({ a }) of xs)`, `{#each xs as [(a = 1)]}` — acorn `Assigning to rvalue`, tsc's checker TS2779; the paren-free reprint is a different, valid program, a pattern or a default where the input held a pair; a parenthesized *simple* target such as `[(a)] = xs` stays a target, a parenthesized non-simple one such as `(f()) = 1` defers with this entry, and so does an object rest's own target, `({ ...({ a }) } = x)`, which admits no pattern with or without the pair — tsc's parser accepts both spellings; acorn drops its record of the pair when a later element or value of that literal or one enclosing it is itself an `=` assignment, so it accepts `[({ b }), a = 1] = x` and `[(a = 1), b = c] = x`, an over-rejection tsv keeps on the spec's side — [paren_target_sibling_default](../tests/fixtures/typescript/expressions/destructuring/paren_target_sibling_default_svelte_divergence/) and its [assign](../tests/fixtures/typescript/expressions/destructuring/paren_target_sibling_default_assign_svelte_divergence/), [array](../tests/fixtures/typescript/expressions/destructuring/paren_target_sibling_default_array_svelte_divergence/), [property](../tests/fixtures/typescript/expressions/destructuring/paren_target_sibling_default_property_svelte_divergence/) and [for_of](../tests/fixtures/typescript/expressions/destructuring/paren_target_sibling_default_for_of_svelte_divergence/) siblings; **Upstream candidate**: acorn — a later `=` element clears `parenthesizedAssign`), and a method, accessor or generator property anywhere in an `=` target (`({ get f() {} } = x)`, `[{ f() {} }] = x`, `({ ...{ f() {} } } = x)` — no pattern property carries one, so converting the value would reprint a data property; acorn rejects every one, and tsc's grammar check reports TS1136); the first two are the fixture's `input_invalid_*` siblings — [nonsimple_target](../tests/fixtures/typescript/expressions/assignment/nonsimple_target_svelte_divergence/) — the parenthesized literal is the `input_invalid_paren_*` files of [paren_target](../tests/fixtures/typescript/expressions/destructuring/paren_target/), and the method shapes are [method_target](../tests/fixtures/typescript/expressions/destructuring/method_target/)
- A **compound assignment to a binary expression inside a paren or a call argument list** — `g(a + b >>= c)`, `g(a < b >>= c)`, `(a < b >>= c)`, and the glued type-argument spellings that read as one: `g(f<T>>= c)` is `g(f < T >>= c)` and `x = (f<A<B>>=c)` is `x = (f < A < B >>= c)`, since the longest punctuator swallows a `>` glued to the would-be close (tsc's `reScanGreaterToken`), so no list closes. The left is not a `LeftHandSideExpression`, so no production derives the assignment (ecma262 §13.15) — the grammar error of the bare operator target in the entry above, not its deferred early error — and tsc's parser rejects every one (TS1005). acorn-typescript accepts them, building an `AssignmentExpression` over a `BinaryExpression` left: a gap in its own check, not a reading. It validates an assignment's left only outside a paren or a call argument list; inside one the list may still be an arrow's parameters (`maybeInArrowParameters`), so it skips the `checkLValSimple` a compound operator gets and never runs it once the list is not an arrow. The window reaches everything nested in the list until a function body resets it — an object value, an array element, a template hole, a spread, an arrow-parameter default, `async (…)`, `g?.(…)` — while outside it (a bare statement, `x = { k: a + b >>= c }`, an arrow body) acorn rejects the same form, as it rejects the `=` operator inside the window, whose left it converts to a pattern. tsv rejects in every position (`Invalid left-hand side in assignment`), so each fixture is a `tsv_rejects.txt` over-rejection graded against Svelte's live parse — [call_arg_additive](../tests/fixtures/typescript/expressions/assignment/operator_target_compound_paren_list/call_arg_additive_svelte_divergence/), [call_arg_relational](../tests/fixtures/typescript/expressions/assignment/operator_target_compound_paren_list/call_arg_relational_svelte_divergence/), [call_arg_glued_close](../tests/fixtures/typescript/expressions/assignment/operator_target_compound_paren_list/call_arg_glued_close_svelte_divergence/), [paren_relational](../tests/fixtures/typescript/expressions/assignment/operator_target_compound_paren_list/paren_relational_svelte_divergence/), [paren_glued_nested_close](../tests/fixtures/typescript/expressions/assignment/operator_target_compound_paren_list/paren_glued_nested_close_svelte_divergence/)
- A **bare type assertion as an assignment target** — `a as T = c`, `a satisfies T += c`, `<T>a = c`, `a.b as T ??= c`, `a as A as B = c`, under every assignment operator and in every position (a destructuring default's target included: `[a as T = 1] = c`). acorn-typescript accepts an `as`, `satisfies` or angle-bracket assertion as a target when its operand, under further assertions, is an identifier or a member (its target check admits the assertion kinds), building an `AssignmentExpression` whose `left` is the assertion node. The left is not a `LeftHandSideExpression`, so no production derives the form (ecma262 §13.15) — the grammar error of the bare operator target above, not the deferred `AssignmentTargetType` early error — and tsc's parser rejects every one (TS1005 `';' expected.`: `parseAssignmentExpressionOrHigher` reads an assignment operator only after a `LeftHandSideExpression`), as does prettier. Accepting it would leave the formatter only a repair: the one spelling every parser reads, `(a as T) = c`, turns a program tsc rejects into one it accepts, and is no reprint of the input. tsv rejects (`Invalid left-hand side in assignment`), as it does the bare assertion under `**` ([exponentiation_type_assertion_bare](../tests/fixtures/typescript/expressions/exponentiation_type_assertion_bare_svelte_divergence/)). The parenthesized target stays the deferred class — `(a as T) = c` and `(<T>a) += c` parse and keep their pair ([cast_target](../tests/fixtures/typescript/expressions/assignment/cast_target/)) — and an assertion that is a destructuring element's own target (`[a as T] = c`, `({ x: a as T } = c)`), a no-declaration for-in/of head's target (`for (a as T of b)`, the for-head entry earlier in this section) or the operand of a non-null (`(a as T)! = c`) keeps parsing; every operator and position is pinned in [`tests/operator_assignment_target.rs`](../tests/operator_assignment_target.rs) — [cast_target_bare](../tests/fixtures/typescript/expressions/assignment/cast_target_bare_svelte_divergence/)
- A **`>`-led compound assignment to an instantiation expression** — `f<T> >>= c`, `f<T> >>>= c`. tsc's **grammar** takes a type argument list in an expression only where the next token can follow one (`canFollowTypeArgumentsInExpression`), and a `>`-led token never can — the close and the `>` would be ambiguous with a re-scanned `>>` — so there is no instantiation to assign to, and the `<…>` falls back to a comparison with no operand (TS1109). That is a production refusal, not the deferred early error of `f<T> += c` in the non-simple-target entry above, so tsv rejects (`Expected expression, found '>>='`). acorn reads the list and refuses the assignment only by its target check, so the same window as the entry above lets it through: outside a paren or a call argument list both parsers reject (the `input_invalid_*` files of [instantiation_operator_follow](../tests/fixtures/typescript/typescript_specific/generics/instantiation_operator_follow/), which also carry the glued spellings — `f<T>>= c`, `f<A<B>>=c`, `a < b >>= c` — that read as a comparison assigned to), and inside one acorn accepts, building a `TSInstantiationExpression` left — [instantiation_shift_assign_call_arg](../tests/fixtures/typescript/typescript_specific/generics/instantiation_shift_assign_call_arg_svelte_divergence/). A same-line **`/=`** refuses the list by the same rule's other half: tsc takes a list only before a token that cannot start an expression, and `/=` can, as the head of a regular expression literal. So `f<T> /= c` is `f < T >` followed by an unterminated literal (TS1161), which tsv rejects (`Unterminated regular expression literal`) where acorn accepts the instantiation target inside a call argument list — [instantiation_divide_assign_call_arg](../tests/fixtures/typescript/typescript_specific/generics/instantiation_divide_assign_call_arg_svelte_divergence/) — and where the literal does close, `g(f<T> /= c/g)` is the comparison `(f < T) > /= c/g` to tsc and to tsv, while acorn builds `f<T> /= (c / g)` there (outside the window acorn reads the same instantiation and rejects the bare line — `f<T> /= c/g`, `x = f<T> /= c/g`, `Assigning to rvalue` — where tsc and tsv still read the comparison): an AST-shape divergence on a spelling tsv never prints (it keeps the relational-chain pair, `g((f < T) > /= c/g)`, which acorn reads as the comparison too), so it rides as an `unformatted_*` variant of [relational_chain_type_arg_parens_regex_follow](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_regex_follow/) and tsv's tree is pinned in `tests/nonsimple_assignment_target.rs`. Past a line break tsc takes the list (`f<T>⏎/= c` is an instantiation assigned to, the deferred class), so the printer, which joins the line, prints `(f<T>) /= c`. Only a spaced lone `>=` is an instantiation follow to acorn-typescript (`f<T> >= c` is `(f<T>) >= c`); tsv keeps that reading and the printer repairs it. Parenthesized, the target is a `LeftHandSideExpression` again — `(f<T>) >>= c` is the deferred class, acorn enforcing its early error outside the window — and tsv keeps the pair, which prettier strips to the bare spelling tsc's grammar refuses ([conformance_prettier_ts.md §TypeScript](./conformance_prettier_ts.md#typescript), "Instantiation expression parens") — [instantiation_target_paren](../tests/fixtures/typescript/expressions/assignment/instantiation_target_paren_svelte_prettier_divergence/)
- A **`<`, `+` or `-` after a would-be type-argument close** — `a = f<T><U>(z)`, `f<T>⏎<U>(z)`, `new f<T><U>(x)`, `a = f<T>⏎+c`, `a.b<T>⏎-c`, `g(f<T>⏎+c)`. tsc's grammar takes a type argument list in an expression only where the next token can follow one (`canFollowTypeArgumentsInExpression`), and it refuses `<`, `>`, `+` and `-` **before** it consults the line break: a list followed by `<` never makes sense to it, a `>` would be ambiguous with a re-scanned `>>`, and in that position `+` and `-` are unary operators, not binary ones. So `f<T><U>(z)` is the comparison `(f < T) > <U>(z)`, whose right operand is the angle-bracket type assertion `<U>(z)`, and `f<T>⏎+c` is `(f < T) > +c`, on one line or two, after a name, a member, a `new` callee (`(new f < T) > <U>(x)`, the `new` taking no arguments) or inside an argument list. acorn-typescript asks the line break first for `+` / `-` — its bail gives the list up ahead of a token that can start an expression only on the same line, so past a break it reads `(f<T>) + c`, an instantiation added to `c`, while on one line it agrees with tsc — and it never refuses a `<`: on any line it reads `f<T><U>(z)` as a call with a second list, `(f<T>)<U>(z)`, and `new f<T><U>(x)` as `new (f<T>)<U>(x)`. Each is a different program, which a type strip turns into `f + c` and `f(z)`. tsv follows tsc on every line. `++` / `--` and `+=` / `-=` are other tokens, past which tsc keeps the list (`f<T>⏎++c` is an instantiation and a new statement, `f<T>⏎+= c` an instantiation assigned to), and a `>`-led follower leaves tsc no program at all (the `>`-led entry above). Where tsc's comparison has no operand to read — the assertion `<U>` with none after it (`f<T><U>`, `new a.b<T><U>()`), a second list that is no single type (`new f<T><U, V>(x)`), a first list that reads as no expression (`f<string[]><U>(x)`, `f<void><U>(x)`) — tsc's parser rejects the text, and tsv keeps acorn-typescript's two lists, printing the pair both read alike (`(f<T>)<U>`; [conformance_prettier_ts.md §TypeScript](./conformance_prettier_ts.md#typescript), "Instantiation expression parens"). A text tsc rejects over a type-argument follower — a list kept that way, or a parse that fails having given one up (below) — is read as acorn reads it throughout, so a kept list makes tsv read every list in the text as acorn does, wherever it stands — later on the same spine (`f<() => A><U><V>(x)` calls `f<() => A><U>` with `<V>`, `f<string[]><U>(x)<V><W>(y)` calls with `<W>`), in an argument (`f<string[]><U>(g<T><V>(y))`), in another statement — rather than a comparison over a kept list that neither parser reads. The rule is whole-text: one such statement moves the others to acorn's reading too, which follows from tsc rejecting the whole text. Other tsc rejections don't trigger it: a text tsc rejects for another reason (an early error tsv defers, a failure with no list given up) keeps tsc's reading of its lists. tsc rejects a second way, which tsv's comparison cannot see from where it is read: the comparison parses but its context refuses its `,` — `const a = f<T, U><V>(x)` (a second declarator that is no binding), an arrow body, a conditional branch, a property value. acorn-typescript reads the lists there, and Svelte compiles `<script lang="ts">const a = f<T, U><V>(x);</script>`, so a parse that fails having given a list up is run once more reading every list as acorn does, and its tree is taken where it parses (where it does not, a `<script>` or template island reports the re-parse's error, acorn's reading's, which lands where Svelte's does — whether a Svelte head refused a reading or the parse failed on its own — and a standalone text the first parse's). A Svelte head is such a context: its own grammar refuses the comparison in `{@const a = f<T, U><V>(x)}` (a second declarator), `{#each f<T, U><V>(x) as item}` and `{#await f<T, U><V>(x) then v}` (a stop at the `,`, short of the `as` / `then`), `{@render f<T, U><V>(x)}` (no call) and `{const a = f<T,⏎U⏎><V>(x)}` (a declarator without an initializer ahead of the break), and each of those refusals runs as part of the island's parse, so the head is re-read as acorn's — as Svelte reads it — rather than rejected. In an argument list the `,` separates arguments and tsc accepts the text, so `g(f<T, U><V>(x))` stays tsc's two arguments, `f < T` and `U > <V>(x)`; a head whose own grammar reads the `,` as the comma operator is the same, so a bare sequence head holding the list — `{#if a, f<T, U><V>(x)}`, `{#await a, f<T, U><V>(x) then v}`, `{#each a, f<T, U><V>(x) as item}` — reads tsc's comparisons, not acorn's call (`tests/block_head_bare_sequence.rs`). Both readings are pinned in `tests/instantiation_less_than_follow.rs`. No `input.*` can hold a bare spelling: tsv's formatter joins the line and prints the chain with its `<` operand paired — `(f < T) > +c`, `(f < T) > <U>z`, `(new f() < T) > <U>z` — which every parser reads alike, so the readings ride as `unformatted_ours_*` variants and tsv's trees are pinned in Rust tests: the `+` / `-` follower in [relational_chain_type_arg_parens_unary_follow](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_unary_follow/) (`unformatted_ours_line_break`) and `tests/instantiation_line_break_unary_follow.rs`, the `<` follower in [relational_chain_type_arg_parens_assertion_follow](../tests/fixtures/typescript/expressions/binary/relational_chain_type_arg_parens_assertion_follow/), [callee_comparison_over_assertion](../tests/fixtures/typescript/expressions/new/callee_comparison_over_assertion_prettier_divergence/) and [less_than_index_comparison_over_assertion](../tests/fixtures/typescript/syntax/disambiguation/less_than_index_comparison_over_assertion_prettier_divergence/) (`unformatted_ours_same_line`, `unformatted_ours_line_break`) and `tests/instantiation_less_than_follow.rs`. **Upstream candidate**: acorn-typescript — its instantiation bail in `parseSubscript` should refuse a `<`, and a lone `+` / `-`, before the line-break test, as tsc's does.
- **`as` / `satisfies` after a would-be type-argument close** — `f<T> as T`, `f<T> satisfies T`, `x = a.b<T> as T`, `Type<number> as any`. tsc's `canFollowTypeArgumentsInExpression` keeps the list ahead of a binary operator before it asks whether the next token starts an expression, and `as` / `satisfies` are binary operators to it (relational precedence), so each is an assertion over the instantiation; Babel's TypeScript plugin and typescript-estree read it the same way. acorn-typescript lexes either word as a plain name, which starts an expression, so on the same line it reads the close as a comparison: `f<T> as T` is `f < T > as` followed by a stray `T` and does not parse, and where the type is also an expression the text is a different program (`f<T> as [T]` is `f < T > as[T]`, `f<T> as -1` is `f < T > as - 1`). tsv follows tsc on every spelling: it parses the assertion, the type strip blanks both the list and the assertion (`tests/fixtures_strip/erase/instantiation_as_satisfies`, ts-blank-space's own case among them), and the formatter prints the pair every parser reads as the assertion (`(f<T>) as T`). Where only acorn's comparison parses — no type behind the keyword (`f<T> as;`, `a < b > as;`) — tsv rejects the text as tsc does (TS1110). Past a line break both oracles keep the list and neither continues with the keyword. A Svelte block head's own `as` follows the close the same way — `{#each f<T> as item}`, which Svelte rejects for acorn's comparison (`f < T > as`, then a stray `item`), is the list and the head's binding to tsv, printed `{#each (f<T>) as item}`, the spelling Svelte accepts (the same over-acceptance, one root). The bare spellings are no format fixed point, so the normalization rides as the `unformatted_ours_bare` variant of [instantiation_paren_assertion_follow](../tests/fixtures/typescript/typescript_specific/generics/instantiation_paren_assertion_follow_prettier_divergence/) and the trees are pinned in [`tests/instantiation_assertion_follow.rs`](../tests/instantiation_assertion_follow.rs). **Upstream candidate**: acorn-typescript — its `parseSubscript` bail should let a same-line `as` / `satisfies` through, as tsc's does.
- A **bare instantiation's shape: a parenthesized `new` callee, an optional chain** — `new (a<b>)()`, `new (a.b<c>)()`, `new ((a?.b)!<c>)()`, and `a?.b<c>`, `new (a?.b<c>)()`, `` (a?.b<c>)`` ``, `(a?.b<c>)[0]`. tsc's parser reads an instantiation inside a `new` callee's parens as the callee (`NewExpression` over `ParenthesizedExpression` over `ExpressionWithTypeArguments`), and ends an optional chain before a bare type argument list: its `ExpressionWithTypeArguments` carries no `OptionalChain` flag and wraps the chain. tsv's wire follows both readings — `callee: TSInstantiationExpression` with no `typeArguments` on the `new`, and `TSInstantiationExpression` over a `ChainExpression`. acorn-typescript lifts a parenthesized callee's list onto the `NewExpression` (`callee: a`, `typeArguments: <b>` — the unparenthesized `new a<b>()`'s shape), and puts the instantiation inside the chain (`ChainExpression` over `TSInstantiationExpression`). Type arguments erase, so where nothing follows the instantiation each pair of trees is one runtime program and both formatters print the text as written; the difference is the wire alone. A **subscript past a line break** is the exception: tsc accepts a `[` on the next line as a type-argument follower, so `a?.b<T>⏎[0]` keeps its list, and its chain still ends at the instantiation — the subscript indexes `(a?.b)`. acorn-typescript extends the chain past the instantiation instead (`ChainExpression` over the subscript), so its `?.` short-circuits the subscript too, and stock Svelte compiles the input as `a?.b[0]`: two runtime programs. tsv's wire and both formatters follow tsc and print `(a?.b<T>)[0]`, the one spelling every parser reads as tsc reads the input; formatting moves a component off acorn-typescript's reading onto tsc's, the reading the wire rule takes everywhere. The input is no format fixed point, so `tests/instantiation_optional_chain_line_break_subscript.rs` pins its tree and printed form; the paired spelling is a fixture line. The corpus differential classifies acorn's two shapes by the `new_paren_callee_instantiation` and `chain_inside_instantiation` matchers, each gated on acorn's tell — a `new` whose `typeArguments` close inside the paren its callee opens, a `ChainExpression` whose top is an instantiation (acorn's tree of the line-break subscript, a `ChainExpression` whose top is the subscript, is outside both) — [instantiation_paren_chain_shape](../tests/fixtures/typescript/typescript_specific/generics/instantiation_paren_chain_shape_svelte_divergence/)
- An **optional chain as an assignment target** — `a?.b = c`, `a?.[0].c += d`, `a?.b ??= c`, a destructuring element (`[a?.b, ...a?.c] = x`, `({ x: a?.b } = y)`, `({ ...a?.b } = y)`) or default target (`[a?.b = 1] = x`), and the non-null spellings `a?.b! = c` / `a?.b!.c = d`. ecma262 gives `LeftHandSideExpression : OptionalExpression` an `AssignmentTargetType` of *invalid*, and the assignment, logical-assignment and destructuring early errors turn that into a Syntax Error — the same static-semantic class as the non-simple target above, so tsv defers it; **tsc's parser accepts every form** (the rejection is its checker's — TS2779, and TS2778 for the object-rest target) and prettier formats every one. acorn enforces it (`Optional chaining cannot appear in left-hand side`). The wire carries the target as the `ChainExpression` acorn builds for the same chain in a read position — as the whole `left` or as the pattern element. A redundant paren around the chain (`(a?.b) = c`) strips on both formatters. A paren **after** the chain seals it: `(a?.b).c = d` is an ordinary member target that acorn accepts too, so it is a plain fixture, [optional_chain_sealed_target](../tests/fixtures/typescript/expressions/assignment/optional_chain_sealed_target/). The deferral does not reach a no-declaration `for`-in/of head (`for (a?.b of xs)`), which rejects on both sides — see the type-assertion for-head entry above — [optional_chain_target](../tests/fixtures/typescript/expressions/assignment/optional_chain_target_svelte_divergence/)
- A **non-simple update operand** — an optional chain (`a?.b++`, `++a?.b`, `a?.b!--`), a call (`foo()++`, `--foo()`), or a literal (`1++`). The productions are `LeftHandSideExpression ++` / `++ UnaryExpression`; ecma262 §13.4.1 layers "It is an early Syntax Error if the AssignmentTargetType of … is *invalid*" on top, the same static-semantic rule as the two assignment-target entries above, so tsv defers it and the node reprints faithfully (`UpdateExpression.argument` carries any expression). **tsc's parser accepts every form** (its checker rejects: TS2777 / TS2357). acorn enforces it (`Optional chaining cannot appear in left-hand side` / `Assigning to rvalue`), and so does prettier's `typescript` parser, so the fixture is a prettier divergence too, cataloged in [conformance_prettier_ts.md §Prettier rejects valid input](./conformance_prettier_ts.md#prettier-rejects-valid-input) — [update_nonsimple_target](../tests/fixtures/typescript/expressions/unary/update_nonsimple_target_svelte_prettier_divergence/)
- A **shorthand property carrying an initializer** in an object *literal* — `({ a = 1 })`. `PropertyDefinition : CoverInitializedName` is a real production, present so `ObjectLiteral` can cover `ObjectAssignmentPattern`; the rejection is the early error layered on top ("It is a Syntax Error if any source text is matched by this production", [§13.2.5.1](https://tc39.es/ecma262/#sec-object-initializer-static-semantics-early-errors)). That wording is the one the reject-vs-defer line otherwise reads as grammar in disguise, which rejects ([conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line)); a **cover** production is the stated exception: it is not only an error hook but the parse of a valid pattern until a later token proves otherwise (`({ a = 1 } = x)`), so the parse that builds it keeps it, as tsc's parser does (tsc's rejection, TS1312, is its checker's). tsv defers it, so it parses as a `shorthand` `Property` whose `value` is an `AssignmentPattern` — the shape acorn reads every shorthand initializer into, and emits where it accepts the literal (on a compound operator's left inside a pair, `({ a = 1 } += x)`). acorn enforces it (`Shorthand property assignments are valid only in destructuring patterns`). Every *valid* spelling is refined to an `ObjectPattern` before it is printed, so the literal shape is reachable only where the early error is deferred — here, and on a compound operator's left, which is never refined ([compound_literal_target](../tests/fixtures/typescript/expressions/assignment/compound_literal_target/)) — which is why the property's comment seam had never been asked about it — [shorthand_initializer_name_comment](../tests/fixtures/typescript/expressions/objects/shorthand_initializer_name_comment_svelte_divergence/)

**An optional member or parameter inside a block binding's type annotation** —
`{#each xs as e: { a?: number }}`. Both parsers accept; the ASTs differ, and tsv's is the
source's. Svelte reads a block binding's `: T` by tricking acorn into parsing a synthetic
expression, and part of that trick **rewrites the remaining template**
(`1-parse/read/context.js`, `read_type_annotation`):

```js
parser.template.slice(parser.index).replace(/\?\s*:/g, ':');
```

Its stated purpose is to stop acorn-TS reading a following parameter as a sequence
expression, but the substitution lands in the very string acorn then measures positions
in. So for any annotation containing a `?:`, Svelte loses `optional: true` (the `?` is
gone before the parse) and reports every offset after it **one byte short** — its
`TSPropertySignature` span slices to `a?: numbe`, a truncated token. The shortfall escapes
the annotation, because the head reader measures from it: `TSTypeAnnotation.end` comes back
one short of taking in the type literal's own `}`, the `{#each}` reader consumes that brace
as the head's closer, and the block body's first `Text` node then begins on the head's real
closing brace with a stray `}` in its `data`/`raw`. tsv parses the real source and emits the real thing. The rewrite has a **second landing**:
where the annotation is an object type its own `}` absorbs the one-byte slip and the document
parses with a corrupted AST, but a **function type** has no absorbing token, so
`{#each xs as e: (a?: number) => void}` makes the head reader run out of head and canonical
**rejects** it (`expected_token`) where tsv parses it — an over-acceptance whose `?`-free
control (`(a) => void`, accepted by both) is what attributes it to the `?:` rather than the
arrow, pinned in
[block_pattern_annotation_span.rs](../tests/block_pattern_annotation_span.rs). The adjacent-colon, `?`-free spelling every other fixture uses matches exactly — the
regex finds nothing to substitute — which is why this stayed invisible until an injected
input produced one ([audits.md §Wire-Injection](./audits.md#wire-injection-audit-wireaudit)) —
[context_annotation_optional_member](../tests/fixtures/svelte/blocks/each/context_annotation_optional_member_svelte_divergence/)

**An expression tail after a block binding's type annotation** —
`{@const a: T as U = x}`, `{:then v: T satisfies U}`, `{#await p then v: T + 1}`,
`{#each xs as x: A ? B : C (x)}`. Canonical accepts; **tsv rejects**, a `tsv_rejects.txt`
over-rejection. It is the same reader as the entry above. `read_type_annotation` does not parse
a type. It eats the `:`, overwrites the five code units ending at it with `_ as `, and hands acorn
an *expression* parse from there. It then trims only two things off the result: a
`{@const}`'s `= init` (an `AssignmentExpression` is re-parsed up to its `=`) and anything after
a top-level `,` (a `SequenceExpression` keeps its first operand). Whatever else acorn-typescript
reads as one expression becomes the annotation's extent. The node emitted is
`{ type: 'TSTypeAnnotation', typeAnnotation: expression.typeAnnotation }` — the *outermost*
expression's own field — so the annotation has no tree for anything but its last type:

- **An `as` / `satisfies` chain** — `T as U`, `T satisfies U`, `T as U as V`, `T | U as V`,
  `keyof T as U`, `(T) as U`, `T as const` — is accepted in every `read_pattern` position:
  `{@const}`, `{#each}`, both `{#await}` shorthands, `{:then}`, `{:catch}`. The span covers
  the whole run, but `typeAnnotation` is only the **last** type. `T` is dropped, and `as const`
  comes back as a `TSTypeReference` named `const`.
- **Any other binary, logical or conditional operator** — `T + 1`, `T && U`, `T ?? U`,
  `T == U`, `T in U`, `T instanceof U`, `T > U`, `T ? U : V` — is accepted in every block
  position, with **no `typeAnnotation` at all**. `{@const}` rejects these, because its `= init`
  lands inside the operand (`T ? U : V = x` puts the assignment in the alternate) or makes the
  target invalid (`T + 1 = x`).
- **The `{#each}` key is swallowed by any operator tail.** An operator tail's last operand is a
  `LeftHandSideExpression`, so the key's `(` continues it as a call:
  `{#each xs as x: A ? B : C (x)}`, `x: T + C (x)`, `x: T && C (x)` and `[a]: T + 1 (a)` each
  yield an annotation that runs through the parenthesized key, and a block with **no key**. An
  `as` / `satisfies` chain keeps the key (`x: T as U (x)` → key `x`), because a type cannot be
  called, and so does an index (`x: T + 1, i (x)`), because the top-level `,` ends the parse
  before the key.

None of these is a type. tsc's parser rejects every one in every annotation position, variable,
parameter, `catch` binding and `for` head alike, with TS1005 (`',' expected.`,
`';' expected.` or `')' expected.`, depending on where the error lands). So this is a grammar
error — tsc's parser diagnoses it. acorn-typescript and prettier's `typescript` parser reject
`let v: T as U` too. The acceptance comes only from the synthetic `_ as` expression. A grammar
error is one tsv rejects rather than defers
([conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line)).
No faithful tree exists to emit. Canonical's own tree either loses the author's type or has
none. prettier-plugin-svelte prints `{@const}` verbatim, but in the block positions it prints from
that tree, so it drops `T` (`{#await p then v: U}`) and throws on the type-less ones. So tsv rejects rather than build either
tree, as it does with the bare assertion under `**`
([exponentiation_type_assertion_bare](../tests/fixtures/typescript/expressions/exponentiation_type_assertion_bare_svelte_divergence/))
and the decorated modifier line break
([decorators/declare_line_break](../tests/fixtures/typescript/typescript_specific/decorators/declare_line_break_svelte_divergence/)).
tsv's annotation is a TS type parse bounded by the type's own end, so the tail is left for the
caller's grammar: `{@const}` reports `Expected token =`, and the block heads report
`Expected '}'`. Canonical accepts these spellings only in a `lang="ts"` component. In a non-TS
component it rejects every block-binding annotation, a plain `x: T` included, with
`expected_token`. tsv accepts a plain annotation there, a separate over-acceptance tracked under
[§TypeScript-mode gating](#typescript-mode-gating-tracked-over-acceptance), and rejects these
tails in both. The `tsv_rejects.txt` fixtures:
[const_annotation_expression_tail](../tests/fixtures/svelte/tags/const/const_annotation_expression_tail_svelte_divergence/)
(an `as` chain in `{@const}`),
[typed_value_expression_tail](../tests/fixtures/svelte/blocks/await/typed_value_expression_tail_svelte_divergence/)
(a `satisfies` chain in `{:then}`),
[typed_value_operator_tail](../tests/fixtures/svelte/blocks/await/typed_value_operator_tail_svelte_divergence/)
(a type-less operator tail in the `then` shorthand),
[context_annotation_key_swallow](../tests/fixtures/svelte/blocks/each/context_annotation_key_swallow_svelte_divergence/)
(the swallowed `{#each}` key). **Upstream candidate**: Svelte — `read_type_annotation` should
read a type (acorn-typescript's type parser), not the tail of a synthetic `_ as` expression.

**A strict-mode-reserved word as a name** ([strict_reserved_name](../tests/fixtures/typescript/declarations/variable/strict_reserved_name_svelte_divergence/); the load-bearing parens that follow from it are [statement_head_paren](../tests/fixtures/typescript/statements/expression/statement_head_paren_svelte_divergence/)) — `implements`, `interface`, `let`, `package`, `private`, `protected`, `public`, `static`, `yield` are barred as names by a *single* bullet of ecma262 §sec-identifiers-static-semantics-early-errors, a Static Semantics early error tsv defers. So tsv parses all nine as names in every position — `var let = 1`, `function f(yield) {}`, `class implements {}`, `function f(private) {}`, `enum yield {}`, `private: for (;;) break private;`, `type T = X extends Y ? infer let : never` — as tsc's parser and prettier do, while acorn enforces the early error and rejects. Most of the list was always accepted, because tsv's lexer leaves those words as plain `Identifier`s; the holes were `let`/`yield` (keyword-lexed) and `implements`/`private`/`protected`/`public` (swallowed by a competing syntactic role), and both are artifacts of tokenization and lookahead rather than rules. An escaped spelling of a keyword-lexed word (`yi\u0065ld`) takes the same channels as its plain spelling: a name where the plain word is one, refused where the parse reads the keyword (the escaped-keyword entry above); an escaped `l\u0065t` is always the name. In a Svelte expression tag a leading `let` keeps one pair, since a tag that opens on the word is a declaration tag (`{let a = 1}`) — [let_reference_expression_tag](../tests/fixtures/svelte/expressions/let_reference_expression_tag_svelte_prettier_divergence/).

The competing roles are resolved with tsc's own one-token lookaheads, so the word's real role still wins where it should. After `class`, `implements` opens a heritage clause iff an identifier-or-keyword follows (tsc's `isImplementsClause`), so `class implements {}` names the class while `export default class implements I {}` stays an anonymous class with heritage. In a parameter list, an accessibility keyword is a modifier iff a binding follows it on the same line (tsc's `canFollowModifier`) — the rule `readonly`/`override` already used — so `class C { constructor(private x) {} }` is a parameter property and `function f(private) {}` is a parameter *named* `private`. tsv deliberately does **not** copy tsc's error *recovery*: `class implements extends B {}` leaves the declaration nameless and stays rejected, which is also prettier's verdict.

`let` and `yield` in detail: Neither word is excluded by a *production*: `let` is not a `ReservedWord` at all, and `BindingIdentifier[Yield, Await] : Identifier | `yield` | `await`` admits `yield` unconditionally — ecma262 §sec-identifiers writes the `[Yield]`/`[Await]` bars as early errors rather than production guards, with a note explaining why (so ASI cannot split `let ⏎ await 0;`). What remains is the strict-mode bullet of §sec-identifiers-static-semantics-early-errors, which tsv defers — the *same* bullet, and the same deferral, that makes the other seven words binding names, those being words tsv's lexer never keyword-izes. Widening is what makes the nine consistent.

**Three channels, and the spec draws the lines, not tsv.** Whether a context bar is deferrable turns on how ecma262 wrote it:

| channel | production | `yield` in a generator / `await` in an async fn |
| --- | --- | --- |
| `BindingIdentifier` | `Identifier \| yield \| await` — no guard | **admitted**, early error deferred |
| `IdentifierReference` | `Identifier \| [~Yield] yield \| [~Await] await` | **barred** by the guard |
| `LabelIdentifier` | identical to `IdentifierReference` | **barred** by the guard |

So `function* g() { var yield = 1; }` and `async function h() { var await = 1; }` (Script goal) parse, while `{ yield }`, `yield: ;`, `{ await }` and `await: ;` reject inside those same functions. A guard is not a deferrable early error: in a `[+Yield]` / `[+Await]` context the word is the **operator**, so the name reading is unreachable rather than merely invalid. tsv reads the two reference-shaped heads it checks before committing — a heritage element's `TypeName` and an import-equals module reference — through the guarded predicate for that reason, which is where tsc lands too by parsing heritage with its *expression* parser (`function* g() { interface A extends yield {} }` is TS1109). A plain type annotation reaches no expression parser in either implementation and is unaffected (`function* g() { let x: yield; }` parses).

One case shares the verdict but not the rule: `function* g() { var f = yield => 1; }` rejects, yet an arrow parameter is `ArrowParameters : BindingIdentifier[?Yield]`, which carries **no** guard — grammatically that *is* an arrow, killed by the very early error tsv defers in `var yield = 1`. What rejects it is commit order: at an expression start in a generator, `yield` commits to a `YieldExpression` before the arrow reading is reachable. acorn, tsc and prettier all commit the same way.

**`await` carries a second, independent bar** — the **goal** bullet (a Syntax Error as a name when the goal is `Module`) — and tsv enforces that one in every channel, which is what makes `Goal::Script` observable at all. It is orthogonal to the `[Await]` parameter above: `var await = 1` rejects at Module goal and parses at Script goal, in or out of an async function.

**`let` and `yield` as `IdentifierReference`s.** Both are ordinary references, so `let;`, `x = let`, `let.x = 1`, `typeof let`, `let++`, `new let()`, and `yield()`, `yield++`, `new yield()`, `class C extends yield {}` all parse, as tsc and prettier parse them. For `yield` this is a *shape* fix as much as an acceptance one: an unconditional yield-expression reading accepted most of these already but built a `YieldExpression` for them, so `yield.foo` emitted a `MemberExpression` over a node the enclosing non-generator function cannot legally contain. Both now emit a plain `Identifier`.

What separates `let`'s two readings is a lookahead, not a rule: `let` heads a declaration exactly when a binding name, `{` or `[` follows (acorn's `isLet`). The one grammatical bar is `ExpressionStatement`'s `[lookahead ∉ { …, `let` `[` }]`, so `let [` can never begin an expression statement — `let[0] = 1` stays a syntax error (a declaration with an invalid array binding pattern, tsc TS1181) even though `let.x = 1` parses.

The same lookahead settles the two positions where the `let` is not statement-initial:

- a **for-head** carries that same restriction on its init, and `[lookahead ≠ `let` `[`]` on the for-in form, so `for (let in o)`, `for (let; ;)`, `for (let = 3; ;)` and `for (let.x in o)` are expression heads — pinned by [script_goal/let_reference_for_head](../tests/fixtures/typescript/script_goal/let_reference_for_head_prettier_divergence/). The for-of form's own `[lookahead ∉ { `let` }]` is wider and keeps `for (let of x)`, `for (let.x of y)` and `for (let[0] of a)` rejected — only `for ((let) … of x)` says those
- a **single-statement position** — a labelled item, an `if` arm, a loop or `with` body — takes a `Statement`, which a `LexicalDeclaration` is not, so the reference is the only reading and ASI closes it: `L: let ⏎ x = 1;` is `L: let;` then `x = 1;` — pinned by [script_goal/let_reference_statement_position](../tests/fixtures/typescript/script_goal/let_reference_statement_position_prettier_divergence/). `let [` survives the expression bar there and so has no reading at all, which is why `if (a) let [a] = b;` rejects

tsc reads both positions the other way, committing `let` to a declaration on the keyword alone, which is why prettier — whose `typescript` parser is tsc's — is no formatting oracle for either; both fixtures carry that divergence. acorn agrees with tsv on every form at `sourceType: 'script'` but one spelling: a following identifier written with a unicode escape (`L: let ⏎ \u0061 = 1;`) — acorn's `isLet` reads a declaration on the bare `\` before it consults the position, so it rejects, where tsv reads the reference and lets ASI close it exactly as for the unescaped twin (unpinned: the spelling appears in no corpus, and at `'module'` it is subsumed by the strict-mode deferral described above). At `'module'` acorn rejects the reference outright, enforcing the strict early error it enforces for `let = 1`.

There is no fixture for the strict-reserved words themselves, because acorn rejects every case and no `expected.json` oracle is producible; the shapes are pinned by [`tests/strict_reserved_word_as_name.rs`](../tests/strict_reserved_word_as_name.rs), several of whose assertions check a **node type** rather than an accept, since an over-permissive parser can take a widened word and still build the wrong node for it.

Binding-pattern **elements** follow from the reference widening rather than needing their own rule: tsv parses a binding pattern by running the expression parser and converting (`parse_destructured_binding` → `refine_assignable`), so an element head asks the `IdentifierReference` channel. Widening that channel closed a declaration (`var [let] = a`, `var {a: let} = o`), a parameter (`function f([let]) {}`) and a `catch` binding (`try {} catch ([let]) {}`) in one move; object shorthand always worked, having its own keyword arm. A `void` element still rejects — a production bar, not a deferred early error.

**A contextual keyword as a label or an `infer` name** — the two channels the same work reached, and here acorn agrees, so they are ordinary fixtures. A `LabelIdentifier` and an `infer` type-parameter name are both plain names, and a `TokenKind::Identifier` test there sees only the words the lexer never keyword-izes — it would reject `async: for (;;) break async;`, `string: while (0) continue string;` and `type A<T> = T extends Array<infer string> ? string : never` while `foo:` / `infer U` work. Both use the shared name channel, so a label can be declared *and* referenced with any of these words. Pinned by [labeled/contextual_keyword_name](../tests/fixtures/typescript/statements/labeled/contextual_keyword_name/) and [infer/contextual_keyword_name](../tests/fixtures/typescript/types/infer/contextual_keyword_name/). What may be *labelled* is unchanged: `LabelledItem : Statement | FunctionDeclaration`, and the `FunctionDeclaration` arm carries the "It is a Syntax Error if any source text is matched by this production" phrasing — the relaxation is an Annex B extension, normative but optional for a host that is not a web browser, so it is out of tsv's grammar at either goal — so `lbl: function f() {}` and `label: let x = 1` both still reject.

**Reserved word in a heritage clause** — the one entry here where tsv is *stricter* than acorn, and the one place all three oracles disagree in three different directions. A heritage element is a type **reference** (`TypeReference: TypeName`, `TypeName: IdentifierReference | NamespaceName . IdentifierReference`), so a reserved word can never head one. tsv follows that grammar, which is exactly prettier's line — its error states the rule outright ("Interface declaration can only extend an identifier/qualified name with optional type arguments") and tsv matches prettier on every element form tested:

| heritage element | tsc parser | acorn | prettier | tsv |
| --- | --- | --- | --- | --- |
| `A` `number` `string` `any` `undefined` `A.B` `A<T>` | accept | accept | accept | **accept** |
| `void` | **TS1109** | accept | reject | **reject** |
| `null` `true` `this` | accept | accept | **reject** | **reject** |
| `super` | **TS1034** | **accept** | reject | **reject** |
| `1` `'s'` `(A)` `typeof A` `[A]` `A[]` `{a: 1}` | mostly accept | reject | reject | **reject** |

The other two are lenient for structural reasons, not by decision: acorn reads the heritage name as a bare `IdentifierName`, so every reserved word slips through, while tsc parses heritage with its *expression* parser and defers primitive-ness to the checker — which is why literals and parenthesized expressions get in, and why `void` and `super` (not left-hand-side expressions either) are the two it still rejects. Per the oracle note above, "tsc's parser accepts" means only *not a grammar error*. Rejection pinned by [heritage_reserved_keyword](../tests/fixtures/typescript/types/interfaces/heritage_reserved_keyword_svelte_divergence/); the **contextual** type keywords are ordinary identifiers and are accepted, pinned by [heritage_type_keyword](../tests/fixtures/typescript/types/interfaces/heritage_type_keyword/). Same reserved-vs-contextual line as the qualified-name **head** below; the qualified **tail** after a `.` is the opposite case (a full `IdentifierName`, reserved words admitted — [reserved_keyword_qualified_tail](../tests/fixtures/typescript/types/reserved_keyword_qualified_tail/)).

The rule is `ReservedWord`-shaped, not keyword-shaped, so `let` and `yield` land on the accepting side with the contextual type keywords, barred only by the strict-mode early error tsv defers — pinned by [heritage_let](../tests/fixtures/typescript/types/interfaces/heritage_let/) and [heritage_yield](../tests/fixtures/typescript/types/interfaces/heritage_yield/), and consistent with tsv reading both as ordinary type names in every other type position (`let x: let`, `type T = yield.Foo`, `typeof let`).

The head is an `IdentifierReference` in the full sense, though, so it takes the `[~Yield]` / `[~Await]` **production guards** with it: `function* g() { interface A extends yield {} }` and `async function h() { interface A extends await {} }` reject, exactly as tsc rejects them (TS1109 — it reaches the same place by parsing heritage with its *expression* parser, where both words are the operator). A plain type annotation reaches no expression parser in either implementation and is unaffected (`function* g() { let x: yield; }` parses). `await` carries the extra **goal** bullet on top, which tsv enforces rather than defers, so `interface A extends await {}` rejects at `Goal::Module` and is accepted at `Goal::Script` like the other two. Prettier accepts `await` under both goals — the one spot where its heritage line is looser than the rule its own error message states, and the one spot tsv declines to follow it.

**`using` keyword-name comments**: tsv **accepts** a comment between `using` and the binding name (`using /* c */ x = fn()`) and round-trips it, which is correct — per ecma262 §sec-comments a comment "behave[s] like white space and [is] discarded", so any two tokens may be separated by one. A comment *containing a line terminator* is the exception the same clause names: it counts as a `LineTerminator`, which the `[no LineTerminator here]` in `await [no LT] using` and `using [no LT] BindingIdentifier` then demotes — so `await /* c⏎ */ using x = fn()` correctly fails to read as a declaration. acorn's verdict is not comparable here: it rejects `using` / `await using` outright (see the list above), so it never reaches the comment question.

**`using` line-break demotion, and where it lands**: the same two `[no LineTerminator here]` restrictions have opposite *consequences* by position. In a **statement** the demotion is graceful — ASI splits `using⏎x = 1` into two statements (an expression statement and an assignment), and likewise `await using⏎x = 1` — but a **for head** has no ASI, so the demoted `using` / `await using` expression leaves a head no `of` can continue and the whole file is a syntax error. Both are pinned by [line_break_demotion](../tests/fixtures/typescript/typescript_specific/using/line_break_demotion/): the statement forms as the fixture's `unformatted_line_break` variant (prettier restores the `;`, so the trigger cannot live in `input.*`), the head forms as `input_invalid_*` files covering each gap under a raw break and under a comment-borne one, beside one more for the statement `await⏎using x = 1` (the gap tsc reads differently, below).

**tsc is the outlier at the `await`→`using` gap, and tsv does not follow it.** tsc enforces the second restriction only (`nextTokenIsUsingKeywordThenBindingIdentifierOrStartOfObjectDestructuringOnSameLine` checks `hasPrecedingLineBreak` before the *binding* and never before `using`), so it — and prettier's `typescript` parser with it — reads `await⏎using x = 1` and `for await (await⏎using x of items)` as declarations. Babel (`babel-ts`) and oxc reject both, matching the grammar the cover production `await [no LT] using` exists to disambiguate; tsv rejects too. This is a **slip, not a choice**: the same predicate spells the restriction for one gap and drops it for the other. It is the one place in the `using` family where tsv is deliberately stricter than tsc.

**Cast as the left operand of `**`**: acorn-typescript rejects `x as number ** 2` / `x satisfies number ** 2` (`Unexpected token` at the `**`). tsc accepts both — it parses the cast as the `**` left operand, and its "unary expression is not allowed in the left-hand side of an exponentiation expression" grammar error (TS17006) fires only for a *prefix-unary* operand (`-2 ** 3`), not for a cast. Prettier agrees, printing `(x as number) ** 2`, and tsv matches. **Upstream candidate**: acorn-typescript exponentiation after `as`/`satisfies`.

**A bare angle-bracket assertion as the left operand of `**`** is the opposite split, and tsv **rejects** it (a `tsv_rejects.txt` over-rejection against acorn). tsc parses `<T>x ** 2` as `(<T>x) ** 2` and rejects it in the parser — `A type assertion expression is not allowed in the left-hand side of an exponentiation expression.`, the assertion twin of TS17006 — so prettier throws on it. acorn-typescript accepts it as a DIFFERENT tree, `<T>(x ** 2)`: its assertion operand is a `parseMaybeUnary`, which consumes the `**`. The error is one tsc's parser diagnoses — grammar under [conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line) — and the two parsers that read the construct do not agree on its tree, so tsv rejects at the same seam as the bare unary rather than build either one. Both parenthesized spellings parse alike everywhere, and the printer keeps `(<T>x) ** 2`'s pair ([conformance_prettier_ts.md §TypeScript](./conformance_prettier_ts.md#typescript)) — [exponentiation_type_assertion_bare](../tests/fixtures/typescript/expressions/exponentiation_type_assertion_bare_svelte_divergence/).

The cast operand's rejection (`x as number ** 2`) is the one case here that **cannot be pinned**. The `{"error": "failed to parse"}` sentinel (the `expected_svelte.json` an acorn-rejected, tsv-accepted fixture carries) attaches to `input.*`, and an `input.*` must be a formatting fixed point (F1) — `x as number ** 2` is not one, since both formatters normalize it to `(x as number) ** 2`. The source form can therefore only live in an `unformatted_*` variant, and the validator runs the canonical parser over `input.*` and `input_invalid_*` only, never over variants. So [as_satisfies_exponentiation](../tests/fixtures/typescript/expressions/as_satisfies_exponentiation/) is a *regular* fixture: it pins the parse shape and the paren insertion (both operand sides — a cast on the right needs parens too, since `as` otherwise binds looser and takes the whole exponentiation), and its `unformatted_no_parens` variant carries the source form. That variant formats at all only because prettier-plugin-svelte re-parses `<script>` content with prettier's own TypeScript parser rather than with Svelte's — Svelte's parser sees the fixture's parenthesized `input.svelte` and is happy.

**Brand check with no binding class**: `#x in y` is the sole production in which a private name stands as an operand rather than as part of a member access or a declaration (`RelationalExpression : PrivateIdentifier in ShiftExpression`), and it is in the grammar unconditionally. ⚠️ What confines it is **binding, not containment**, and it is not a local question: `AllPrivateIdentifiersValid` is threaded from the *Script*/*Module* early error down the whole tree carrying a list of names, extended at each `ClassBody` by that body's `PrivateBoundIdentifiers`, and the `in` case returns false unless the list already holds the name — so `class C { m(y) { return #nope in y } }` is a syntax error too, and the Script rule even carries a direct-eval carve-out that re-runs it against the *caller's* private environment. It is a **Static Semantics: Early Errors** rule (on *Script* and *Module*), not a production, so tsv defers it (see [§Strictness](../CLAUDE.md#strictness-module-strict-script-by-directive)) — and no reading of it is answerable from the production's own context in any case. The oracles split on the same line: **tsc's parser accepts** (TS18016 comes from `checkGrammarPrivateIdentifierExpression` in `checker.ts`, the checker's grammar pass — ⚠️ the same code *also* has a `parser.ts` raise site for a private name where an ordinary identifier was expected, so the code alone says nothing about which pass rejected) and **prettier formats it** byte-identically to tsv, reaching a `<script>` through its own TypeScript parser; **acorn rejects** both forms, tracking the binding rule in the parser (`Unexpected token` with no class in sight, `Private field '#x' must be declared in an enclosing class` inside one). tsv follows tsc — [private_brand_check_unbound](../tests/fixtures/typescript/expressions/private_brand_check_unbound_svelte_divergence/). ⚠️ The **claim is wider than the fixture**: the acceptance belongs to the expression parser, so it is reachable from every expression position, template ones included — `<div {...#x in y}></div>` and a sequence's `{/* c */ #x in y}`. Both are fixed points, so both are pinned, from the canonical side alone: prettier reaches the *template* through Svelte's parser and rejects them, so there is no formatter to check a format claim against and each is an `expected_ours.json` + parse-failure `expected_svelte.json` + `prettier_rejects.txt` fixture — [brand_check_unbound](../tests/fixtures/svelte/expressions/brand_check_unbound_svelte_prettier_divergence/). Not to be confused with a `{#…}` **marker**: in RCDATA content or an attribute value that is a block written where only a sequence belongs, and tsv rejects it with Svelte's own wording — at the separated spelling too, which is why `{ #x in y}` is a placement error rather than a third over-acceptance (see [checklist_svelte.md §Expression Tags](./checklist_svelte.md#expression-tags)). A comment lead is not a marker: `{/* c */ #x in y}` leaves the interior an expression, which is the surviving case above.

**Async generic arrow param decorator**: a parameter decorator is invalid on an arrow function in every form, and prettier rejects all four spellings — `(@dec a) => a`, `<T>(@dec a) => a`, `async (@dec a) => a`, `async <T>(@dec a) => a`. tsv rejects all four too, uniformly. ⚠️ **tsc's parser is not what draws that line**: it raises a *parse* diagnostic only on the two non-generic forms (TS1109 `Expression expected.`) and accepts both generic forms outright — `parseDiagnostics` and the syntactic pass are empty on each. The familiar `Decorators are not valid here` is **TS1206, a semantic diagnostic** from the checker's grammar pass, which is why prettier (which runs those checks) surfaces it where tsc's parser does not; a TS1xxx code is not by itself evidence of a parser rejection. So tsv's uniform rejection does not rest on tsc's parser, whose split between the generic and non-generic forms is an artifact of its arrow lookahead; on the generic forms tsc raises TS1206 from its checker, which the reject-vs-defer line ([conformance_tsc.md](./conformance_tsc.md#the-reject-vs-defer-line)) normally defers. tsv rejects them anyway: the generic spellings are a **sanctioned over-rejection**, so every arrow form draws one line rather than following the lookahead's split. What needs a fixture is acorn's split: it rejects three forms (`Leading decorators must be attached to a class declaration` on the non-generic ones, `Unexpected token` on the plain generic one) and accepts `async <T>(@dec a) => a` alone, because that form takes a separate path through its arrow parsing where the decorator check every other arrow form applies is never reached. Because the canonical parser accepts, this is pinned from the other side, by a `tsv_rejects.txt` fixture: [async_generic/param_decorator](../tests/fixtures/typescript/expressions/arrow/async_generic/param_decorator_svelte_divergence/); the drop-in rejections it contrasts with are the `input_invalid_*` cases in [decorators/parameter_arrow](../tests/fixtures/typescript/typescript_specific/decorators/parameter_arrow/). **Upstream candidate**: acorn-typescript — the async-generic arrow path should reject a parameter decorator like every other arrow form does.

**Import-phase proposals (forward-looking).** tsv accepts the TC39
import-phase syntax — `import defer * as ns from '…'` / `import source x from '…'`
and the dynamic `import.defer(…)` / `import.source(…)` — and emits a `phase` field
(`'defer'` / `'source'`) on the `ImportDeclaration` / `ImportExpression` wire node
(declared in `crates/tsv_wasm/types/tsv_ast.d.ts`). The syntax is not yet in the finished ECMAScript standard, and acorn-typescript
rejects it; the fixtures that pin it, and which oracle each still has (prettier keeps
`import defer`'s phase and throws on `import source`), are under
[§Import-phase proposals](#import-phase-proposals). The emitted `phase`
shape mirrors the TC39 proposals' AST; because there is no oracle, it is a deliberate
extension rather than a drop-in guarantee, and **if acorn-typescript later implements
import-phase with a different shape, tsv should re-align to it**. Emitted from
`crates/tsv_ts/src/ast/convert/write/statements.rs` (declaration) and
`crates/tsv_ts/src/ast/convert/write/expressions.rs` (expression).

**Decorated class modifier line break**: a class modifier keyword carries a `[no LineTerminator here]` restriction, so `declare` / `abstract` bind to the `class` head only on the same line. Undecorated, all three parsers agree that `declare⏎class A {}` is two statements. Behind a **decorator** the input has no valid reading — the decorator is left with no declaration to attach to, and tsc raises **TS1146 "Declaration expected"**. tsv rejects with it. acorn-typescript accepts, building a degenerate tree: an `ExpressionStatement` for the bare modifier plus a `ClassDeclaration` whose span runs *back over* that statement to the decorator, so two siblings overlap. Matching a self-overlapping tree is worse than rejecting. Pinned by the `tsv_rejects.txt` fixture [decorators/declare_line_break](../tests/fixtures/typescript/typescript_specific/decorators/declare_line_break_svelte_divergence/) (`@d⏎declare⏎class A {}`; `@d abstract⏎class B {}` is the same shape); the forms where acorn agrees there is no parse are ordinary `input_invalid_*` files in [decorators/declare](../tests/fixtures/typescript/typescript_specific/decorators/declare/). **Upstream candidate**: acorn-typescript — `canHaveLeadingDecorator`'s `isDeclareClass` / `isAbstractClass` lookaheads skip line terminators, admitting a decorator in front of a modifier that then fails to bind.

**Class-member `static` across a line break**: the same `[no LineTerminator here]` question one position over, and here acorn-typescript errs the *other* way — it imposes a restriction the grammar does not have. ecma262's `ClassElement` productions for a static member (`` `static` MethodDefinition `` and `` `static` FieldDefinition `;` ``, sec-class-definitions) carry no `[no LineTerminator here]`, unlike the `AsyncMethod` beside them (`` `async` [no LineTerminator here] ClassElementName ``), so `class C { static⏎c = 3 }` is the **static field `c`** — one member. **tsc agrees** (one member carrying `StaticKeyword`, empty `parseDiagnostics`) and gives `static` its own arm in `nextTokenCanFollowModifier` for exactly that reason, skipping the `nextTokenIsOnSameLineAndCanFollowModifier` its contextual-modifier siblings take — the `get`/`set` arm beside it is exempt the same way. **prettier agrees** through all three parsers its own `js/classes/multiple-static.js` test lists, whose single snapshot prints the four-line `static static static a() {}` body as `static static;` + `static a() {}`, byte-for-byte tsv's output. **plain acorn agrees too** — it is acorn-*typescript* that regresses it, by folding `static` into the `tsParseModifiers` loop it wrote for the TypeScript modifiers (its own comment: "modifiers not handled by @babel/parser itself. And `static`") and applying that loop's uniform `tsTokenCanFollowModifier` → `!hasPrecedingLineBreak()` guard to it, so it ASI-splits into two members. `static` is the **sole** disagreement in the family: over `readonly`, the three accessibility keywords, `declare`, `override`, `abstract`, `accessor` and `async`, tsv, tsc and acorn all demote across the break. tsv follows the spec, tsc and prettier, so the modifier is deliberately not line-break-guarded in `parse_class_member` where its siblings are. A comment that holds the break (`static // c⏎x = 1`) makes it a fixed point, pinned as an input by [member_modifier_order_comment](../tests/fixtures/typescript/declarations/class/member_modifier_order_comment_svelte_prettier_divergence/); the bare break is nobody's, so it rides the same split as the `export default abstract⏎class` entry above: the formatting claim is the `unformatted_asi` variant of [class/modifier_line_break](../tests/fixtures/typescript/declarations/class/modifier_line_break/), the trees are asserted directly in [class_modifier_line_break.rs](../tests/class_modifier_line_break.rs). **Upstream candidate**: acorn-typescript — `parseClassElement` should keep `static` out of `tsParseModifiers`' allowed list (or exempt it from `tsTokenCanFollowModifier`'s line-break test); plain acorn's own `parseClassElement`, the one it overrides, already reads it right.

**Same-line decorator type arguments**: a decorator's type arguments need no trailing call — `@a.b<number>` is a `TSInstantiationExpression`, and both formatters print it parenthesized on its own line, pinned by [decorators/call_type_arguments](../tests/fixtures/typescript/typescript_specific/decorators/call_type_arguments/). Written on the **same line** as the construct it decorates, the very same expression stops being one: the `>` closing a type-argument list is the relational operator's character, and every parser resolves the two by the follow token — a token that can start an expression, with no line terminator before it, makes the `<` a comparison (acorn's own `tokenCanStartExpression && !hasPrecedingLineBreak` rule). `class` starts an expression, so `@g<number> class A {}` reads as `@g` followed by `<`, and a decorator expression takes no binary operator. **tsc's parser rejects it** — TS1146 `Declaration expected.`, a real `parseDiagnostics` entry — and prettier with it; the same holds for a same-line class member (`class A { @dec<T> m() {} }`) and a same-line parameter decorator. acorn-typescript accepts all three, because its decorator path (`parseMaybeDecoratorArguments`) reads the type arguments directly and never reaches that test — the same shape as its missing line-break guard on a tuple element's `?` below. tsv applies the test uniformly, so it rejects with tsc and prettier and diverges from acorn; pinned by the `tsv_rejects.txt` fixture [decorators/call_type_arguments_same_line](../tests/fixtures/typescript/typescript_specific/decorators/call_type_arguments_same_line_svelte_divergence/). **Upstream candidate**: acorn-typescript — `parseMaybeDecoratorArguments` should apply the follow-token / line-break test its other type-argument callers do.

**Type assertion vs. generic arrow**: at a `<` in expression position,
acorn-typescript tries the generic-arrow reading first, and its Babel-ported
"abort on a parenthesized arrow" check is dead code (acorn never sets
`extra.parenthesized`), so `<T>` followed by *any* arrow parses as the arrow's
type parameters. TypeScript (and Babel) instead read a type assertion in
JSX-free `.ts`. tsv follows TypeScript, in three forms: `<any>(() => {})` is a
`TSTypeAssertion` over the parenthesized arrow
([type_assertion_paren_arrow](../tests/fixtures/typescript/expressions/type_assertion_paren_arrow_svelte_divergence/);
also corpus-enforced via the `type_assertion_paren_arrow` matcher — the
divergent reading shows up in real code, e.g. prettier's own test corpus);
`<T>x => x` and `<T,>(() => {})` are parse errors tsv rejects while acorn
accepts — a rejection can't be an `input_invalid_*` fixture when the canonical
parser accepts, so each is a `tsv_rejects.txt` fixture pinning both halves:
[type_assertion_arrow/operand](../tests/fixtures/typescript/expressions/type_assertion_arrow/operand_svelte_divergence/)
and
[type_assertion_arrow/type_params](../tests/fixtures/typescript/expressions/type_assertion_arrow/type_params_svelte_divergence/).
The ordinary generic-arrow forms (`<T>(x: T) => x`) and assertion forms whose
type can't parse as type parameters (`<any[]>(() => {})`) agree in both parsers
(standalone-TS accept boundaries pinned by `tests/type_assertion_arrow.rs`).
**Upstream candidate**: @sveltejs/acorn-typescript — the dead
`extra.parenthesized` abort in `parseMaybeAssign`'s arrow `tryParse`.

**Member access on a parenthesized decorator expression** (`@(f()).g a;`):
acorn-typescript only accepts a call after a parenthesized decorator
expression — member access is a parse error. tsc parses it (decorators accept
a full LeftHandSideExpression, beyond the TC39 grammar's strict
`@ DecoratorParenthesizedExpression` production); babel rejects it like
acorn. tsv follows tsc. No fixture: the form is not format-stable — both tsv
and prettier-typescript normalize `@(f()).g` to `@(f().g)`, which every
parser accepts (see the
[paren_member](../tests/fixtures/typescript/typescript_specific/decorators/paren_member/)
normalization fixture) — so the parse gap only surfaces on unformatted
source, where the corpus parse comparison skips it as a canonical parse
failure.

**Decorator private-name member chains** (`@C.#p`): the TC39 decorators
grammar includes `DecoratorMemberExpression . PrivateIdentifier`, and test262
grades it (`decorator-member-expr-private-identifier.js`, including escaped
and keyword-named forms like `#\u{6F}` and `#await`). acorn-typescript
rejects the bare form (`Unexpected token`); tsv parses it per the grammar, as
does prettier's typescript parser. The bare form is not format-stable — a
private name in the chain fails prettier's `isDecoratorMemberExpression`
check, so both tsv and prettier normalize `@C.#p` to the parenthesized
`@(C.#p)`, which every parser accepts — so the divergence only surfaces on
unformatted source. The
[private_member](../tests/fixtures/typescript/typescript_specific/decorators/private_member/)
normalization fixture pins the acceptance via its `unformatted_no_parens`
variant; a bare private-name head (`@#p`) is not in the grammar and stays
rejected. **Upstream candidate**: acorn-typescript decorator
`PrivateIdentifier` member step.

**Anonymous class-expression `id` for implements-first heritage**
(`class implements I {}`): acorn-typescript omits the `id` key entirely from an
anonymous class *expression* whose first heritage clause is `implements` with no
name, type parameters, or `extends` — yet emits `id: null` for every other
anonymous class (`class {}`, `class extends B {}`, `class<T> implements I {}`).
ESTree specifies `id: Identifier | null` (always present), so tsv emits
`id: null` consistently across all anonymous classes. Harmless metadata only —
the `id` key is the sole difference, `ast_diff` confirms semantic equivalence,
and formatting is unaffected. Fixture:
[expression_implements](../tests/fixtures/typescript/declarations/class/expression_implements_svelte_divergence/).
**Upstream candidate**: acorn-typescript class-expression `id` omission.

**Dynamic-import trailing comma** (`import('x',)`, `import('x', opts,)`): the
ECMAScript `ImportCall` grammar permits an optional trailing comma after the
source and after the options argument
([ecma262 §16.2.4.1](https://tc39.es/ecma262/#prod-ImportCall)).
acorn-typescript rejects it (`Unexpected token`); tsv accepts it per spec
(prettier/babel and oxc accept it too). The comma is not format-stable — both
tsv and prettier strip it (`trailingComma: 'none'`) — so it surfaces only on
unformatted source; the
[import_trailing_comma](../tests/fixtures/typescript/expressions/calls/import_trailing_comma/)
normalization fixture pins the acceptance via an `unformatted_*` variant.
Conversely, acorn-typescript *over-accepts* three or more arguments
(`import('x', a, b)`), which the grammar forbids — tsv rejects them, staying
spec-faithful in both directions. **Upstream candidate**: acorn-typescript
`ImportCall` argument handling.

**Legacy import-assertions `assert` clause (rejected)**: the abandoned Stage-3
predecessor of import attributes spelled the clause
`import x from 'm' assert { type: 'json' }`. It never merged into ecma262 —
the final grammar is `WithClause : with { … }`
([ecma262 §16.2.2](https://tc39.es/ecma262/#prod-WithClause)) — and engines
have since removed it. acorn-typescript still accepts it; tsv rejects it
(`Expected ';'`), parsing only the spec's `with` form. This is deliberate
spec-over-acorn strictness in the reverse direction of most entries here (tsv
stricter, not broader). A tsv-rejects/acorn-accepts input can't be an
`input_invalid_*` fixture (which requires both parsers to reject), so it is
pinned by the
[legacy_import_assert](../tests/fixtures/typescript/modules/imports/legacy_import_assert_svelte_divergence/)
`tsv_rejects.txt` fixture and the parse-parity gate's sanctioned list
(`benches/js/diagnostics/skip_triage.ts`).

**Reserved-keyword qualified type head (`void.X` / `null.X`, rejected)**: a type
keyword immediately followed by `.` is the HEAD of a qualified type name
(`string.X` → `TSTypeReference` over a `TSQualifiedName`). acorn-typescript's
`tsParseNonArrayType` accepts this for every keyword-type name *plus* the
reserved `void`/`null`, so `void.X` / `null.X` parse as a `TSQualifiedName`.
tsc and prettier reject them — `void`/`null` are reserved operators, not
entity-name heads — so tsv qualifies only the *contextual* type keywords
(`string`/`number`/`any`/`undefined`/…, matching tsc + prettier) and rejects the
reserved heads (`Expected ';'`). `true`/`false` are literal types on both sides,
so `true.X` rejects everywhere (the
[type_keyword_qualified_head](../tests/fixtures/typescript/types/type_keyword_qualified_head/)
fixture pins the accept direction, and its `input_invalid_true_qualified_head`
pins the both-reject `true.X`). This is deliberate tsc-over-acorn strictness, the
same reverse direction as the legacy import-assertions entry above. The
reserved-head rejection can't be an `input_invalid_*` fixture (acorn accepts it),
so it is pinned by the
[reserved_keyword_qualified_head](../tests/fixtures/typescript/types/reserved_keyword_qualified_head_svelte_divergence/)
`tsv_rejects.txt` fixture. **Upstream candidate**: acorn-typescript
`tsParseNonArrayType` — `void`/`null` accepted as qualified-name heads.

**Type-reference type arguments after a line break (`B` ⏎ `<T>`, rejected)**: a
type-argument list binds to the preceding type reference only when no line
terminator intervenes — TypeScript's `parseTypeArgumentsOfTypeReference` is
guarded by `!scanner.hasPrecedingLineBreak()`. So `B` ⏎ `<T>` is the type `B`
followed by a separate `<T>`, not `B<T>`. tsv applies the same guard it already
uses at the sibling type-argument sites (`typeof X` ⏎ `<T>`, `extends B` ⏎ `<T>`,
postfix `B` ⏎ `[]`). In a **type-member** list both parsers agree: the line break
splits `a: B` ⏎ `<T>(): C` into a property member and a call-signature member (and
`a: B` ⏎ `<T>;`, a bare type-argument list with no `(`, rejects in both) — pinned
as the ordinary fixture
[type_members/type_args_line_break](../tests/fixtures/typescript/types/type_members/type_args_line_break/).
In a **non-member** position (`let a: B` ⏎ `<T>;`, `type Y = B` ⏎ `<T>;`) tsc and
prettier reject, but acorn-typescript *recovers* — it parses the type as `B` and
treats the leftover `<T>;` as a floating `TSTypeParameterDeclaration`
expression-statement. tsv rejects (`Expected expression, found ';'`), matching
tsc/prettier and diverging from acorn's recovery. Since acorn accepts, that half
can't be an `input_invalid_*` fixture, so it is pinned by the
[type_args/line_break](../tests/fixtures/typescript/types/type_args/line_break_svelte_divergence/)
`tsv_rejects.txt` fixture. A **`TSImportType`'s qualifier** is one more site the
same guard covers (`import('./a').B` ⏎ `<string>`); pinned by
[type_args/import_type_line_break](../tests/fixtures/typescript/types/type_args/import_type_line_break_svelte_divergence/).
The **expression** type-argument sites carry no such rule and stay accepted
(`f` ⏎ `<T>()`, `new C` ⏎ `<T>()`, and a heritage `extends B` ⏎ `<T>`, which tsc
reads through `parseExpressionWithTypeArguments`). This is deliberate
tsc-over-acorn strictness, the same reverse direction as the
reserved-keyword-qualified-head and arrow-as-operand entries. **Upstream
candidate**: acorn-typescript — `tsParseTypeReference` and `tsParseImportType`
consume type arguments across a line break (no `hasPrecedingLineBreak` guard).

**A `<<` after a `typeof` query (`a as typeof b << c`, a shift)**: tsc reads a type
query's arguments with `tryParseTypeArguments`, which takes a lone `<` and never re-scans
a `<<` — only a type reference's list does (`parseTypeArgumentsOfTypeReference`'s
`reScanLessThanToken`) — so after a query the `<<` is the shift operator, and
`a as typeof b << c` (also `satisfies`, `typeof b.c`) is `(a as typeof b) << c`, which
prettier prints. acorn-typescript splits the token in both positions and rejects the text.
tsv decides the `<<` where it stands: acorn's list is read only where the tail opens a
generic function type — the one type that list can open, and a tail whose shift reading puts
an arrow in an operand position, which no parser accepts — so no text reads both ways, acorn's
list stands in `typeof f<<T>() => void>` (a text tsc rejects), and every other `<<` after a
query is tsc's shift
([shift_left_typeof_query](../tests/fixtures/typescript/expressions/binary/shift_left_typeof_query_prettier_divergence/)).
The type-reference contrast `a as T << c` stays rejected by all three. Every bare spelling
prints with the assertion's pair, which acorn accepts, so no fixed point carries the
divergence — like the `export default abstract⏎class` entry above it is pinned as a
formatting claim: the bare forms are the
[shift_after_typeof_query](../tests/fixtures/typescript/expressions/binary/shift_after_typeof_query/)
fixture's `unformatted_bare_operand` variant (standalone `.ts`, the variant being one
Svelte's parser rejects), its `input_invalid_*` is the contrast, and
[typeof_query_shift_follow.rs](../tests/typeof_query_shift_follow.rs) asserts the trees.
**Upstream candidate**: acorn-typescript — inside a type it reads `<<` as two `<` tokens,
so `tsParseTypeQuery` opens a list where tsc's `tryParseTypeArguments` does not.

**Line break before a tuple element's `?` (`[T` ⏎ `?]`, rejected)**: the postfix
optional `?` of a tuple element is a `[no LineTerminator here]` position. tsc runs
its whole postfix suffix loop — `?`, `!` and `[` alike — under
`while (!scanner.hasPrecedingLineBreak())` (`parsePostfixTypeOrHigher`), so the
element ends at `T` and the stray `?` fails (`',' expected`); oxc rejects it the
same way. acorn-typescript accepts it: its `tsParseTupleElementType` bare-`eat`s
the `?` while spelling the guard for the array suffix one function below
(`tsParseArrayTypeOrHigher`), and babel — which it ports — has the same asymmetry,
so this is a slip rather than a choice. tsv applies the guard at both, which is
also what makes its own postfix family consistent (it already guards `B` ⏎ `[]`
and the type-argument sites above). Per
[ecma262 §sec-comments](https://tc39.es/ecma262/#sec-comments) a block comment
holding a line terminator *is* one, so the comment-borne authorings `[T // c` ⏎
`?]` and `[T /* c` ⏎ `*/?]` reject on the same rule. The **named**-member marker
is a different grammar position and does take the break (`[a` ⏎ `?: T]` — tsc
reads it through `parseOptionalToken`, outside that loop); tsv accepts it. Since
acorn accepts, the rejection is pinned by the
[tuple_optional_marker_line_break](../tests/fixtures/typescript/types/tuple_optional_marker_line_break_svelte_divergence/)
`tsv_rejects.txt` fixture, with the comment-borne triggers and the two accept
controls in
[tuple_optional_marker_line_break.rs](../tests/tuple_optional_marker_line_break.rs)
(one fixture carries one expected-error substring, and the accept rows have no
divergence to record). This is deliberate tsc-over-acorn strictness, the same
reverse direction as the two entries above. **Upstream candidate**:
acorn-typescript — `tsParseTupleElementType` omits the `hasPrecedingLineBreak`
guard on the optional `?`.

**`asserts` split from the asserted name (`asserts` ⏎ `a`, rejected)**: `asserts`
is a contextual keyword, so it heads a `TSTypePredicate` only when the asserted
name follows on the same line — tsc gates the whole reading on
`lookAhead(nextTokenIsIdentifierOrKeywordOnSameLine)`. Across a break `asserts` is
the ordinary type reference of that name and what follows begins nothing valid:
tsc rejects with TS1434, and prettier with it. acorn-typescript accepts, welding
into the very `TSTypePredicate` it builds for the same-line spelling
(`parameterName: a`, `asserts: true`), so the line terminator vanishes. tsv
follows tsc and rejects (`Expected ';'`). Per
[ecma262 §sec-comments](https://tc39.es/ecma262/#sec-comments) a block comment
holding a line terminator *is* one, so `asserts /*` ⏎ `*/ a` rejects on the same
rule. The `is` clause one position over already carries the guard in tsv
(`a` ⏎ `is T` rejects), and `asserts` with no name at all stays an ordinary type
reference (`declare function fn(): asserts;`). Since acorn accepts, this is pinned
by the
[return_types/asserts_line_break](../tests/fixtures/typescript/typescript_specific/return_types/asserts_line_break_svelte_divergence/)
`tsv_rejects.txt` fixture. **Upstream candidate**: acorn-typescript — the
`asserts` prefix omits the same-line lookahead tsc applies.

**Class property definite `!` after a line break (`a` ⏎ `!: T`, rejected)**: a
definite-assignment `!` binds to the name it follows only when no line terminator
intervenes — tsc's `parsePropertyDeclaration` takes the token under
`!scanner.hasPrecedingLineBreak()`, so the member ends at `a` (ASI) and the stray
`!` can head no class member (TS1068); prettier rejects too. acorn-typescript
accepts, welding into one `PropertyDefinition` with `definite: true`. tsv follows
tsc and rejects (`Expected class member name`) — the guard it already applies to
the **variable** spelling of the same marker, where acorn agrees and the rejection
is an ordinary `input_invalid_*`
([declarations/variable/definite_newline_invalid](../tests/fixtures/typescript/declarations/variable/definite_newline_invalid/)).
Only `!` is restricted: the **optional** `?` in the same syntactic slot takes the
break in every parser (`a` ⏎ `?: T` stays valid), since tsc reads it without the
guard. Since acorn accepts, the class half is pinned by the
[statements/class/property_definite_line_break](../tests/fixtures/typescript/statements/class/property_definite_line_break_svelte_divergence/)
`tsv_rejects.txt` fixture. **Upstream candidate**: acorn-typescript — the class
property path omits the `hasPrecedingLineBreak` guard its variable-declarator
path spells.

**`accessor` on a class method (rejected)**: `accessor` makes a **field** an
auto-accessor (`accessor a = 1`); on a member with a parameter list — a method, a
`get` / `set`, a constructor, bodied or not, in any modifier order (`accessor static
m() {}`, `static accessor m() {}`) — tsc's checker reports **TS1275** ("'accessor'
modifier can only appear on a property declaration") and prettier rejects with the
same message. acorn-typescript accepts, keeping `"accessor": true` on the
`MethodDefinition` (and on a `TSIndexSignature`, where prettier reports "'accessor'
modifier cannot appear on an index signature"). tsv's wire has no `accessor` key on
either node, and rather than widen both for input tsc and prettier both refuse, tsv
rejects with their text — a deliberate exception to deferring a checker-only error
([conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line)).
A member with no parameter list stays a field (`accessor m;`), a method *named*
`accessor` stays a method, and a line break after `accessor` ends a field of that
name (ASI). Pinned by the
[statements/class/accessor_method](../tests/fixtures/typescript/statements/class/accessor_method_svelte_divergence/)
and
[declarations/class/index_signature_accessor](../tests/fixtures/typescript/declarations/class/index_signature_accessor_svelte_divergence/)
`tsv_rejects.txt` fixtures and `tests/class_member_modifier_repeat.rs`.

**Definite `!` on a `for` header's binding (rejected)**: the same marker, barred by
*position* rather than by a line break. tsc's `parseVariableDeclaration` reads the
`!` under three conjuncts — `allowExclamation && name.kind === Identifier &&
!scanner.hasPrecedingLineBreak()` — and
`parseVariableDeclarationList(/*inForStatementInitializer*/ true)` selects the
`allowExclamation: false` spelling for the whole `for` head, C-style init and
`in`/`of` left alike. A grammar parameter barring a production is the parser's
rule, so tsc rejects every spelling at parse time (`for (let a!: number; ;)` →
three `parseDiagnostics`, `for (const a!: number of xs)` → six), and prettier with
it. That is the line separating this from the definite-marker errors tsv *does*
defer: a bare `b!;` class property (TS1264) and `let a!: number = x;` (TS1263) are
`checkGrammar*` diagnostics over an **empty** `parseDiagnostics`, so tsv accepts
and formats them. Position is the only defect here — `for (let a: number; ;)` and
`let a!: number;` each parse *and* check clean.

acorn-typescript accepts, building the declarator it builds for a variable
statement (`definite: true` with the annotation). tsv rejects instead: building that
tree would have its printer **drop the `!`** on the way out
(`for (let a!: number; ;)` → `for (let a: number; ;)`) — a silent deletion of
authored source whose output re-parses as a different program, which is the
faithful-reprint floor failing rather than a layout choice. tsv rejects
(`a definite assignment assertion is not permitted in a for header`), stated once
for all four keyword spellings (`let`/`const`/`var`, `using`, `await using`), and
already spelled the guard's other two conjuncts — the `[no LineTerminator here]`
one at
[declarations/variable/definite_newline_invalid](../tests/fixtures/typescript/declarations/variable/definite_newline_invalid/),
the pattern arm structurally. Since acorn accepts, the two acorn-visible halves
are pinned by the
[statements/for/init_definite](../tests/fixtures/typescript/statements/for/init_definite_svelte_divergence/)
and
[statements/for/in_of_definite](../tests/fixtures/typescript/statements/for/in_of_definite_svelte_divergence/)
`tsv_rejects.txt` fixtures; the `using` spelling is an ordinary both-reject
`input_invalid_*` file in
[using/basic](../tests/fixtures/typescript/typescript_specific/using/basic_svelte_divergence/),
acorn having no `using` declarations at all. **Upstream candidate**:
acorn-typescript — its `parseVarId` override spells the `hasPrecedingLineBreak`
conjunct but takes no for-header parameter, though base acorn's `parseVar` already
carries the `isFor` flag it would key on.

**Arrow function as an operand (rejected)**: an `ArrowFunction` is a complete
`AssignmentExpression` — a top-level alternative of that production
([ecma262 §13.15](https://tc39.es/ecma262/#prod-AssignmentExpression)), not a
`ConditionalExpression`, binary operand, or `LeftHandSideExpression`. So a *bare*
(unparenthesized) arrow cannot be extended by any operator: a trailing
binary/logical operator (`() => {} || a`), `as`/`satisfies` assertion
(`() => {} as T`), assignment target (`() => {} = a`), or ternary `?`
(`() => {} ? b : c`) is a syntax error — only a sequence `,` or a statement
terminator may follow. Parenthesizing the arrow (`(() => {}) || a`) makes it a
primary and lifts the restriction. tsc and prettier reject all of these
(`Expected ';'`, TS1005). acorn-typescript rejects the operator / assertion /
assignment forms too — pinned as the ordinary both-reject `input_invalid_*` cases
in [block_body_not_operand](../tests/fixtures/typescript/expressions/arrow/block_body_not_operand/) —
but *over-leniently accepts the ternary*: its arrow guard lives only in
`parseExprOps` (blocking a binary operator), while `parseMaybeConditional` sits
above it and still folds `?` onto the arrow test. tsc/prettier/spec reject it, so
tsv rejects it, matching the compiler and diverging from acorn's lone accept.
Since acorn accepts the ternary, that half can't be an `input_invalid_*` fixture,
so it is pinned by the
[block_body_ternary](../tests/fixtures/typescript/expressions/arrow/block_body_ternary_svelte_divergence/)
`tsv_rejects.txt` fixture. (Subscripts and calls on a bare arrow — `() => {}()`,
`() => {}.x` — are the same principle, pinned separately by
[block_body_not_callable](../tests/fixtures/typescript/expressions/arrow/block_body_not_callable/).)
This is deliberate tsc-over-acorn strictness, the same reverse direction as the
legacy import-assertions and reserved-keyword-qualified-head entries above.
**Upstream candidate**: acorn-typescript — `parseMaybeConditional` folds a
ternary onto an unparenthesized arrow above the `parseExprOps` arrow guard.

**Strict code acorn grades as sloppy (rejected)**: two places where acorn's strictness
flag lags the spec's, so a `LegacyOctalIntegerLiteral` acorn accepts at
`sourceType: 'script'` is strict-mode code and tsv rejects it. A `"use strict"`
prologue behind a **hashbang** — acorn's `strictDirective` is a raw-source regex
pre-scan that steps over whitespace and ordinary comments but not the `#!` line, so
the directive goes unseen; a `HashbangComment` is trivia like any comment (ecma262
sec-hashbang) and the prologue is still the first statements, which is how V8 reads it too
(`SyntaxError: Octal literals are not allowed in strict mode` on a real `#!` file).
And a class's **decorator list** — acorn turns `strict` on inside `parseClass`, after
the enclosing scope has parsed the decorators, while *all parts* of a class are strict
code (sec-strict-mode-code) and the decorators proposal puts `DecoratorList` inside
`ClassDeclaration`, beside the heritage clause both parsers already grade strict. tsc
rejects both, its scanner refusing the literal in every mode; prettier with it. Pinned
by the
[script_goal/hashbang_directive_octal](../tests/fixtures/typescript/script_goal/hashbang_directive_octal_svelte_divergence/)
and
[script_goal/class_decorator_octal](../tests/fixtures/typescript/script_goal/class_decorator_octal_svelte_divergence/)
`tsv_rejects.txt` fixtures. **Upstream candidate**: acorn — `strictDirective` could
skip a leading hashbang the way `skipSpace` does; acorn-typescript — open the class's
strict scope ahead of `parseDecorators`.

**Return type of a parenthesized arrow in a conditional's consequent**
([return_type_ternary_consequent](../tests/fixtures/typescript/expressions/arrow/return_type_ternary_consequent/)):
inside a ternary's consequent the `:` after a parenthesized head may be the
ternary's own — `a ? (b) : c => d` is `a ? b : (c => d)`, and
`x ? y => ({ y }) : z => ({ z })` is two arrows around the ternary's `:`. tsc
(`parseParenthesizedArrowFunctionExpression`, its `allowReturnTypeInArrowFunction`
flag) parses the arrow speculatively and keeps the annotation only when **another
`:` follows it** — `a ? (b): c => d : e`, a syntax error read any other way —
rewinding to the parenthesized-expression reading otherwise. The flag is `false`
for the consequent, inherited by an arrow's concise body, the alternate and an
assignment's right side, and `true` again inside any bracket, in a function or
class body and in a `yield` argument. acorn-typescript (and Babel) commit to the
annotation as soon as one type followed by `=>` parses and then fail to find the
ternary's `:` — all five of tsc's own `parserArrowFunctionExpression8–12` corpus
files reject. tsv follows tsc by the same mechanism: a speculative parse
(`Parser::parse_arrow_or_rewind`, from a `Parser::checkpoint`), taken
for an annotated parenthesized, generic or async head parsed directly in a
consequent — and rewound on a failed parse as well as on a refused annotation, which
is what reads `a ? (b + c) : d => e` (a head tsc never takes for a signature) as the
consequent `b + c`.

tsc's other half is followed too: a head it reads as a signature **without asking**
(`isParenthesizedArrowFunctionExpressionWorker`'s `Tristate.True` — `()`, `(...a)`,
`(a: T)`, `(a?: T)`, `(public a)`, and each of those behind `async`; never a
`<T>(…)`, which it always leaves `Unknown`) is parsed **committed**, with the flag
lifted, and the lift reaches the arrow's BODY: an annotated head inside a committed
arrow's body keeps its own annotation, so `a ? (b: B): c => (d): e => f;` runs the
conditional out of `:` and is a syntax error. Speculating there instead would parse
the body under the bar, truncate it, take the `:` the inner annotation wanted and
keep the outer arrow — a reading neither tsc nor acorn has. The head classifier is
`paren_head_commits_to_signature`, arm for arm tsc's; the fixture's two
`input_invalid_*` files pin that class, where acorn rejects with tsv.

The accepting half has no such file, because **every spelling of it is
prettier-normalized into an unambiguous one** (the alternate's parameter always
gets its parens: `b ? c : (d) => e`) and acorn accepts each of those fixed points.
The divergence is reachable only from an input that is nobody's fixed point and —
like the `export default abstract⏎class` entry above — is pinned as a formatting
claim: the fixture's `unformatted_paren_placement` variant holds the five corpus
spellings, which both formatters normalize to the fixed point (the arrow reading of
`(c) : d => e` could not print as `c : (d) => e`);
[arrow_consequent_return_type.rs](../tests/arrow_consequent_return_type.rs)
asserts the trees directly. **Upstream candidate**: acorn-typescript —
`shouldParseArrow`'s return-type `tryParse` commits on `: type =>` alone, never
asking whether the `:` is an enclosing conditional's.

**A negative literal type as the operand of postfix brackets** — `type A = -1[];`,
`type A = -1[K];`. tsc reads `-` as a negative literal type when a numeric or bigint
literal follows, and then runs its postfix loop over the brackets: `-1[]` is an array of
the literal type `-1`, and `-1[K]` an indexed access on it. acorn-typescript reads the
literal with its **expression** parser (`parseMaybeUnary`, from `tsParseNonArrayType`'s
`-` arm), which takes every `[…]` that follows as a computed member: `-1[]` is a syntax
error at the `]`, and `-1[K]` is the literal type of the expression `-(1[K])`. tsv parses
tsc's tree in both — `TSArrayType` over `TSLiteralType(-1)`, and `TSIndexedAccessType`
with `TSLiteralType(-1)` as its object — so the first is a tsv acceptance acorn rejects
and the second the same text read as a different tree. The formatter repairs `-1[]` to
`(-1)[]`, the spelling every parser reads as tsc does, and prints `-1[K]` as written —
a pair at the literal there would hand acorn tsc's program instead of the one it read
([conformance_prettier_ts.md §TypeScript](./conformance_prettier_ts.md#typescript), whose
[negative_literal_postfix_parens](../tests/fixtures/typescript/types/negative_literal_postfix_parens_prettier_divergence/)
fixture holds the paired spellings). The indexed-access trees are pinned by
[negative_literal_indexed_access](../tests/fixtures/typescript/types/negative_literal_indexed_access_svelte_prettier_divergence/),
whose `(-1[K])[]` prettier strips into the rejected `-1[K][]`. The bare `-1[]` cannot be an
`input.*` at all, since it is not a tsv fixed point, so its tree is pinned by
[negative_literal_postfix_parens.rs](../tests/negative_literal_postfix_parens.rs).
**Upstream candidate**: acorn-typescript — build the literal from the `-` and the
numeric literal alone, as tsc's `parseLiteralTypeNode` does, rather than parsing a whole
unary expression, so the type parser's postfix loop sees the brackets.

The same expression parse takes every OTHER postfix behind the digits — a member, a
call's arguments, a template, a non-null `!`, a type-argument list — and that reaches tsv
where the literal stands in a `<` region the type-argument lookahead has to grade.
`f<-1 .x>(x)`, `f<-1(e)>(x)` and ``f<-1`t`>(x)`` are generic calls to acorn-typescript,
each over the literal type of the whole unary expression (`-(1 .x)`), and comparison
chains to tsc. tsv has neither tree for a region read as a list, so each spelling is one
of two things, and which one turns on where the literal stands and never on what it is.

**At the list's own level** the spaced postfix is the chain the compiler reads
(`f < -(1).x > x`, `f < -1(e) > x`), a tree acorn-typescript does not have. Two spellings
stay claimed and are rejected instead, under *A region the lookahead claims and the type
parse rejects* below: a type-argument list behind the digits (`f<-1<C>(e)>(x)`), and a
member tail GLUED to them (`f<-1..x>(x)`), inside a paren shell heading the list too
(`f<(-1..x())>(x)`).

**Inside an index** every postfix — spaced or glued, and the printer's own spellings of
one (`-(1).x`, the member it writes on a parenthesized literal; `-(1)(e)`, which it
strips to `-1(e)`) — follows the INDEX:

- where the body **opens as a type**, the region is claimed and rejected
  (`f<A[B | -1(e)]>(x)`, ``f<A[A[-1`t`]]>(x)``, `f<A[-1 .x]>(x)`, `f<A[-1..x]>(x)`,
  `f<A[keyof -1(e)]>(x)`, `f<A[B | -1!]>(x)`). A body opens as a
  type on its first operand, read through any paren shells: a string or template key, a
  `keyof` or a `typeof`, or a name or numeric literal with a type-continuation token
  behind it — a single `|` or `&`, a `.`, a `<`, an `extends`, a `[` on the operand's own
  line. An index behind a nested argument list or an import type at the list's own level
  is claimed whatever opens it (`f<A<B>[-1(e)]>(x)`, `f<import('m').A[-1(e)]>(x)`); one
  behind a type QUERY of an import is not (`f<typeof import('m')[-1(e)]>(x)` is the
  chain). The spelling the printer strips to one of these is rejected with them
  (`f<A[B | -(1)(e)]>(x)`), though both parsers read a comparison chain in it as
  written: a **known over-rejection**, of the printed form's kind;
- anywhere else the line is the comparison chain: an index that opens on the literal
  itself ahead of a call, a template or a `!` (`f<A[-1(e)]>(x)`, `f<A[-1(e) | B]>(x)`),
  on an arrow function (`f<A[() => B | -1(e)]>(x)`, `f<A[() => -1..x]>(x)`), on an
  object or array literal (`f<A[{} | -1(e)]>(x)`), or on a name no type-continuation
  token follows (`f<A[readonly -1(e)]>(x)`).

That chain prints **with no paren pair the source did not have**. acorn-typescript read
a generic call in the bare text, and a pair around the chain's `<` operand would hand it
a comparison instead, so the bare form — which tsv's own parse does not claim — keeps
the one program it read. A pair the author wrote is kept where the printed form would
otherwise read as a region — the token stands behind a bar or another type-continuation
token (`(f < A[() => B | -1(e)]) > x`, `(f < A[{} | -1(e)]) > x`) — since that text was a
comparison to it already. Where the token is the body's first operand, or the first
operand of an arrow function's return there, the printed form reads as no region and
the pair is dropped like any pair a chain does not need: `(f < A[-1(e)]) > (x, y)` prints
as `f < A[-1(e)] > (x, y)`, which acorn-typescript reads as the generic call, and
`(f < A[(a = 1) => 0]) > (x, y)` as `f < A[(a = 1) => 0] > (x, y)`, which tsc does — a
**known reading change**. The same holds for the three other tokens one oracle reads a
type through inside such an index: a **non-null `!`** on any operand, tsc's JSDoc
non-nullable type (`` f<A[() => typeof b!]>`t` `` prints as written, where
`f<A[B | c!]>(x)` — an index that opens as a type — takes its pair, above); an **arrow
function whose parameter list holds a default** (`f<A[(a = 1) => 0]>(x)`,
`f<A[({ a } = b) => 0]>(x)`), which tsc reads a function type in and acorn-typescript an
arrow function; a `=` inside a destructuring pattern or a type-parameter list is no
default of the parameter's own, and both read the function type
(`f<A[({ a = 1 }) => 0]>(x)` is a generic call) — the split claimed where the index
opens as a type (`f<A[A[(a = 1) => 0]]>(x)`); and a **meta-property**
(`f<A[B | new.target]>(x)` is claimed, acorn-typescript reading a type named
`new.target` there; `f<A[() => new.target]>(x)` is the chain).

A GENERIC head's default is the same split, read where the region runs on as a list
through it: `f<A[<T>(a = 1) => B]>(x, y)` prints as `f < A[<T>(a = 1) => B] > (x, y)`,
and `f<A[A[<T>(a = 1) => 0]]>(x)` — an index that opens as a type — is claimed. With a
return no type spells, both parsers read the chain already, and it takes its pair like
any other (``f<import('m').B[<T>(a = 1) => b + 1]>`t` ``).

A literal's **type-argument list** inside an index is the acorn-typescript split only
where an instantiation may stand: ahead of an operand it is the comparison both parsers
read (`f<A[() => -1<C>[]]>(x)` compares `-1 < C` with `[]`), as it is past a line break
in an index that opens as no type.

The claimed spellings and the ones read as a chain are a single construct read two ways,
and nothing in either grammar separates them: which reading should hold for every
postfix is open. `negative_literal_postfix_reads_as_the_comparison_tsc_reads`,
`non_null_in_an_index_keeps_the_chain_bare_where_no_type_opens`,
`expression_index_bodies_print_as_their_chain` and `claimed_regions_stay_rejected` in
[index_type_args_follow.rs](../tests/index_type_args_follow.rs) pin the sides.

**A type-argument region tsc claims and acorn-typescript abandons** —
`a < (b = c) > (t, u)`, `a < (b << c) > (t, u)`, `a < [b as C] > (t, u)`,
`a < { b: c(d) } > (t, u)`. A `<` opening on a `(` is a type-argument list only where
**tsc** reads one, which tsv grades (`Parser::is_type_arguments_start`'s `(` head arm),
so `a < (b || c) > (t, u)`, `a < (b++) > (t, u)` and `a < (await b) > (t, u)` all read as
the comparison chain acorn-typescript and tsc both read — as do a tagged template
(``a < (b`c`) > (t, u)``), a class expression, a regex literal (`a < (b, /c<d>/) > (t, u)`),
an arrow with a bare-name parameter (`a < (b => c) > (t, u)`), an `infer` no binding name
follows (`a < (infer[b]) > (t, u)`), and a `>` that closes no nested list
(`a < (b > c) > (t, u)`, `a < (b >> c) > (t, u)`), which is where the compiler's list parse
stops and asks its follower question early.
[relational_paren_head_value_body](../tests/fixtures/typescript/expressions/binary/relational_paren_head_value_body/)
pins the accepting side where the printer strips the head's shell, and
[relational_paren_head_value_body_pair](../tests/fixtures/typescript/expressions/binary/relational_paren_head_value_body_pair/)
where it keeps it. Three families are the exception, and all are **tsc's own**:

- **the parameter-list claim.** `isUnambiguouslyStartOfFunctionType` claims `( )`,
  `( ...`, `( ident :`, `( ident ,`, `( ident ?`, `( ident =` and `( ident ) =>` for
  a function type before any body is read — and `ident` there stands behind a run of
  MODIFIERS too, since `skipParameterStart` runs `parseModifiers` first, which is
  where `( readonly ident :` comes from (acorn-typescript's `tsSkipParameterStart`
  has no such step). So tsc commits to the type-argument list
  and reports `'=>' expected.` at every committing follower —
  [relational_paren_head_param_list](../tests/fixtures/typescript/expressions/binary/relational_paren_head_param_list_svelte_divergence/).
- **the recovered list.** `parseTypeArgumentsInExpression` parses the list for real,
  with `parseDelimitedList`'s error RECOVERY: a token no element can start is skipped
  and the parse resumes, and the region is claimed whenever that recovery still lands
  on the `>`, errors and all. tsc abandons the region only where the recovery cannot
  get there, which is why the same body reads two ways under two delimiters —
  `a < (await b) > (t, u)` is a comparison chain to tsc where `a < [await b] > (t, u)`
  is a list it then rejects —
  [relational_bracketed_head_recovered_list](../tests/fixtures/typescript/expressions/binary/relational_bracketed_head_recovered_list_svelte_divergence/).
- **the non-null type.** `!T` and `T!` are tsc's `JSDocNonNullableType`, which its PARSER
  accepts wherever a type stands — `a < (!b) > (t, u)` is a generic call to the compiler
  (prettier prints `a<!b>(t, u)`), and the rejection is its checker's (TS17020 for the
  prefix `!T`, TS17019 for the postfix `T!`), in every TypeScript file. tsv has no such type and the drop-in wire no shape for it, so the
  representability floor rejects it
  ([conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line)) —
  [relational_paren_head_non_null](../tests/fixtures/typescript/expressions/binary/relational_paren_head_non_null_svelte_divergence/).
  The shell-free `a < !b > (t, u)` opens the region on the `!` itself, where tsv's parse
  follows acorn-typescript and reads the chain. The same holds wherever the `!` stands
  outside a paren-headed region — postfix (`a < b! > (t, u)`), behind a bar
  (`f<A | b!>(x)`), on an import type (`f<import('m').B!>(x)`), and at any depth inside
  an index (`f<A[!b]>(x)`, `f<A[B | c!]>(x)`): tsc reads a generic call, tsv follows
  acorn-typescript's chain. Past a list's first separator the same holds, for the `!`
  and for the other types the compiler's parser alone reads there — a function type
  whose parameter holds a default, and an import of no string
  (`fn(a < b, c! > (d, e))`, `fn(a < b, !c > (d, e))`, `fn(a < b, (c = 1) => c > (d, e))`,
  `fn(a < b, import(c) > (d, e))`): tsc reads the generic call `a<b, c!>(d, e)` and its
  checker refuses the type as syntax, tsv's type grammar has no node for any of them, so
  the tail of the list fails and the `<` is the comparison acorn-typescript reads (*A
  type-argument list tried past its first separator*, below). The line prints as
  written, each parser reading the output as it read the input — except that a pair
  behind the `>` which no comparison needs is stripped like any other
  (`c! > (d)` prints as `c! > d`), and the compiler then reads the comparisons too. The
  same fallback takes acorn-typescript's comparisons where the compiler's recovering list
  parse claims the region and rejects the line — an argument-less `new`, an
  angle-bracket assertion or a parenthesized sequence left of the `>`
  (`fn(a < b, new C > (d))` prints as `fn(a < b, new C() > d)`) — an over-acceptance of
  input tsc refuses. Printed, that chain takes its paren pair wherever the reading
  of the printed form finds a region (`(f < A[B | c!]) > x`), and the compiler reads the
  paired form as the comparison it spells — the same split, met from the pair's side.
  Inside an index that opens as no type the chain takes no pair the source did not have
  (`f<A[() => typeof b!]>(x)` prints as `f < A[() => typeof b!] > x`), so the compiler
  keeps the call it read there; *A negative literal type as the operand of postfix
  brackets* above states that rule.

All three are decisions about what the compiler's own grammar claims, so tsv follows them at
the `(` head and rejects too; at a `{` or `[` head it reaches the same rejection by
committing without a grade at all (below), which agrees with the compiler here and not
everywhere. acorn-typescript backs off the failed list and reads the chain either way. A
rejection the canonical parser does not share cannot be an `input_invalid_*` fixture, so
each rides a `tsv_rejects.txt` marker beside the `expected_svelte.json` that records what
acorn keeps.

**A bracketed type-argument head that grades no body** — `a < { ...s } > (t, u)`,
`a < [b || c] > (t, u)`, `a < [b++] > (t, u)`. Unlike the `(` head, a `<` opening on a
`{` or a `[` commits on any matching `>` that a line terminator, a `(` or a template
follows, without reading the body at all, and the type parse then rejects a region whose
content is a value. **tsc and acorn-typescript both read the comparison chain here, so
this is a tsv over-rejection rather than a sanctioned reading** —
[relational_bracketed_head_ungraded_body](../tests/fixtures/typescript/expressions/binary/relational_bracketed_head_ungraded_body_svelte_divergence/)
pins it as a known gap.

The reason is the **printer**, not the grammar. A refusal has to hold on tsv's own output
as well as on the authored bytes, and neither delimiter gives it that: neither is a shell
the printer strips, so the relaxed reading cannot look through one as it does through a
`(`; neither opens a region the printer's kept-shell rule puts a paren pair around; and
the printer parenthesizes freely inside both bodies — a spread argument, an `as` left
operand, a for-init `in` — which moves a refused token one level deeper than the grade
looks. A chain is safe, since the pair around a `>`'s left `<` operand prints whatever the
operand is. A comma list is not: its `<` element prints bare, as it does behind the graded `(`
head (`fn(x < (b || c), d > (e, f))`), so a refusal there could print a line that tsv's own
parse claims back.
`conformance:ts-repo` would carry a knowingly-kept over-rejection like this in its
sanctioned ledger the moment a corpus file hit one; none does, so the ledger is silent
and the fixture is the whole record.

The same two delimiters are ungraded one level down, as the body of an **index** inside
the region — `a < b[{ c: d + 1 }] > (t, u)`, `a < b[[c || d]] > (t, u)`, and an arrow
function's own body there, which stands where a function type's return does
(`a < b[() => [c + 1]] > (t, u)`) —
[relational_index_ungraded_body](../tests/fixtures/typescript/expressions/binary/relational_index_ungraded_body_svelte_divergence/).
Everything else in an index IS graded, by the walk that grades the region: `f<A[K] | B>(x)`
and `f<A[() => B]>(x)` are generic calls, `f<A[a.b()]>(x)` and `a < b[c | d()] | e > (f)`
comparison chains. The bracketed body commits rather than refuses because the same bytes
with a type in the brackets are a generic call to both oracles (`f<A[{ a: 1 }]>(x)`,
`f<A[[0]] | B>(x)`,
[less_than_index_type_body](../tests/fixtures/typescript/syntax/disambiguation/less_than_index_type_body/)),
and a refusal would read each of those as a comparison chain and reprint it as one — a
silent wrong tree on real generic syntax, against a loud error on a chain no program
compares with.

A `(` in an index is where the index parts from the head. The three tsc-only families
above are claims about a `(`-headed REGION, whose shell is required there
(`a < (b = c) > (t, u)` has no paren-free twin); inside an index a pair is never the
operand's own — `b[(c = d)]` and `b[c = d]` are one document, which the formatter prints
with the pair either way — so tsv reads a shell there by its content,
and `a < b[(c = d)] > (t, u)` and `a < b[(c, d)] > (t, u)` stay the comparison chains
acorn-typescript reads, where tsc claims the shelled spelling and abandons the bare one.

**A region the lookahead claims and the type parse rejects** — shapes where the
comparison chain acorn-typescript reads has no printed form every parser reads back as the
input, so tsv keeps the region claimed and fails loudly rather than print a chain one of
them reads as another program —
[relational_claimed_region](../tests/fixtures/typescript/expressions/binary/relational_claimed_region_svelte_divergence/):

- **a paren shell heading the region**, with a list behind it — `f<(A)<C>>(x)`,
  `g(f<(A)<C>, D>(x))`, `g(f<(A)<C, D>[0]>(x))`, `f<(typeof (b))<C>>(x)`,
  `f<(A | B)<C>>(x)`, `f<(A)<C> | D>(x)`. A parenthesized type takes no argument list, so
  tsc and acorn-typescript both read the chain `f < (A) < C >> x`: this one is a **tsv
  over-rejection**, like the ungraded bracket above. Around a name the printer strips the
  shell — a name it may itself make by stripping a shell inside (`(typeof (b))`,
  `((b).c)`) — and the bare `f < A < C >> x` closes two lists on one shift token, as
  `f < A < C, D > [0] > x` reads on past its comma to a later `>`; the pairs the printer
  has stand at a `>` operator and at a bar, and no pair ends a region there. The claim
  asks neither what the shell holds nor what follows the list: which contents print as a
  list-taking name, which lists then read back as one, and which shells the printer
  keeps for the compiler to read as a parameter list (`f<((a, b))<C> | D>(x)`) is the
  printer's own paren rules to say, and a region read wrongly is a chain that reads back
  as another program — so a shell the printer would have kept (`f<(A | B)<C>>(x)`) is
  rejected with the rest. Behind a bar ahead of the shell the chain's own pair ends the
  region first, and the same shell is the parenthesized type it looks like
  (`f<A | (B)<C>>(x)` prints as `(f < A) | (B < C >> x)`).

  A name whose own `<` the source puts past a line break heads the region the same way
  (`f<B⏎<C>>(x)`): the break ends the type for both parsers, and the printer folds it.
  That head is a bare name by construction, so one follower ends its claim, a bar behind
  the list — the chain's `<` is then the bar's left operand, which prints in a pair of
  its own (`f<B⏎<C> | D>(x)` prints as `(f < B<C>) | (D > x)`). Anywhere else — behind a
  bar, inside an index — the same `<` is the comparison or the instantiation both
  parsers read (`f<A[B⏎<C>]>(x)` compares `f` with `A[B<C>]`). An **import type** is the
  one name whose list acorn-typescript takes across the break
  (`f<A | import('m').B⏎<C>>(x)` is a generic call to it, a chain to tsc), so that region
  stays claimed in every position and the type parse, which holds tsc's line rule,
  rejects it — the lookahead's side of
  [type_args/import_type_line_break](../tests/fixtures/typescript/types/type_args/import_type_line_break_svelte_divergence/).
  Two edges: inside the index of a negative literal acorn-typescript reads an
  expression, welds no list, and the line is the chain both read
  (``f<-1[import('m').B⏎<C<D>>[]]>`t` ``); and `await` is no name a break stands a list
  off from, since the printer folds the break and `await <C>(e)` awaits an assertion, so
  that region stays claimed (`f<A[await⏎<C>(e)]>(x)`)
  unless a comment carries the break into the output. A list that holds no type is
  claimed with the rest (`f<A[import('m')⏎<c + 1>[]][K]>(x, y)`, a chain to both
  parsers): a **known over-rejection**.
- **a negative literal's list** ahead of what an instantiation may be followed by —
  `f<-1<C>(e)>(x)`, `f<-1<C> | D>(x)`. acorn-typescript reads a negative literal type with
  its expression parser, which takes the list, so the line is a generic call over the
  literal type of `-(1<C>(e))`; tsc reads the comparison chain. tsv's type parser has
  neither tree, and the chain would print as text acorn-typescript reads as the call.
  Where the list would close into a shift (`f<-1<C>>(x)`) no parser reads one and tsv
  reads the chain both do. The claim reads nothing between the `<` and the region's
  close, so it also takes shapes both parsers read as a chain (`f<-1<C>[]>(x)`,
  `f<-1<C> + 1>(x)`). Inside an index it holds where the list ends the body or stands
  ahead of what an instantiation may be followed by — as an arrow function's body there
  (`f<A[() => -1<C>]>(x)`), behind `unique` (`f<A[unique -1<C>]>(x)`) — and not ahead of
  an operand, where both parsers read a comparison over `-1 < C`
  (`f<A[() => -1<C>[]]>(x)`). A **member tail glued to the digits** is taken with the
  literal for the same reason at the list's own level (`f<-1..x>(x)`,
  `f<(-1..x())>(x)`): acorn-typescript reads the literal type of `-(1..x)`, tsc a chain,
  and the chain would print as `f < -(1).x > x`, a comparison to both. Every **postfix
  inside an index** — a call's arguments, a template, a member glued or spaced, a
  non-null `!` — is claimed where the index's body opens as a type, or the index stands
  behind a nested list or an import type (`f<A[B | -1(e)]>(x)`, ``f<A[A[-1`t`]]>(x)``,
  `f<A[-1 .x]>(x)`, `f<A[-1..x]>(x)`): the index is a type to acorn-typescript, and the
  chain prints as text it reads as a comparison. Which indexes those are, and what the
  same postfix reads as everywhere else, is under *A negative literal type as the
  operand of postfix brackets* above — as are the two other tokens claimed on the same
  line, an arrow function's parameter default and a meta-property.
- **an import head that is no import type** — `f<import(c)>(x)`,
  `a < b | import(c) > (x)`, `f<import.meta>(x)`. tsc's import type takes any specifier
  (the string rule is its checker's), so the first two are generic calls to the compiler
  and chains over a dynamic import to acorn-typescript. Claimed at the list's own level
  only: inside an index a dynamic import is the expression acorn-typescript reads
  (`a < b[import(c)] > d`, `f<A[B | import(c)]>(x)`), where tsc reads a generic call.
  The claim covers the head tsc's import type reads — the group, if any, and the member
  run behind it — and is the follower's to keep, as behind any name: an operator there
  ends the region for both parsers (`n < import.meta.env.MIN || m > (k)`,
  `n < import(c).then && m > (k)`), and so does a `,` behind a head with no group
  (`f(n < import.meta.env.MIN, m > (k))`), which tsc's import type reads as the opening
  of import attributes that close at no `>`.
- **a second list behind a nested one** — `f<A<B><C>>(x)`, `f<A<B><C> + 1>(x)`.
  acorn-typescript reads an instantiation instantiated again; tsc rejects the first and
  reads a chain through a type assertion in the second, and the pair the printed chain
  would take around `f < A<B>` moves the compiler's reading of both. Behind a keyword
  type's or a literal's own list a second one is the same instantiation to
  acorn-typescript, printed as `(string<C>)<D>`: claimed where that operand heads the
  region (`g(f<string<C><D>, B>(x))`), since the printed region would open on a paren
  shell, and anywhere an operand follows the lists for the compiler's assertion to take
  (`f<A | this<C><D> + 1>(x)`). Inside an index a second list is a claim only in that
  last shape (`f<A[b<C><D> + 1]>(x)`, `f<A[() => b<C><D>[0]]>(x)`), behind a shell or an
  indexed access there too (`f<A[(b)<C><D> + 1]>(x)`, `f<A[B[K]<C><D> + 1]>(x)`). Where
  none does — the list, or the run of lists it opens, ends the body
  (`a < b[A<B><C>] > (c)`), or a bar or a comma follows it
  (`f<A[() => b<C><D> | B]>(x)`) — the compiler rejects the spelling and
  acorn-typescript's instantiation is the only reading; and ahead of a call's arguments
  or a template (`a < b[c<D><E>(e)] > (t, u)`, `f<A[() => b<C><D>(e)]>(x)`) both read
  an expression — a call with two lists to acorn-typescript, a chain through an
  assertion to tsc — which prints as written, so neither reading moves. One operand
  takes two lists as a TYPE: a type query of an import, the import type's list and then
  its own (`f<A[typeof import('m')<C><D>]>(x)` is the generic call acorn-typescript
  reads, in an index as at the list's own level). Over an import with OPTIONS
  (`typeof import('m', { with: … })<C><D>`) acorn-typescript reads no import type and so an
  expression, where tsv's type parser takes both lists: inside an index that spelling is
  the type where the index opens as one and the comparison anywhere else, the line the
  other parser-split tokens follow (*A negative literal type as the operand of postfix
  brackets* above). With no second list the same import is the *Import type options*
  correction wherever a type is graded — the list's own level, an index that opens as a
  type, a function type's return and a bar's member in any index:
  `f<A[() => typeof import('m', { with: … })]>(x)` is the generic call tsc reads, and
  acorn-typescript, which has no such type, reads the comparison chain. Ahead of a second
  list (`…]><U>(x)`) no list stands for tsc (the *`<`, `+` or `-` after a would-be
  type-argument close* entry), and tsv reads the chain both parsers read,
  `(f < A[…]) > <U>(x)`.

- **names alone behind a `<<`** — ``x = a < b << c >>> `t` ``,
  `fn(a < b << c, d >>> (e - f))`. tsc reads the `<<` behind a type name as two `<` and takes
  the names behind it for type parameters, a missing `,` stepped over, so it rejects these
  two; acorn-typescript reads a comparison and two shifts. A token that is no part of such a
  run ends it — a literal, a member, a call, a `>=`, the `(` of a pair the printer keeps — and
  the `<<` is then the shift (`i < n << 1 || h >>> (c)`,
  `fn(i < n << (s >> 1), h >>> (c - d))`,
  [relational_chain_shift_right_operand](../tests/fixtures/typescript/expressions/binary/relational_chain_shift_right_operand/)),
  as it is behind a shell holding a `&`, a `|` or a `<` of its own, which the printer keeps
  ahead of a `<<` (`fn(i < (n & m) << s, h >>> (c - d))`). tsc reads those too, but where its
  recovery closes the lists it has begun on a later `>`: it rejects
  `fn(a < b, i < n << 1, h >>> (c - d))`, a shift behind a second `<`, and tsv keeps
  acorn-typescript's operators. The claim is made of the printed form too, so a pair the
  printer strips from a name counts as the name on either side of the `<<`:
  `fn(a < b << (c), d >>> (e - f))` and `fn(a < (b) << c, d >>> (e - f))` would print as the
  text tsc rejects. Where the scan cannot tell, it keeps the claim: it does not follow every
  pair, operand and value, so it also rejects chains both parsers read, a **known
  over-rejection**, such as `fn(i < n << s, (h as T) >>> (c - d))`,
  `fn(i < n << s, (t > 1), h >>> (c - d))`, `fn(i < n << s, k = f(x), h >>> (c - d))`,
  `fn(i < typeof n << s, h >>> (c - d))` and `fn(i < (n[0]) << s, h >>> (c - d))`.
  [nested_list_shift_close.rs](../tests/nested_list_shift_close.rs) pins the sides.

Each region is claimed only where its closing `>` is followed by a token that commits a
list — a `(`, a template, a line break — so the same bytes ahead of an expression stay the
chain every parser reads (`f<-1<C>(e)> x`, `a < import(c) > d`, `f<(A)<C>> x`). Behind a
negative literal's list, an import head and a second list, that chain takes a paren pair
around its `<` operand, since the reading of the printed form makes the same claim — as
it does of a BigInt's member, the one glued tail the printer writes as such
(`x = f < -1n.x > y` prints as `x = (f < -1n.x) > y`); the shelled head's chain prints
bare (`f < A < C >> x`), its region being the one no pair of the printer's ends.

The **printer** side of both entries is unaffected: a chain whose region opens on a
bracketed head — or on a paren shell the printer keeps — takes a paren pair around the
`>`'s left operand whatever the region grades as, so tsv never emits one of these bare
([conformance_prettier_ts.md §Relational chain type-argument parens](./conformance_prettier_ts.md)).

**A type-argument list tried past its first separator** — `fn(a < b, c + d > (e, f))`,
`x = { p: a < b, q: c > (d - e) * 2 }`, `const p = a < b, q = c > (d, e)`. A `<` in one
comma sibling and a `>` ahead of a `(` or a template in a later one are a type-argument
list only where the tokens between them spell one, and tsc and acorn-typescript both find
out by parsing the list and backing off it. tsv's lookahead grades the list's FIRST
argument and matches delimiters behind its first `,`, so the parser tries the list from a
checkpoint (`Parser::parse_type_arguments_or_rewind`): the `<` and the first argument are
read committed — a failure there is the list's own, which is what keeps every region
above claimed — and where the type grammar stops past the separator, the parse rewinds
and the `<` is the comparison operator both oracles read. A `>=` is one token and closes
no list, there or behind the first argument (`fn(a < b, c >= d, e > (f, g))`,
`x = c < d >= e || f > (g, h)`,
[relational_sibling_greater_equal](../tests/fixtures/typescript/expressions/binary/relational_sibling_greater_equal/)).
A list nested in the first argument still claims its region past one, a **known
over-rejection** (`fn(a < b < c, d >= e, f >> (g, h))`). The fallback takes every carrier
of comma siblings: call and `new` arguments, array elements, a sequence, object
properties, a declarator list, parameter and destructuring defaults, enum members —
[relational_sibling_value_tail](../tests/fixtures/typescript/expressions/binary/relational_sibling_value_tail/),
and in a template
[svelte/expressions/relational_sibling_value_tail](../tests/fixtures/svelte/expressions/relational_sibling_value_tail/).
It is taken where the `<` has an operator reading at all — behind an operand, and behind
an argument-less `new` — and not behind `?.` or in a decorator, where a `<` is a list or
nothing.

The fallback is **refused where the printer's own rewrite of the abandoned tokens could
complete the list** — a **known over-rejection**, of the printed form's kind. Most
tokens between the `<` and the `>` print as written, so a tail that is no list in the
source is none in the output. The printer's rewrites are the exception, and the ones
refused are those that can be read off where the type grammar stopped:

- **at a `=>` past another, right behind a `)`** — inside an arrow function's block body, which
  the type grammar read as a function type returning a type literal. tsc takes a `=>` behind a
  signature's parameters for a mistyped `:` and reads on, so what follows decides whether it
  reads two comparisons or rejects the line: it rejects
  `fn(a < b, () => { return () => { k(); }; }, e > (f, g))`, and reads the same line around
  `h.k();`, which tsv refuses with it. At any other `=>` there tsc gives the list up, and so
  does tsv, whatever the printer does to the body's arrows: the pair it puts around the
  comparison ends the list ahead of them
  (`fn(a < b, () => { return (c => d); }, e > (f, g))` prints
  `fn((a < b), () => { return (c) => d; }, e > (f, g))`,
  [relational_sibling_arrow_body_pair](../tests/fixtures/typescript/expressions/binary/relational_sibling_arrow_body_pair_prettier_divergence/)).
  Three such bodies are refused still, at a `=>` or at the `.` below. One with a `>` that may
  not be the list's own ahead of it, in the body or in another bracket, or behind another `<` or
  a `/` among the elements that follow: no pair may print, and tsc can close the
  list on a call's (`fn(a < b, () => { x: (c).d; g(h<i, j>(k)); }, e > (l))`). One with a
  format-ignore directive ahead of the `<` in the same module item, or between the body and the
  `>`: the frozen text may be a spread that ends on the comparison, which takes no pair, and every
  other line with such a directive is refused with it. And one in a
  list inside another `<`'s, which tsc may read on through both. A line whose body
  passes the arrow to a call (`fn(a < b, () => { g(c => d); }, e > (f, g))`) is two comparisons
  wherever it stands: it prints `g((c) => d)`, and no parameter list of a type literal's method
  holds the inner `(`. Nor is an arrow behind a conditional's `?` (`{ g ? (c) => d : h; }`) refused:
  its parameters read as an optional method's, which no `=>` follows.
  Outside such a body the printer keeps each arrow's spelling, so
  `useMemo(lo < hi, () => v => v > (lo + hi) / 2)` is two comparisons;
- **at a `<` right behind a `)`** — a paren shell the printer strips, where the name left
  bare takes the list behind it (`(c) < d >> (e, f)` prints as a nested list closed with the
  outer one). With the `.` below, that is all a name continues with where a parenthesized
  type stops, so a pair ahead of any other token is no refusal:
  `fn(a < b, (c & d) !== 0 && e > (f, g))` and `fn(a < b, (c)(d) > (e, f))` are two
  comparisons. Nor is one the printer keeps ahead of a
  `<<`, past a line break too, where it is the operand's whole text so far: the shells of
  *names alone behind a `<<`* above (`fn(i < n, (b & 255) << 8, h >>> (32 - r))`,
  [relational_sibling_kept_pair_shift](../tests/fixtures/typescript/expressions/binary/relational_sibling_kept_pair_shift/)).
  Behind a `|` or a `&`, or doubled, such a pair is still refused
  (`fn(a < b, e | (c & d) << 8, f >>> (g - 1))`);
- **at a `.` right behind a paren shell the printer may strip** — between the two comparisons
  it keeps the pair around a member's object
  (`check(lo < hi, (x).y, max > (lo + hi) / 2)` prints as written,
  [relational_sibling_value_tail_member_shell](../tests/fixtures/typescript/expressions/binary/relational_sibling_value_tail_member_shell_prettier_divergence/)),
  with three exceptions. Its walk stops at a function's body, so inside an arrow function's
  block, which the type grammar reads as a type literal, the pair strips, and `x: (c).d` prints
  the member `x: c.d`: refused in the three bodies above, and two comparisons in any other,
  where the pair around `a < b` ends the list. And a pair a
  type-cast comment would print in front of strips, so one is refused behind any such comment
  in the same module item (`fn(a < b, (h /** @type {T} */), (c).d, e > (f, g))`), unless the
  comment is directly ahead of the pair and makes it a cast, or the expression it leads was
  read ahead of the list and owns it (`fn(/** @type {T} */ a < b, (c).d, e > (f, g))`). And
  behind a `<<` with a name alone for its right operand
  (`fn(a << b, (c) < d, (e).f > (g, h))`), tsc's recovering parse reads that name and those
  behind it as the type parameters of a function type, so a pair that strips on the way there can
  leave a line tsc rejects. Where the list's own `<` follows that operand, a number or `this`
  is refused as a name is (`fn(a << 1 < c, (e).f > (g, h))`). Behind any other `<<` a later
  `<` opens a list of its own, and the pair around the object ends it
  (`fn(a << 1, (b) < c, (e).f > (f, g))` prints as `fn(a << 1, b < c, (e).f > (f, g))`). One
  line there is accepted that tsc rejects: a paired name that leads the `<` itself
  (`fn(a << (b) < c, (e).f > (f, g))`). A `)`
  that closes a call is no shell, so `setTimeout(a < b, () => { el(x).focus(); }, e > (f, g))`
  is two comparisons;
- **at a `[` or a `<` past a line break** — the break ends a type and the printer folds
  it (`c⏎[d]` prints as the indexed access `c[d]`, `c⏎<d>` as the reference `c<d>` with
  its own argument list).

Each would print two comparisons as a line every parser reads as a call, so the list's
error stands instead —
[relational_sibling_value_tail_refused](../tests/fixtures/typescript/expressions/binary/relational_sibling_value_tail_refused_svelte_divergence/).
The refusal asks where the list stopped, and never whether the rewritten tokens would
reach the `>` or, that `<<` aside, whether the printer strips this pair, so it is wider than
the hazard (`fn(a < b, () => { x: (c | d).e; }, f > (g, h))` is refused with the rest), and
narrower in one place: a shell behind a PREFIX operator stops the list AT its `(`, which reads there as a
call's. Wherever such a shell stands in the tail
— `fn(a < b, typeof (c) > (d, e))`, `fn(a < b, -(1) > (d, e))`, the operator glued to it
(`typeof(c)`), in a sibling between the two comparisons, behind an arrow, inside an
object or an array — the line parses, and the comma-list owner keeps the shell, so it
reads back as the two comparisons. A Svelte function binding (`bind:value={get, set}`) is
such an owner too: its host prints the two operands bare, as the list they are, and the
owner's rules reach across them as across a sequence's — the pair the author wrote around an
operand included (`bind:value={(() => lo < hi), (v) => v > (lo + hi) / 2 && set(v)}`), whose
`<` would otherwise reach the setter's `>`. One gap remains: an operand frozen by a
`prettier-ignore` prints its own source slice, which starts inside that pair, so the frozen
operand loses it. A list that stops at the first `=>` it meets is no
refusal: between the two comparisons the owner keeps an arrow function's lone parameter
written bare as written, so `fn(a < b, c => c > (d, e))` and `fn(a < b, c => d, e > (f, g))` print as
written and read back as the comparisons. The pairs the printer ADDS are not read either;
between the two comparisons the owner adds none of its style's own — around an assignment
(`fn(a < b, c = d, e > (f, g))`), an arrow function's conditional body or its lone
parameter — and keeps each the author wrote
([conformance_prettier_ts.md §Relational chain type-argument parens](./conformance_prettier_ts.md)).
One pair it still adds behind a `<`, around the number in a member access (`5..toFixed()` prints as
`(5).toFixed()`), ends the list as the author's own does; behind a `<<` the number prints bare
(`fn(a << b, 5..x, e > (f, g))`). An author's pair around such a number never strips, so one that
holds a number alone is refused nowhere (`fn(a < b, () => { x: (5).toFixed(); }, e > (f, g))`).
One oracle split runs the other way from the non-null type's: a negative number behind a
postfix (`fn(a < b, -1(c) > (d, e))`, `-5..x`) is a literal type to acorn-typescript
alone, which reads a generic call where tsv reads the compiler's comparisons.
The refused comparisons need no token changed to be written: the first from its other
side (`fn(b > a, (c) < d >> (e, f))`), or either one hoisted into a variable. A pair around
the first comparison is another escape, which its comma-list owner retains: around the
list element itself (`fn((a < b), (c) < d >> (e, f))`), or around the comparison anywhere
inside an earlier element (`fn(c => (c < d), (e) < f >> (g, h))`).
`a_tail_the_printer_would_complete_stays_rejected` and
its neighbors in
[type_arguments_tail_fallback.rs](../tests/type_arguments_tail_fallback.rs) pin both
sides line by line, with which error is reported where the operator reading fails as
well: the one that reached further into the source.

### Import-phase proposals

The **source-phase imports** and **import defer** proposals — not yet standard — add a
phase to both static and dynamic imports:

- `import source x from 'mod'` / `import.source('mod')` — phase `'source'` — [source_phase](../tests/fixtures/typescript/modules/imports/source_phase_svelte_prettier_divergence/), which pins BOTH oracles failing in one fixture: `expected_svelte.json` for acorn's rejection, `prettier_rejects.txt` for prettier's throw (`'=' expected.` — it reads `source` as an ordinary default binding)
- `import defer * as ns from 'mod'` / `import.defer('mod')` — phase `'defer'`

The **dynamic** (expression) spelling of each phase is pinned separately, and acorn rejects both (so the parser claim is `expected_ours.json` + a parse-failure `expected_svelte.json`). For `import.defer(…)` the two oracles part — prettier *parses* it and only relocates its `(`-line comment, so that half has a live oracle and an `output_prettier.svelte`: [import_phase_open_paren_comment](../tests/fixtures/typescript/expressions/calls/import_phase_open_paren_comment_svelte_prettier_divergence/). For `import.source(…)` prettier throws as well, pinned by `prettier_rejects.txt`: [import_source_open_paren_comment](../tests/fixtures/typescript/expressions/calls/import_source_open_paren_comment_svelte_prettier_divergence/).

acorn-typescript implements neither (`import source x` → `Unexpected token`,
`import.source(…)` → `The only valid meta property for import is 'import.meta'`),
so accepting them is a deliberate, forward-looking divergence from the
Svelte/acorn oracle. tsv parses the valid forms and rejects the invalid ones per
the proposals' grammars (`import source ImportedBinding FromClause` takes a
**single** binding — no namespace, no named clause, no second specifier, so
`import source x, { a }` / `import source x, * as ns` are rejected; `import defer`
allows only the `* as ns` namespace shape; `import.source`/`import.defer` must be a
call, never a bare meta-property or member access; neither dynamic form takes a
spread argument), and tags the public AST node with a `phase: 'source' | 'defer'`
field (omitted for an ordinary import). `source` and `defer` stay contextual —
`import defer from 'mod'` still imports a default binding named `defer`.

**Known limitation — source-phase binding named like a contextual keyword.** The
spec disambiguates `import source x from 'mod'` (phase, binding `x`) from `import
source from 'mod'` (a default import named `source`) by which production yields a
complete parse: the source-phase reading needs a trailing `from` FromClause after
the binding. tsv approximates this with a one-token lookahead — `source` is the
phase only when the next token lexes as an `Identifier`, then enforces the
single-binding restriction after parsing it. That covers every binding except one
whose name is itself a contextual keyword the lexer emits as a non-`Identifier`
token (`from`, `as`): `import source from from 'mod'` is spec-valid (source-phase,
binding named `from`) but tsv rejects it. This is **deliberately not closed** —
spec-faithful resolution would need lookahead past the binding to the `from` plus a
binding parser that accepts keyword-lexed names, and a source-phase import whose
binding is literally named `from`/`as` is vanishingly rare. It is also **never
graded**: test262 encodes it only as a `_FIXTURE.js` (run by the host, not the
parser grader), so it doesn't dent the 100% positive rate. Pinned in
`tests/import_phase.rs` (`static_import_source_keyword_binding_rejected`, alongside
`static_import_source_single_binding_enforced`). The identifier-named-`source`
binding (`import source source from 'mod'`) parses fine.

A canonical-parser rejection is fixturable — `expected_ours.json` + an
`expected_svelte.json` holding `{"error": "failed to parse"}`, in a `_svelte_divergence` dir
(dozens of fixtures do this; [fixture_overview.md](./fixture_overview.md) states it) — so
nothing in this family is documented-only. `import defer`'s comment handling is fixtured as
[phase_keyword_comment](../tests/fixtures/typescript/modules/imports/phase_keyword_comment_svelte_prettier_divergence/);
the rest of the syntax could be too.

The parser is additionally graded by the
test262 suite, its import-phase files all passing; see
[conformance_test262.md](./conformance_test262.md). Prettier throws on `import source`
(and preserves `import defer`'s phase), so the remaining *printer* round-trips are
covered by `tests/import_phase.rs`; the prettier side is cataloged in
[conformance_prettier_ts.md](./conformance_prettier_ts.md#import-phase-proposals).
**Upstream candidate**: acorn-typescript import-phase support — once it lands, those
fixtures drop their `_svelte_divergence` suffix ([conformance_svelte.md §Upstream Fix Candidates](./conformance_svelte.md#upstream-fix-candidates)).

## TypeScript Parser Corrections (corpus-enforced)

Intentional AST divergences from acorn-typescript that have no prettier-stable
fixture form (prettier rewrites the triggering syntax), so the corpus parse
differential enforces them via `DOCUMENTED_MATCHERS` in
`benches/js/lib/parse_divergences.ts` instead.

**Rest param type-annotation end** (`rest_param_type_end`): in a non-generic
async arrow (`async (...args: Array<any>) => …`) acorn-typescript ends a typed
`RestElement` at the binding (`end` after `args`), excluding the type
annotation — inconsistent with every other function form it parses, with its own
`Identifier` params, and with babel and typescript-eslint, which include the
annotation. tsv ends the param after the annotation (the matcher requires
exactly those two values: ours the annotation's end, canonical's the binding's). **Upstream candidate**:
acorn-typescript rest-param end position.

**static member ladder** (`static_member_ladder`): for `static` ⏎ `static` ⏎
`static` ⏎ `a() {}` in a class body, tsc parses modifier + member pairs (a
static field named `static`, then a static method `a`); acorn-typescript ASI-splits every
bare `static` into its own value-less field and leaves `a()` plain. tsv
follows tsc. The matcher keys on acorn's tell — a non-static, value-less field named
`static` whose span ends at its key (no `;`, which a written `static;` has) with a line
break before the next member; a written `static static` ⏎ is a *static* field of that
shape — and excuses that class body's members from it on, which the
pairing renumbers. A `.js` file's ladder is graded by acorn, which reads it as tsv does.
**Upstream candidate**: acorn-typescript class-field ASI for bare `static`.

**extends instantiation line-break shape**
(`extends_instantiation_linebreak`): with type arguments on the heritage and a
line break before the next clause (`extends Base<T>` ⏎ `implements I` — how
prettier formats long class headers), acorn-typescript leaves the superClass
as a `TSInstantiationExpression`; on one line it emits
`superClass: Identifier` + `superTypeParameters`. The shape depends only on a
line break (its instantiation bail checks `hasPrecedingLineBreak`). tsv emits
the same-line shape uniformly; the matcher requires that line break and tsv's
shape to be the instantiation unwrapped (each superClass field the `expression`'s,
`superTypeParameters` its `typeArguments`).

**Lone surrogates in string values** (`lone_surrogate_value`): an **unpaired** UTF-16
surrogate decodes to U+FFFD in tsv — Rust strings are UTF-8 and cannot represent
WTF-16 lone surrogates — where acorn keeps the lone surrogate in the JS string value.
Both escape spellings agree (`'\ud800'` and `'\u{D800}'`), and `raw` is a source
slice, so the printed output is exact. This is a representation limit, not a parse
difference.

⚠️ **Only an UNPAIRED half.** A lead escape followed by a trail escape denotes one code
point, and the pairing is a property of the code units rather than of how each half was
spelled — so `'\uD83D\uDE00'`, `'\u{D83D}\u{DE00}'` and the two mixed forms all
decode to `😀` exactly as acorn does, and none of them reach this divergence. That value
IS representable, so a spelling that came out as two U+FFFDs would be a plain bug rather
than this sanctioned limit — which is what the four spellings are pinned for in
[unicode_lone_surrogate](../tests/fixtures/typescript/expressions/literals/string/escapes/unicode_lone_surrogate/).

⚠️ **The divergence is real but deliberately UNPINNABLE by a fixture.** An
`expected.json` is captured through the debug sidecar, and a lone surrogate
cannot cross that boundary: `JSON.stringify` emits it, but the resulting document
is not encodable text and `serde_json` rejects it outright ("lone leading
surrogate"), so the whole response fails rather than the one value differing. The
sidecar therefore substitutes U+FFFD *in the canonical capture* — matching what
tsv's lexer already emits — which makes both sides of
[unicode_lone_surrogate](../tests/fixtures/typescript/expressions/literals/string/escapes/unicode_lone_surrogate/)
agree, so it is an ordinary fixture rather than a `_svelte_divergence` one. What
that fixture pins is the *parse and print* of both spellings, not the value gap.
The value gap is held by the **corpus** detector named above instead, whose
canonical AST never crosses a Rust boundary and so keeps acorn's true value —
see the ⚠️ note on `bigint_replacer` in `benches/js/lib/span_only.ts`,
which exists to keep it that way.

⚠️ **The same limit reaches one verdict.** A `<svelte:options customElement>` tag name is
checked against the HTML spec's `PCENChar` class, which holds U+FFFD and no surrogate, so
`customElement={{ tag: 'a-\uD800' }}` is `svelte_options_invalid_tagname` to Svelte and a
valid `a-�` to tsv. Telling the two apart would take a second escape decoder over the
literal's raw text; the input is not one anybody writes, so tsv accepts it.

**Parenthesized decorator subscript start**
(`decorator_paren_subscript_start`): when a parenthesized decorator
expression is followed by subscripts (`@(f)() a;`, `@(a?.b)() b;`),
acorn-typescript starts the resulting call/member nodes after the opening
paren (at the inner expression) — inconsistent with its own non-decorator
parse of `(f)()`, and with babel and tsc, which both start at the `(`. tsv
starts at the `(` uniformly (the matcher requires ours to be the `(` the `@`
opens and canonical's to lie just inside it). No prettier-stable fixture form: both formatters
normalize these decorators (`@(f)()` → `@f()`, `@(a?.b)()` → `@((a?.b)())` —
see the
[parenthesized](../tests/fixtures/typescript/typescript_specific/decorators/parenthesized/)
fixture's variants), and the normalized forms parse identically. **Upstream
candidate**: acorn-typescript decorator subscript start position.

## TypeScript-mode gating (tracked over-acceptance)

The one tracked over-acceptance among the `_svelte_divergence` entries — like the
tracked over-rejections, **not** a correction. Svelte decides TypeScript **once per
document** — the first `<script>` that names a `lang` sets `parser.ts`, and only where that
value is `ts` — and every reader keys on that flag: a plain `<script>` goes to vanilla acorn,
the snippet reader matches `<` only under `parser.ts`, the block readers hand a typed binding to
plain acorn, and the expression readers refuse `as` / `satisfies` / `!` / `<T>x`. tsv's
Svelte parser reads the same flag and hands it to every island's parse, which reads a no-`ts`
document as JS **wherever the two grammars read one text apart**, and takes TypeScript
where it is no JS at all.

**What reads as JS.** A `<` behind an operand is always the operator, so
`f(a < b, c > (d))` passes two comparisons, `a<b> /x/g` compares with a regex, and a type-argument
list nothing else can be (`new A<B>`, `a?.<T>(b)`, `(f<T>) / 2`, `class A extends B<C>(d) {}`) is
refused as Svelte refuses it. The `:` behind a parenthesized head in a conditional's consequent, a
`yield` argument in one, or a `case` clause's test is that construct's own and no return type's
(`case (a): b => c`). `global⏎{ a }` is a name and a block. The raw scans that find an island's end
ahead of its parse read by the same grammar (`tsv_ts::__private::acorn_island_grammar`). Pinned by
[expressions/no_lang_comparison](../tests/fixtures/svelte/expressions/no_lang_comparison/),
[expressions/no_lang_comparison_regex](../tests/fixtures/svelte/expressions/no_lang_comparison_regex/) and
[expressions/no_lang_arrow_head_colon](../tests/fixtures/svelte/expressions/no_lang_arrow_head_colon/).

**A JS file reads by the same rule.** `.js`, `.mjs` and `.cjs` are JS to `tsv format <path>` and
`tsv parse <path>`, and to the bindings under `dialect: 'js'`
([cli.md §Multi-File Formatting](./cli.md#multi-file-formatting)), with the same TypeScript still
accepted there. acorn is that reading's oracle, and acorn-typescript, which reads every source as
TypeScript, the one for a file acorn refuses.

**A script labelled TypeScript in a JS document.** To Svelte, `lang="typescript"` and
`type="text/typescript"` name no `ts`, and a `lang="ts"` behind another script's `lang="js"` comes
too late. A preprocessor reads each script's own label, and hands Svelte that script with its types
gone. So tsv parses the body of a `<script>` labelled this way as TypeScript, where Svelte's parser,
given the source as written, reads `writable<A | null>(null)` as comparisons. The template around it
stays JS. Pinned by
[script/lang_typescript](../tests/fixtures/svelte/script/lang_typescript_svelte_divergence/).

**What is still accepted.** The rest of TypeScript, in **every** island of a no-`ts`
document — annotations in the script itself, `{#snippet}` heads (generics and typed params),
`{#each}` / `{#await}` typed bindings, an `as` / `satisfies` assertion in an `{#each}` or
`{#await}` head, `{@const}` annotations, casts in expression tags, attribute values and
directives, and a postfix `!` (`{x! / 2}`). Svelte rejects each of them, and prettier
(prettier-plugin-svelte) inherits that verdict, so the fixture pins both oracles'
failures at once — [script/no_lang_typescript](../tests/fixtures/svelte/script/no_lang_typescript_svelte_prettier_divergence/).
⚠️ Such a script still reads its `<` as JS does, so in one that holds annotations and
no TypeScript label, `writable<A | null>(null)` is comparisons and prints as them.

**Tracked, not sanctioned.** Svelte's verdict is the drop-in target and a document with
no `ts` flag is JS; the fixture is the ledger entry that keeps the over-acceptance
visible until the grammar refuses the rest, at which point it fails and converts
to `input_invalid_*` cases. It is the parser-level twin of the over-acceptance
`tsv_svelte_compile` refuses at the compile level ("TypeScript in a document with no `ts`
flag"), and one class across every TS-bearing position rather than a snippet bug. Only documents
Svelte refuses are concerned: one it accepts reads as it reads it. In a refused one, a scan that
meets a `/` behind a type's own `>` (`(x as A<B> / 2)`) reads a regex there, as JS would,
so an error may point past the text at fault and a comment beside such a list may be placed by the
wrong `)`. Svelte's own
suite has no no-`ts` TypeScript input, so
`conformance:svelte-fixtures`' pinned over-acceptance count cannot see it — this fixture
is its only gate.

**The reverse direction: a JS reading in a `ts` document.** One head over-accepts the other
way round. Svelte reads an `{#each}` head as one expression and keeps a `SequenceExpression`
as the iterable only when an `as` follows it, so `{#each a, b as item}` iterates `a, b` in a
JS document — and in a `ts` one acorn-typescript reads `b as item` as an assertion, no `as`
is left, the sequence unwinds to `a` with `b` as the index, and the stray `as` is rejected.
tsv's head reader does not ask the document flag, so it reads the JS document's head in both;
the printed form, `{#each (a, b) as item}`, is accepted by Svelte in both and read the same
way. Prettier rejects the bare `ts` head with Svelte, and a bare head is no format fixed
point, so no fixture input can carry it: the acceptance and its printed form are pinned in
[`tests/block_head_bare_sequence.rs`](../tests/block_head_bare_sequence.rs), the JS
document's parity in [each/sequence_head](../tests/fixtures/svelte/blocks/each/sequence_head/).
Nobody writes the `ts` spelling to mean Svelte's reading of it, whose `as item` can only
fail; it retires with the gating, when a `ts` document can refuse it.

## Related

- ./conformance_svelte.md — the frame: mental model, classification, key order, the CSS and Svelte template corrections, upstream fix candidates
- ./conformance_tsc.md — the reject-vs-defer line, and tsc as the validity oracle
- ./conformance_prettier_ts.md — Prettier formatter differences for TypeScript
- ./checklist_typescript.md — TypeScript feature matrix
