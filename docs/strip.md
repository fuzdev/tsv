# The Type Strip

`tsv strip` turns TypeScript into JS by **blanking**: every type-only range becomes
whitespace, and nothing else is rewritten. No transform, no configuration, no sourcemap —
the output needs none, because every surviving character is where it was. The verdicts are
TypeScript's erasure semantics, the ones [ts-blank-space](https://github.com/bloomberg/ts-blank-space)
and Node's `module.stripTypeScriptTypes` share. The implementation is `tsv_ts::strip`
(`crates/tsv_ts/src/strip/`); the fixtures that define its output are
[tests/fixtures_strip/](../tests/fixtures_strip/README.md).

## Surfaces

### CLI

`tsv strip <file> | --content <s> | --stdin [--source-type <t>] [--check]`, in the native binary and
the JS mirror alike ([cli.md §Stripping types](./cli.md#stripping-types-tsv-strip)).

### npm

`strip_typescript(source, options?)` is in `@fuzdev/tsv-wasm` and the native `@fuzdev/tsv`. The
format-only and parse-only wasm packages don't have it. (It is the `strip` cargo feature of `tsv_wasm`
and `tsv_napi`, in each crate's default set, which those two packages build without.)

`options` takes `sourceType` as a format's does.

It returns a result instead of throwing for what it finds in the source, as every facade export does:
`{ok: true, code}` or `{ok: false, error}`. `error.kind` is one of:

- `'parse'`: the error `parse_typescript` returns for the goal the error belongs to.
- `'too_deep'`: a source past the depth limits, as a parse returns one.
- `'refused'`: TypeScript the strip cannot erase, under the kind a format's refusal has. It carries the
  `construct`, a one-line `message` and its `frame`, and the span as `start` / `end` /
  `loc: {start, end}`.

Argument misuse throws a `TypeError`, as on every export
([crates/tsv_wasm/CLAUDE.md §The npm Facade](../crates/tsv_wasm/CLAUDE.md#the-npm-facade-options--typed-returns)).

### Rust

- `tsv_ts::strip(source) -> Result<Stripped, StripError>` names no goal, so the source
  is read as a module, retried as a script if that fails ([§The parse goal](#the-parse-goal)).
- `tsv_ts::strip_with(source, StripOptions)` is exact under `StripOptions::goal`.

`Stripped.code` is an owned `String`, the source as is when nothing is type-only.

**Errors.** `StripError::Parse` carries the `Error`. `StripError::Refused { construct, error }` carries
the refused construct (`StripRefusedConstruct::as_str` is its snake_case wire name) and the refusal, an
`Error` of `ErrorKind::Refusal` whose span is the refused bytes. Either way `StripError::error` is a
`tsv_lang::Error`:

- `{:#}` renders it as the CLI prints it.
- `message()` gives its one line, and `span()` its byte span (a `Span`).
- `to_report()` splits it into message, frame and span, as the packages return it.

`tsv_ts::Error` implements `From<StripError>`, so `?` carries a strip's failure into `tsv_ts::Result`.

**With the import records.** `tsv_ts::strip_and_parse_imports(source) -> Result<(Stripped, Imports),
StripError>` (and `strip_and_parse_imports_with`) gives the strip and `parse_imports` from one parse and
one walk. Over a source the strip accepts, it returns exactly what the two return apart. Over one it
refuses, it returns the strip's error and no records. It is Rust only: no binding or CLI flag exposes it.
Plain `strip` collects no records.

**Memory.** Each of these parses into the thread's parked stores. The stores are parked back after the
call while they hold at most 1 MiB (the crate docs' §Memory). The bindings' warm per-thread stores reach
the same strip through the hidden `__private::strip_into(source, Option<Goal>, &mut stores)`.

## The parse goal

The strip reads the goal as `format` does, one rule for the two: a named goal (`sourceType`,
`--source-type` with `--content` / `--stdin`, `Some(goal)`) is exact, and with none named the
source is parsed as a **module, retried as a script** only if that fails — so a legacy
sloppy script (a `with` statement, a leading-zero literal, `await` as a name) strips, while
a module-valid source is never reinterpreted. A module the depth limit refuses is refused,
not retried ([cli.md §Recursion Depth](./cli.md#recursion-depth)): the limit is no verdict on
the grammar, and a script could succeed only by reading `await` as a name. When both attempts fail, the error reported
is the one `format` reports ([cli.md §Multi-File Formatting](./cli.md#multi-file-formatting)).
A CLI path whose extension settles the goal — `.mts`, a module by name — takes no retry;
`--source-type` beside a path is refused, as on `format`. With no goal named the result does
not say which grammar read the source, so a loader that runs the output names the goal it
will evaluate under (`sourceType`) rather than relying on the retry.

The output is JS at the goal the source was read at: a sloppy script strips to a sloppy
script. No verdict depends on the goal, except that a script's `with` body is one more lone
statement body: a statement blanked whole there becomes `;`, as under an `if`, where
ts-blank-space blanks an overload plain and hands the next statement to the `with`.

## The position invariant

Every surviving character keeps its line and its UTF-16 column, which is what an engine reports in a
stack trace.

- **A blanked character becomes one space per UTF-16 unit** (two for an astral character). UTF-16 offsets
  never move, and the output is never longer than the input. Byte offsets shift only after non-ASCII text
  inside a blanked range.
- **Every ECMAScript line terminator inside a blanked range is kept verbatim**: LF, CR (so CRLF), U+2028
  and U+2029. Node keeps them too, where ts-blank-space blanks U+2028 / U+2029 to a space.
- **A leading byte-order mark and a hashbang are kept**, and a type-free source comes back as the same
  string.

The only other bytes the strip writes are single `;`, `(` or `)` substitutions inside a blanked range.
Each goes where pure blanking would change the parse. A line break here is any
ECMAScript line terminator.

A `;` is written:

- at the start of a statement or member blanked whole, after JS that does not end in one
  (`let x = y⏎type T = 1⏎(z)`);
- for a statement blanked whole as the lone body of an `if`, a loop, a label or a `with`, always;
- in place of a statement-final `as` / `satisfies` (`let x = y as T⏎(z)`);
- in place of a kept member's first blanked modifier, before a computed key, a generator's `*` or a key
  named `in` / `instanceof` (`a = x⏎private in`);
- in place of the first blanked `?` / `!` or `:` of a field named `get`, `set` or `static` with no
  initializer (`get: T⏎foo() {}`);
- before a blanked overload signature statement, after a statement left open.

A parenthesis is moved:

- a `)` to the end of an arrow's blanked return type, when a line break precedes the `=>`;
- a `(` to the start of blanked type parameters, when a line break precedes the parameters' `(`.

The module doc of `crates/tsv_ts/src/strip/mod.rs` lists each case.

## Verdicts

**Blanked**: type annotations, return types, type parameters and arguments, `implements`
clauses; `as T` / `satisfies T`, non-null and definite-assignment `!`, optional `?`;
`type` and `interface` declarations, anything `declare`d, a namespace with no value member,
overload signatures, `import type` / `export type`, an inline `type` specifier with its
comma; `abstract` and `declare` class members and index signatures; the
`public` / `private` / `protected` / `readonly` / `abstract` / `override` / `declare`
modifiers on kept members; a leading `this` parameter. A declaration file (`.d.ts`) is no
special case: its `declare`d and type-only items blank, its value `import`s, `export … from`,
`export { … }` lists and `export default x` are kept, and `export =` / `import =` refuse — so
its output is not a module to run (`export as namespace N;` too is kept verbatim, as both
oracles keep it).

**Kept** (JS, with only the type syntax inside blanked): decorators, `accessor` fields, an
import whose braces only held `type` specifiers (`import {} from 'x'` still loads `'x'`, as
`verbatimModuleSyntax` specifies), an unmarked import used only as a type (eliding it would
need symbol resolution), and every comment outside a blanked range.

**Refused** — TypeScript that type blanking cannot erase: a construct with runtime semantics,
an assertion whose blanking would regroup its expression, or an abstract class where blanking
leaves a declaration no JS statement position takes. The strip refuses rather than
transforms, so the output is always the input with ranges blanked:

| `construct` | what |
|---|---|
| `enum` | a non-`declare` `enum`, `const enum` included |
| `value_namespace` | a non-`declare` `namespace` holding a value member |
| `parameter_property` | `constructor(public x)` and the other accessibility, `readonly` and `override` modifiers on a constructor parameter |
| `import_equals` | `import x = require('y')` / `import x = A.B` |
| `export_equals` | `export = x` |
| `type_assertion` | the angle-bracket assertion `<T>x` |
| `assertion_grouping` | an `as` / `satisfies` whose blanking would regroup the expression around it (`a + b as T / c`, `-a as T ** 2`) |
| `abstract_class_body` | an `abstract` class as the lone body of an `if` / `else`, a loop or a script's `with`, or as a labelled item (`if (a) abstract class C {}`, `l: abstract class C {}`) |

The first six are what TypeScript's `erasableSyntaxOnly` rejects, so code that type-checks
under it meets only the last two: a pair of parentheses keeps a grouping assertion
(`a + (b as T) / c`), and a pair of braces an abstract class body (`if (a) { abstract class C {} }`).
A refusal's span is the construct's (for a parameter property, its first modifier; for an
abstract class body, its `abstract` keyword).

**Assumed tsc-checked.** tsv's parser is permissive and defers static-semantic early errors
([conformance_tsc.md](./conformance_tsc.md)), so it accepts some value-bearing shapes tsc
rejects — a class field `declare x = 1` or `abstract x = 1`, `declare let a = 1`, a bodied
member of a `declare class`. Each is blanked whole, as ts-blank-space blanks it, so the
value is silently gone; refusing those is the diagnostics layer's job, not the strip's.
tsc also accepts a class declaration as the lone body of an `if`, a loop or a script's
`with`, or as a labelled item, which no JS grammar does; tsv's parser accepts only an
`abstract` one there (as acorn-typescript does), and the strip refuses it
(`abstract_class_body`) where both oracles blank its `abstract` and leave a class
declaration as the body. A `declare abstract class` there blanks whole to `;`, as every
`declare` statement there does (`l: declare const x: number;` to `l: ;`).

## Oracles

ts-blank-space is the expected-output oracle for every fixture and Node the second,
cross-checked (`npm run strip:fixtures:oracle`); the accepted disagreements with each —
line terminators tested beyond LF, U+2028 / U+2029 kept, Node's own substitution spellings —
are listed in [tests/fixtures_strip/README.md](../tests/fixtures_strip/README.md). On a `T!`
inside a would-be type-argument list (`f(a < b, c! > (d))`), tsv reads comparisons, as
acorn-typescript and Node do, while tsc and ts-blank-space read a generic call (tsc's checker
then rejects it, TS17019), and the stripped output follows tsv's reading
([conformance_svelte_ts.md §TypeScript Corrections](./conformance_svelte_ts.md#typescript-corrections),
"the non-null type"). The real-code
differential is `npm run strip:corpus` ([audits.md §Strip corpus](./audits.md#strip-corpus-differential-stripcorpus)),
and the two engines are held to each other by `npm run engines:audit`.

## Anti-features

- **No transforms** — no enum lowering, namespace flattening or parameter-property
  synthesis: a transform would move positions and need a sourcemap, a different product.
- **No configuration.**
- **No sourcemaps** — the invariant is what makes them unnecessary.
