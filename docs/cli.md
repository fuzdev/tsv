# CLI Architecture

The `tsv` command's contract and how it is built. Users and binding authors want the contract:
[§Binary Structure](#binary-structure) (every way `tsv` ships), [§Input Handling](#input-handling)
(inputs, languages and dialects, `--source-type`, parse errors, exit codes), [§Stripping types](#stripping-types-tsv-strip),
[§Recursion Depth](#recursion-depth) and [§Multi-File Formatting](#multi-file-formatting)
(discovery and ignore files). Contributors adding a command start at
[§Command Pattern](#command-pattern) and [§Shared Infrastructure](#shared-infrastructure).

## Command Pattern

The CLI uses [argh](https://crates.io/crates/argh) for declarative arg parsing:

- Each command is a `FromArgs` struct in its own module under `src/cli/commands/`
- `cli::TopLevel` holds a top-level `--version` switch plus the `Subcommand` enum; `main.rs` parses argv and dispatches, answering a bare `--version` itself ahead of argh (`cli::is_bare_version`) since the subcommand argh requires is not one, so a bare `tsv` gets argh's own required-subcommand error
- argh has no struct-flattening attribute, so the shared input fields (`--content`, `--stdin`, `--parser`, file path) are declared per command and assembled into `cli::input::InputArgs` for resolution

**Adding Commands**: Create `src/cli/commands/newcmd.rs` with a `FromArgs` struct and a `run()` method, declare it in `cli/commands/mod.rs`, and add a variant to `Subcommand` plus its `TopLevel::run` arm in `cli/mod.rs`. Its help is `help/newcmd.txt`, with a const and a `help_text` arm in `cli/mod.rs`; then run `npm run help:update`.

## Shared Infrastructure

`tsv_cli` exports CLI infrastructure as a library, reused by `tsv_debug` and the integration tests for consistent UX:

- Input handling (file, `--content`, `--stdin`) — `cli/input.rs`
- File/directory discovery with extension filter, gitignore-aware ignore evaluation (hierarchical `.gitignore`/`.formatignore`/`.prettierignore`), and the build-output heuristic fallback where no `.gitignore` is in scope (the per-entry verdicts from `tsv_discover`) — `cli/discover.rs`
- The thread stack reservation on every route and the `--jobs` ceiling (`sized_thread`, `run_on_sized_stack`, `clamp_worker_count`, over the library's `tsv_lang::STACK_SIZE` / `run_with_stack`) — `cli/stack.rs`
- The `--pretty` re-indenter (tab-indented form of the compact wire, no deserializer) — `json_utils.rs`

## Binary Structure

`tsv` ships in several forms. Each has the same commands (`parse`, `format` and `strip`, plus the
top-level `--version` switch), flags and exit codes. The differences are noted under each form.

- **npm, native (`@fuzdev/tsv`)**: each `@fuzdev/tsv-<triple>` platform package holds the production
  `tsv` binary, and `npx tsv` runs it. The native package therefore has this CLI's exact contract,
  real `--jobs` parallelism included. Arguments arrive as Node decodes them, so a non-UTF-8 argument
  arrives with U+FFFD in place of the invalid bytes ([§Paths in output](#paths-in-output)). Where the
  platform package has no binary, or the binary can't be started, the package falls back to the
  [JS mirror](#the-js-mirror), with a warning if a binary was there. Where the platform package itself is
  missing, the run fails with an error that says what to install.
- **npm, WASM (`@fuzdev/tsv-wasm`)**: the [JS mirror](#the-js-mirror), a Node program with this CLI's
  contract.
- **GitHub Release asset**: the same production binary, for use without npm (`curl` + `chmod +x`).
  Each [GitHub Release](https://github.com/fuzdev/tsv/releases) has one per platform package
  (`tsv-<triple>`, `tsv-win32-x64.exe`), beside a `SHA512SUMS` (`sha512sum -c`) and the binaries'
  third-party `NOTICE`. The release pulls each binary back from the npm registry, so an asset is
  byte-identical to the binary in its platform package. Every asset carries a build provenance
  attestation (`gh attestation verify <file> -R fuzdev/tsv`). The checksum file and the attestation
  are this channel's whole integrity story: it has no signed release log of its own.
- **`cargo binstall tsv_cli`**: the GitHub Release asset for the installing machine's Rust target.
  A target with no asset builds from source, as `cargo install` does, and never takes a third-party
  prebuilt. So does a musl target, although the release has a musl asset.
- **crates.io (`cargo install --locked tsv_cli`)**: the same source, built on the installing machine.
  This build runs slower than the prebuilt binary. A formatter panic in path mode is also handled
  differently: this build reports it as that file's error (exit 2), where the prebuilt binary aborts.
  A stack overflow aborts either way ([Recursion Depth](#recursion-depth)).

### How each form is built

The production binary is the `tsv_cli` crate: pure Rust, with no external tool dependencies.

**The prebuilt binary is profile-guided.** It is built from the `release` profile, trained on its own
target over the author's own code, and rebuilt with that training profile. The result is faster and
larger than a plain `release` build, and is gated to give byte-identical output to one
(`scripts/pgo/pgo.ts`). The N-API addon beside it is built the same way.

**A crates.io build takes cargo's default `release` profile**, since a workspace's `[profile]` tables
do not travel with a published crate. It has no LTO, no profile-guided pass, and `panic = "unwind"`,
which is why it can catch a formatter panic.

**The native npm package starts at a dispatcher**, `crates/tsv_napi/npm/bin.cjs`. Where Node's
`process.execve` throws on failure (26.1 and up, not on Windows), the binary replaces the dispatcher's
process. Elsewhere it runs as a child, and the dispatcher passes on its argv, stdio, and exit code or
signal death. The fallback is a copy of the JS mirror staged into the package.

**`cargo binstall` finds its asset through `tsv_cli`'s `[package.metadata.binstall]`**, which maps
each Rust target the release ships to that target's asset. The musl asset is left unmapped on purpose.
It links musl dynamically, and binstall also tries a musl target as a glibc host's fallback, where the
asset could not start.

### The JS mirror

`crates/tsv_wasm/npm/cli.js` is a hand-written Node mirror of this CLI's contract: subcommands, flags,
exit codes, output streams and traversal rules. A behavioral change to `format`, `parse` or `strip` in
either CLI must be mirrored in the other. It also goes in the CLI tests of `scripts/test_npm.ts` (WASM)
and `scripts/test_napi_npm.ts` (native). `strip`'s rows are in `scripts/strip_suite.ts`, which both
run.

**One source serves both engines.** `cli.js` imports its engine from `./index.js`, so the copy staged
into the native `@fuzdev/tsv` binds to the N-API engine with no adapter. A WASM worker takes the main
thread's compiled module through the package's `./worker` entry and recompiles nothing. An N-API worker
has no compiled module to inherit, so it loads the engine itself.

**Help comes from one set of files.** Both bins print the hand-written `crates/tsv_cli/help/*.txt` byte
for byte. The native one takes them through `include_str!`, and `cli.js` from a region generated from
the same files. `npm run help:update` rewrites that region, and a test in `tests/cli_tests`, in `check`,
holds it fresh. argh decides whether an argv asks for help: `--help` or `help`, wherever its grammar
reads one. `cli.js`'s `parse_argv` copies those rules.

**Both bins parse flags and their values alike.**

- A `--jobs` value is parsed as a Rust `usize` on one side and by a hand transcription of
  `usize::from_str` on the other (`usize_from_str`). Both take ASCII digits and an optional leading
  `+`, take nothing past `usize::MAX`, and refuse in `ParseIntError`'s own words.
  `scripts/test_napi_npm.ts`, the only place both bins exist at once, runs the accept/reject table
  through both.
- A repeated flag is handled by argh's grammar, which `parse_argv` transcribes. A second value for any
  value-taking flag (`--content`, `--parser`, `--source-type`, `--jobs`) is `duplicate values provided`
  on both. A repeated switch is fine on both, since argh counts them.

#### `--jobs` in the mirror

`--jobs` is real here too: path mode fans onto `node:worker_threads`, spawning `cli.js` as its own
worker. With no `--jobs` given, two **defaults** are smaller than the native CLI's:

- **When to pool at all.** A pool costs tens of milliseconds to bring up here, where the native pool's
  thread spawn is nearly free. So the run stays single-threaded until the in-scope file count clears a
  threshold. The point where a pool breaks even is measured per engine, and is lower on N-API than on
  WASM. Each shipped threshold sits above it, so a pool is only taken where it clearly pays.
- **How wide.** The native `min(logical, ceil(1.5 × physical))` assumes an idle machine. On the WASM
  engine, V8's own wasm tier-up is already using part of the machine before the first worker exists, so
  the pool peaks at half the physical cores and *regresses* past it. The N-API mirror has no compiler
  thread to compete with, and peaks at the physical core count.

**An explicit `--jobs N` is held to the native CLI's `4 × logical` ceiling**, with a warning on stderr
when it bites ([§Parallelism](#parallelism)). `cli.js` restates the native `clamp_worker_count` by hand,
with the same constant and the same message, so both refuse the same numbers.

The ceiling does a different job here than natively. A JS worker is a whole V8 isolate, with megabytes
resident on either engine, where the native thread's reservation is lazily committed and costs almost
nothing. An unbounded width on a large tree therefore runs out of *memory* long before the OS refuses a
thread, and ends in an OOM SIGKILL that can't be caught. Clamping the width to the file count bounds
nothing on exactly the trees large enough to matter. An explicit width is still the only way to compare
the pooled and single-threaded paths at a given size, which calibrating the defaults needed. Every size
that calibration uses is far under the ceiling on both CLIs.

**The logical count is Rust's `available_parallelism` on both sides**: the affinity mask capped by the
cgroup CPU quota. It sits under the ceiling and under both default widths. A JS runtime's
`availableParallelism()` can leave the quota out, as Node's does where `/proc/self/cgroup` lists a v1
controller first. So `cli.js` reads the quota itself (`cgroup_cpu_quota`, a transcription of std's).
Under a `--cpus` or `CPUQuota=` limit, every runtime then names the native CLI's ceiling rather than one
sized past the quota.

**`--content`, `--stdin`, `--list` and `--jobs 1` are single-threaded on both CLIs**, with two
exceptions:

- The native directory walk. `--list` runs it on a few threads, and with `--jobs 1` over a single
  directory root it runs beside the one worker.
- `--jobs 1` in `cli.js` over the N-API engine, which is a pool of one worker. A native overflow on the
  main thread is a `SIGSEGV` no catch survives, and only a pool worker carries the reserved stack
  ([§Recursion Depth](#recursion-depth)).

The parallel and single-threaded paths report identically: the same sorted stdout, summary and exit
code. The split is a cost decision, not a contract one.

### `tsv_debug`

`tsv_debug` is the development binary. It reuses `tsv_cli`'s infrastructure and reaches external tools
through a Node sidecar. Its full catalog is `cargo run -p tsv_debug -- --help` and
[audits.md](audits.md). The commands for a formatting question, with their traps, are in the root
[CLAUDE.md §Debug Tooling](../CLAUDE.md#debug-tooling). By family:

- **fixtures**: `fixture_init`, `fixtures_validate`, `fixtures_update*`, `fixtures_audit`
- **oracles**: `check`, `compare`, `ast_diff`, `canonical_parse`, `format_prettier`, `test262`,
  `tsc_conformance` (see [typechecker.md](typechecker.md))
- **standing audits**: `comment_audit`, `gap_audit`, `census_audit`, …
- **compiler harnesses**: `compile_*`, `canonical_compile`, `render_compare`
- **type strip**: `strip`, whose `--stdin` is the strip-corpus side
- **profiling and metrics**: `profile`, `json_profile`, `arena_stats`, `buffer_sizes`, `metrics`,
  `line_width`, `lex_diff`

### External Tools (via the Sidecar)

`tsv_debug` calls these external tools via a sidecar: Node processes running
`crates/tsv_debug/sidecar/sidecar.ts` in place. They are spawned lazily on first use, and bulk commands
spawn a small pool of them (see `crates/tsv_debug/CLAUDE.md`).

| tool | used by | purpose |
| --- | --- | --- |
| **prettier** + **prettier-plugin-svelte** | `compare`, `format_prettier`, fixture management | format code, compare outputs, validate formatter behavior |
| **svelte** | `canonical_parse`, `ast_diff`, fixture management | parse Svelte code with the official compiler |
| **acorn** + **@sveltejs/acorn-typescript** | `canonical_parse`, `ast_diff`, fixture management | parse TypeScript code (matches Svelte's TS parser), and a JS path by acorn, then acorn-typescript where acorn refuses it |

`crates/tsv_debug/sidecar/package.json` pins each version exactly and is the source of truth, so the
versions aren't repeated here. Its `package-lock.json` pins the whole tree. `benches/js/package.json`
pins the same versions for the bench harness: keep the two in sync (`npm run pins:audit` gates it).

## Input Handling

`parse`, `format` and `strip` each take input in one of three ways:

- **File path**: `command <file>`. The extension says how the file is read: `.svelte`, `.css`, `.js`
  `.mjs` `.cjs` as JS, and `.ts` `.mts` `.cts` as TypeScript. `format` takes any number of files and
  directories ([§Multi-File Formatting](#multi-file-formatting)), and refuses `--parser` beside them.
- **Content**: `command --content <string> --parser <type>`
- **Stdin**: `command --stdin --parser <type>`

`--content` and `--stdin` require `--parser svelte|typescript|js|css` (`ts` is an alias of
`typescript`). `strip` is the exception: it reads TypeScript alone, so it takes no `--parser`
([§Stripping types](#stripping-types-tsv-strip)).

**The three don't combine.** Any two of a file path, `--content` and `--stdin`, or all three, is a
usage error (exit 2): `Error: --content, --stdin and a file path are exclusive; give one`. Naming a
second could only mean the caller lost track of the first, so no input wins silently. The sentence is
the same on every command and both `tsv` bins. This check comes ahead of every other argument check (a
missing `--parser`, a `--source-type` value, `format`'s path-only `--jobs`/`--list`), and before
anything is read, so a refused `--stdin` never waits on its writer.

**`parse` reads one file**, and can be told how:

- **With `--parser`**, the file is read as that names, whatever its extension.
  `parse a.js --parser typescript` reads TypeScript, and `parse a.ts --parser js` reads JS.
- **Without it**, the extension must be one tsv handles. An unsupported one is an argument error, in
  the words `format <file>` uses. Without this check a `.md` would parse as TypeScript, since the
  dispatch behind a path has no unknown arm.
- **A directory** is refused by name, ahead of either case:
  `<dir>: is a directory (one file is expected)`. The read would otherwise fail under a message calling
  it a file.

`tsv_debug`'s single-input commands resolve through the same `InputArgs` as `parse`, so they read a
file, and refuse, in the same ways.

### Languages and dialects

A **language** is `svelte`, `typescript` or `css`: each has a parser and printer of its own.
`typescript` covers TypeScript and JS. The **dialect** says which of the two a source is read as, where
they give one text different meanings: `f(a<b, c>(d))` is two comparisons in JS and one generic call in
TypeScript. The dialect is no check that a source is JS: type annotations are still accepted.

- The CLIs spell the two as one value, `--parser svelte|typescript|js|css`. `js` is the
  `typescript` language in its JS dialect, and `typescript` the same in its TypeScript one.
- The npm packages, the Rust options and the C ABI have a function per language, and take a
  `dialect` (`'js'` or `'ts'`, TypeScript where it isn't given) on `typescript`'s.
- A Svelte document's own `lang` names its scripts' dialect.

`strip` takes no `--parser`, since it reads TypeScript: a JS source has no types to strip.

In `tsv_debug`, `compare`, `format_prettier`, `canonical_parse` and `ast_diff` take `--parser js`. The
first two read the oracle's side with Prettier's `babel` parser, which rejects a type annotation. The
other two use acorn, and acorn-typescript where acorn rejects the source. acorn-typescript reads all of
it as TypeScript, so on a source holding both an annotation and a text the dialects read apart,
`ast_diff` can report a difference that is the oracle's own. `fixture_init` refuses `js`, since no
fixture input is JS.

### `--source-type` is a grammar input, not a style setting

`parse`, `format` and `strip` take `--source-type script|module`, which selects the parse goal for
TypeScript and JS. The values are ESTree's own spelling, the ones the wire's `Program.sourceType`
carries.

- **At `script`**, `await` is an ordinary identifier. `import`/`export` declarations, `import.meta` and
  a top-level `for await` are errors, except that a TypeScript namespace body keeps its
  `import`/`export`.
- **Unset**, `parse` uses `module`. `format` and `strip` use `module` too, **retried as `script`** if
  that parse fails ([§How each file is read](#how-each-file-is-read)).
- **For a Svelte or CSS input** it is an error, as on every JS binding, never a silent drop. The C FFI
  alone accepts its module code `0` on every language, as the neutral value of a required `u32`, and
  rejects the script code there. `tsv_ffi`'s `lib.rs` states that carve-out.
- **Beside a path**, `parse` honors it. In `format` and `strip` it is a usage error (exit 2), since
  there a path's goal is its extension's, and Svelte and CSS files have no goal at all.
- **It is independent of `--parser`**: a module or a script is written in either of `typescript` and
  `js`.

**The goal does not decide strictness.** Module code is strict, and Script code is strict only once a
`"use strict"` directive prologue says so. Three constructs follow strictness rather than the goal: a
`with` statement, a leading-zero numeric literal (`010`, `08`) and a legacy string escape (`'\7'`,
`'\8'`). All three parse in a sloppy script and are syntax errors in strict code. See
[CLAUDE.md §Strictness](../CLAUDE.md#strictness-module-strict-script-by-directive) for strictness, and
[conformance_test262.md §Module Strict, Script by Directive](./conformance_test262.md#design-decision-module-strict-script-by-directive-annex-b-out)
for the goal axis itself.

**The flag is no exception to tsv's being non-configurable** ("no config files, CLI flags, or runtime
options", [CLAUDE.md §Configuration](../CLAUDE.md#configuration)), because that contract governs
**style**. The flag selects which grammar symbol the parse starts from. ecma262 gives `ParseScript` and
`ParseModule` as two separate entry points over the same text, so a script is not a module with a
setting flipped. No `--source-type` value changes how anything is printed.

The bindings have the same axis as the `sourceType` option (`tsv_wasm`, `@fuzdev/tsv`) and the C-ABI
source-type code (`tsv_ffi`). JS or TypeScript is a grammar input for the same reason: `--parser js`
here, and the `dialect` option or the C-ABI dialect code on the bindings. None of them has a style knob
either.

### `tsv parse` output

`parse` prints the AST as JSON. By default this is the span-only wire every binding emits: each node has
`start`/`end` offsets but no `loc` (line/column) object, and Svelte's has no `name_loc` either. `loc` is
derivable from the offsets plus the source, so a consumer that has the source loses nothing.

**`--locations` adds `loc`**, as acorn's `locations: true` does:

- It holds the line (1-based) and column (0-based, UTF-16 code units) of the object's own `start`/`end`.
- It is on every object that carries those offsets. That includes CSS's, which `parseCss` itself leaves
  bare.
- Lines follow the document's line rule: ECMAScript's terminators for TypeScript, and LF alone for CSS
  and for Svelte and everything in it.
- It composes with `--source-type`, which drives the parser where `--locations` drives the writer.

**`--pretty`** indents the JSON with tabs.

The JS mirror prints the same bytes as the native CLI, with and without either flag. The package suite
holds the two bins to it, on the deepest tree the parser accepts too. The two produce the JSON
differently:

- **Native**: the Rust writer emits it directly. Its `loc` emitter is used by no other product surface.
- **Mirror** (`npm/cli.js`): `JSON.stringify` of the tree the packages' `parse_<lang>` decodes from the
  engine's tape. The tree holds two values JSON cannot, acorn's own: a regex literal's `RegExp` and a
  BigInt literal's `bigint` (docs/tape_format.md §The JS values JSON cannot hold). They are spelled as
  the wire spells them, `{}` and the digits. A tree too deep for `JSON.stringify`'s recursion on the JS
  stack is serialized from an explicit stack instead. For `--locations`, the packages'
  `{locations: true}` builds each `loc` right after `end` and each Svelte `name_loc` right after `name`,
  as the native writer does.

Implemented in `tsv_cli/src/cli/input.rs` (the input) and `tsv_cli/src/cli/commands/parse.rs`.

### Parse errors

A source that does not parse is reported as a message, a located line and a caret:

```
Parse error: Expected identifier or destructuring pattern, found '='
2:7 const = ;
          ^ here
```

`parse`, `strip` and `format --content`/`--stdin` print it after `Parse error: `. A path-mode `format`
prints it after `error: <path>: `.

**The header, `line:col`**, is the error's point in the **wire's coordinates**: the `loc` a node there
would carry under `--locations` (above), except that the column is printed 1-based. The line is counted
under the document's line rule and the column in UTF-16 code units. A leading byte-order mark counts on
line 1 for TypeScript and not for Svelte and CSS, as in their wires.

**The excerpt** is a display line. It ends at any ECMAScript terminator whatever the language, since a
raw CR, U+2028 or U+2029 printed mid-line garbles the text the caret points into. It never echoes a
leading byte-order mark, in any language. Where the line reaches more than 120 characters either side of
the error's character, as in minified code or a generated bundle, it is cut to that window and each cut
end is marked with a `…`. The header still prints the true point.

**The caret** sits under the error's character even where the header's UTF-16 column and the screen
column differ. It is padded by the display width of what the excerpt prints ahead of it, with a tab
echoed as a tab.

**`format` and `parse` print the same text for the same error.** `format` parses the CR-folded text
([CLAUDE.md §Line Terminators](../CLAUDE.md#line-terminators-parse-preserves-format-folds)), and maps the
error back onto the file's own bytes before printing it. They can still report different *errors*. With
no `--source-type`, a TypeScript `format` retries a failed module parse as a script
([§How each file is read](#how-each-file-is-read)) and can report the script attempt's error, where
`parse` reports the module's. At one goal the two agree.

**In the packages** the text is the same, split in two on the `{kind: 'parse'}` error the facade returns
(`{kind: 'too_deep'}` for a [depth refusal](#the-depth-limits)). `message` is the first line, and `frame`
is the header, excerpt and caret lines, so `` `${message}\n${frame}` `` is the whole. A
`start` / `end` / `loc` span over the same point comes beside them (`crates/tsv_wasm/npm/api.js`). In
Rust the text is `tsv_lang`'s `Error` in its full (`{:#}`) form, and `Error::message` is the first line.

#### Errors that are not parse errors

Two errors print after `Error: ` rather than `Parse error: ` on a single input. A path-mode `format`
names the file either way. (`strip`'s own refusal is in [§Stripping types](#stripping-types-tsv-strip).)

- **A source over the 4 GiB size cap**, which is what the parsers' `u32` offsets can index.
- **A `format` refusal**: a Svelte document with a lone CR (not part of a CRLF) inside a `//` comment
  between a tag's attributes, where comment text follows the CR. The message names the CR's `line:col`.
  `parse` accepts the same bytes.

`format` refuses because Svelte ends that comment at LF alone, so the CR is comment text. The format
path's CR fold would end the comment there and print the rest of its line as markup. A CR with only
whitespace after it, as in a doubled `CR CR LF` ending, ends the comment where the fold does, and
formats. A document whose own bytes do not parse reports that parse error first, exactly as `parse`
does.

A refusal is a per-file error (exit 2) like any other. In the packages it is a returned
`{kind: 'refused', message, frame, start, end, loc}` error spanning the CR, rather than a
`kind: 'parse'` one (`tsv_svelte::__private::parse_folded`).

The native bin tells these two from a parse error by `Error::kind`, which is `TooLarge` or `Refusal`
rather than `Syntax` or `TooDeep` (`cli::out::exit_with_parse_error`). `cli.js` tells them by the facade:
the size cap throws, and a refusal is a returned error of `kind` `'refused'`.

### `tsv parse` exit codes

`parse` exits as `grep` does: with a verdict on the input, or with trouble running.

- **0**: parsed; the wire is on stdout.
- **1**: the input does not parse. This is every error the parse itself returns: a syntax error or a
  depth refusal (`Parse error: …`, above), and a source over the size cap (`Error: …`).
- **2**: the command could not run. The causes are:
  - a malformed command line, as for every command;
  - no input, or more than one;
  - a `--content`/`--stdin` without `--parser`;
  - a `--source-type` naming neither of its values, or given for Svelte or CSS;
  - a directory, or an unsupported extension;
  - a file or stdin that cannot be read or is not UTF-8.

`format` and `strip` report the same parse failures as 2, their error code, because each spends 1 on a
verdict of its own (would change, refused). The usage and read errors are 2 in all three. A closed
stdout changes none of these ([§Piped output](#piped-output)).

The JS mirror (`npm/cli.js`) answers every row alike, and adds two for limits the native bin does not
meet:

- **1** for a trap or stack overflow inside the engine. That is the input's nesting, so it is a failed
  parse, as the native depth refusal is.
- **2** for an output past the JS string ceiling: Node's `ERR_STRING_TOO_LONG` decoding the engine's
  wire, or V8's `Invalid string length`. That is no verdict on the input. The native bin writes and
  re-indents the wire's bytes without reading them back, so it has no such ceiling.

Implemented in `tsv_cli/src/cli/commands/parse.rs`

## Stripping types (`tsv strip`)

`tsv strip` runs the type strip ([strip.md](./strip.md)) on **one** input — a file path,
`--content`, or `--stdin` — and prints the JS to stdout byte for byte: no newline appended,
every line terminator, a leading BOM and a hashbang kept. The file is never written. It
takes no `--parser` (the strip is TypeScript's), and a file path's extension must be one of
`.ts` `.mts` `.cts` (a `.svelte.ts` rune module and a `.d.ts` are `.ts`) — anything else is
an argument error naming that list (`tsv_discover::unstrippable_extension_error`), as is
a directory. A JS path (`.js` `.mjs` `.cjs`) is refused with a reason of its own
(`a JS file has no types to strip`) rather than read as TypeScript, where
`f(a < b, c > (d))` is a generic call whose type arguments the strip would blank and
JS reads two comparisons. The goal is `format`'s
([strip.md §The parse goal](./strip.md#the-parse-goal)): unset, a module retried as a
script; `--source-type script|module` names it exactly for `--content` / `--stdin` (a value
naming neither is a usage error), and beside a path it is refused in `format`'s words, since
a path's goal is its extension's — a `.mts` a module with no retry, a `.ts` / `.cts` the
fallback.
Naming more than one input is refused as on every command
([§Input Handling](#input-handling)). Every argument is graded before anything is read, so a
refused `--stdin` never waits on its writer.

Exit codes — the `format` scheme, with "would change" read as "refused":

- **0** — stripped (printed, or with `--check` nothing written to stdout);
- **1** — refused: the source holds TypeScript the strip cannot erase. stderr is
  `Error: cannot strip <the construct>` over the `line:col` header, line and caret of the
  refused span's start, in the same coordinates a parse error prints;
- **2** — a parse error (`Parse error: …`, the text `tsv format --content` prints for the same
  source and goal — with none named, the error of the reading it belongs to, per
  [§Multi-File Formatting](#multi-file-formatting)), a read error, invalid UTF-8, a source over
  the size cap, or a usage error.

`--check` prints nothing on stdout and keeps the same codes (a refusal still exits 1 and
says why on stderr), so CI can ask whether a file strips. argh's own flag-parsing refusals
exit 2 too, as a malformed command line does for every command. One input per run: several
paths are argh's `Unrecognized argument`. The JS mirror (`npm/cli.js`) answers every row alike,
byte for byte (`scripts/strip_suite.ts`, held to the native binary by
`scripts/test_napi_npm.ts`).

Implemented in `tsv_cli/src/cli/commands/strip.rs`

## Recursion Depth

The parser, the wire-JSON writers, the printers and the type strip all recurse over the
tree, and a stack overflow is not a catchable panic: no `catch_unwind` and no panic
contract can turn it into a per-file error. Natively it aborts the process (exit 134 on
Unix for the CLI; a bare `SIGSEGV` with no message for a Node or Deno process holding the
N-API addon or the FFI library, since Rust's guard-page handler is installed by its
runtime startup, which a library loaded into a host never runs), and a directory format
that dies that way has already rewritten files it never got to report. In WASM it traps,
and the trap strands the instance (below). So **the parsers bound the depth of the tree
they build**, and refuse a deeper input with a syntax error before any walk sees it.

### The depth limits

Two counts, both in `tsv_lang` (`NESTING_LIMIT`, `SPINE_LIMIT`), because no single
counter bounds both shapes a walk recurses through:

- **Nesting, at most 256 wire levels.** The parsers' own recursion, counted where the
  grammar recurses: each step charges **at least** the wire-JSON nodes it puts on the path
  from the root — one for a paren, an array, a call's arguments, a computed member, a
  template's `${` (a tagged template's quasi one more), an operator's operand, an
  assignment's right side, a conditional's branch, a unary operand, a `new`'s callee, a
  spread, a statement, a class expression, a parameter (a type-member signature's is paid
  for by its list's level, the signature's own being the member's), a parameter property's
  binding (its decorators sit on that binding, a level below a plain parameter's), a rest
  parameter's pattern (in any parameter list but a type member's signature the parens'
  level pays for it, since no wire node stands for them), a shorthand property's default
  (`{ a = d }`, the `AssignmentPattern` a pattern reads it as), a declarator, a `for`
  head's declaration, a `catch` clause, an
  enum member, a decorator, a declaration under its `export`, a tuple element (a named
  one's type one more), a conditional type's extends type and branches,
  an arrow's concise body; two for an object literal (the object and its `Property`), a
  type argument (the `TSTypeParameterInstantiation` and the argument), a function type's
  parameter (the function type and the parameter), an index signature's parameter type
  (the parameter and its `TSTypeAnnotation`), a type predicate's type, a mapped type's
  constraint, a template literal type's span, a `{@const}`'s binding and init (the
  `VariableDeclaration` and its `VariableDeclarator`), a Svelte element or block (the node
  and its `Fragment`), a CSS rule or at-rule (the node and its `Block`); three for a
  function expression's or an arrow function's block body, whatever the arrow's head. An
  arrow's bare parameter (`a => …`) is charged as the format writes it, in a pair: the
  parameter and the pair, a step that returns before the body. A step
  can charge more than its nodes — a list's own level where its first element's node
  already counts one, a parameter list's level beside a declaration's — but never fewer:
  `tests/depth_limit.rs` checks, for every shape it generates, that no path through the
  accepted input's wire nests past the limit, and for the calibrated shapes that it sits at
  it. An assignment over a target other than a bare name (`a[k] = x`, `({ [k]: a } = x)`)
  is one more level, found only once its `=` is read, when the target is already parsed:
  it raises the deepest nesting its frame has reached to the deepest the frame had reached
  by the end of the target, plus one, which every check after it charges, as it charges a
  printer's pairs (below). The right side, parsed after the target, is not under that
  level, so a right-nested chain of them (`a.b = c.d = …`) is charged its own depth, as
  any other nesting is. An
  optional chain's `ChainExpression` is the one wire node no walk recurses through
  (the wire writer emits it inline, and no other walk's tree holds it), so it is charged
  nothing. A CSS declaration value is a string on the wire but a tree to the
  printer, so its functions and parenthesized groups are counted too, one level each, as
  the value parser enters them — which counts what every walk of the value recurses
  through, an unquoted `url(`'s interior parens included, though the lexer reads that
  url-token whole.
- **Spine, at most 6,000 units.** The chains the parsers build *iteratively*, without
  recursing — a binary or logical operator chain (`a + b + c` nests to the left), a member
  / call / non-null / tagged-template / instantiation / `as` / `satisfies` chain, a type's
  `[]` suffixes, a qualified name — and the other nodes that wrap an operand parsed before
  the parser knew it was one: a conditional's test, a sequence's first expression, a
  conditional type's check type, a tuple element's `?`. Each repetition of one of those is
  a level no nesting count can see coming (`((a ? b : c) ? d : e)` nests a conditional per
  paren), so it is counted as a link. Their parse costs no stack, and neither do the walks
  that iterate a spine rather than recurse down it — every walk over an operator chain
  (the wire writers, the printers' chain collectors, the type strip), the wire writers
  over a member, call and non-null chain, the printer's questions about one and its
  member-chain flattening of one past its first few links, and the type strip over any expression chain
  (member, call, non-null, tagged-template, instantiation, `as` / `satisfies`) past its
  first few links — but every other walk recurses down the spine, so a flat chain needs a
  bound of its own; a nesting count never sees one. A link counts the units its walks
  spend stack for: one for an operator, a qualified name's `.`, a member access, a call or
  an instantiation; two for a non-null assertion; eight for an assertion; five for a
  type's `[]` or `[K]`, a conditional type's check type or a tuple element's `?`;
  fourteen for a tagged template; and ten for a conditional's test, a sequence's first
  expression, and a link whose walk **re-enters the expression printer**
  for its operand rather than continuing the chain it is printing. Which links
  re-enter is the printer's own answer, asked of the same predicates the printer decides
  by, so the price follows the walk: an operator whose left operand the binary-chain
  printer does not flatten into its chain (`a == b == c`, `a * b / c`, `a % b % c`,
  `a << b << c`, `a && b || c`, every `in` in a `for` header's init, an operator over an
  `as` / `satisfies`); a call on a call, through any run of `!` and instantiations
  (`f()()`, `f()!!()`, `f()<T>()`); a link over a tagged template, which the member-chain
  printer takes for its chain's base; and a member or `!` over a call the printer prints
  whole — a curried call on a member chain, or a call whose sole argument is a multi-line
  template — and that call itself. The fixed units are set by the build that spends the
  most on the link, over every build the contract covers, and graded by the gate below,
  which generates every pair of link kinds and a seeded sample of triples, rather than
  trusting a list. The re-entry, assertion and type-suffix weights keep about a quarter over
  the smallest one at which every leg holds its margin, and the WASM engine sets them: the
  re-entry weight by its shadow stack once V8 has tiered the walks up, an assertion's by
  that shadow stack in either tier, a type suffix's by the engine's own stack once tiered
  up. A non-null assertion's is the smallest a debug build holds, above a subscript's: a
  run of `!`, each with a block comment in its gap (`a!/*c*/!/*c*/`), is printed
  iteratively, so its links stay plain non-null assertions, but its doc nests a level per
  link, so the doc walks pay for it: the
  renderer and its fits walk run on explicit stacks, the flattening walk (`remove_lines` /
  `atomize`, which the template printer runs over an interpolation) recurses a few dozen
  doc levels and walks the rest on one too, and `will_break` walks nothing: each node's
  layout cell is computed from its children's when it is built.

**The spine count bounds every root-to-leaf path, not one chain.** A path can pass
several chains (a chain whose leaf holds another, `(a + … + a) + a + …`), and the leaf is
parsed before the chain over it is known, so the count runs over frames: within a frame
every link adds up, and a closed frame hands its count up as the greater of it and its
siblings'. Frames open where siblings can run long — the statements of a list, the
operands of an operator chain, and the elements of every other list (array and object
elements, call arguments, sequences, declarators, class and type members, union and
intersection constituents, switch cases, enum members, parameters, type parameters and
type arguments, tuple elements, function-type parameters, heritage lists, and a template
literal's interpolations) — once the count has run past a few dozen units or a list past
eight elements, so short code pays nothing for them. The count is exact for
a lone chain and loose by at most those few dozen units elsewhere: a long list of short
chains (a data table, a minified file) is charged one element's chains, never their total. **Nesting is charged against the spine too**, at
15 units a level: each limit alone fits the stack, but a chain at its limit whose leaf is
nested to its limit costs both walks' stack at once, which neither limit sees. A link is
checked with the deepest nesting its frame has reached charged on top (at least 32 levels,
below which the count is not tracked), so a flat chain at shallow nesting gets 5,520 units.
The deepest nesting is framed as the count is — per statement, and per element of a long
list — so a chain is charged the nesting of its own paths, never a sibling's, and whether
a document parses does not depend on the order of its statements.

**Two tiers, one verdict.** Pricing a link as its walks do means asking the printer's own
predicates and walking down the chain, which real code never needs: it sits far below
both limits. So a TypeScript parse first counts in a cheap tier that charges every link
the printer may price at the most that link can cost and opens no frame a count's length
decides — a count never below the exact one, so whatever it accepts, the exact count
accepts too, built the same. Any depth refusal in the cheap tier, even one a speculative
parse rewound past, runs the whole parse again with the exact count, and that parse's
verdict, tree and error position are the ones reported. Only input near a limit pays for
the second parse.

**The count runs document-wide.** A Svelte template expression, a `<script>` or a
`<style>` starts its own count at the depth of the markup around it (the embedded entry
points take that depth, `IslandHost::nesting`), so an expression deep in the markup has what the
markup left of the 256 levels, not all of them. A `<script>` or `<style>` nested inside the markup is raw text to the parser and
is parsed by the printer, from the depth of the deepest one; a body past the budget keeps
its author's bytes.

**The pairs the printer adds are charged as nesting.** A format writes grouping parens,
and argument lists, the source does not hold — `(a == b) == c`, `-(-a)`, `f((a = b))`,
`new A()`, `keyof (keyof T)` — and in the output each one is a level of nesting, which the
output's own parse counts. So the parse charges every such pair as it reads the input, at
the node the printer writes it around, asked of the printer's own predicates where it has
one:

- **an operand's position**: a binary's operand (the clarity pairs, the non-flattening
  chains, a function dividend), an `as` / `satisfies` operand (`async` included), a unary,
  prefix update, `await` or angle-bracket cast's operand, a spread's argument, a numeric
  literal a member access reads (`(1).a`), a function expression a chain calls or tags, an
  instantiation instantiated again (`(f<T>)<U>`), a class heritage, a `new` callee, a
  conditional's test and branches (`(a ?? b) ? (c as T) : d`, a consequent that is itself
  a conditional), an arrow's body (a conditional, a decorated class), and a decorator's
  expression where the bare decorator grammar cannot spell it (`@a!(…)` prints
  `@(a!(…))`; asked of the printer's own predicate, and counted only where the author's
  pair does not wrap the whole expression — a pair around a callee alone, `@(a!)(…)`,
  holds less than the printer's);
- **a node that takes a pair wherever it stands**: an assignment used as a value
  (everywhere but a statement's expression, a `for` header's own clause and another
  assignment's right side — a right side that becomes a destructuring default once the
  `=` after its pattern is read takes one again, `[a = (b = c)] = x`), a sequence (everywhere but a `for` header's init and update),
  and every `in` binary in a `for` header's init;
- **a shell or list the printer writes**: an angle-bracket cast's break shell
  (`<T>(⏎	x⏎)`), a unary's comment holder (`!(/* c */ x)`), a `return` / `throw` argument
  that is a binary chain (`return (⏎	a &&⏎	b⏎)`), an argument-less `new`'s argument
  list, a bare arrow parameter's pair (`a => …` prints `(a) => …`), a `let` heading a
  `for`-in head;
- **types**: a type operator over a type operator or an `infer`, a union or intersection
  member that binds looser than its neighbours (`(A & B) | C`), an array element or
  indexed access's object (`(typeof a)[]`, `(-1)[]`), an optional tuple element
  (`[(A | B)?]`), a union element of a tuple, a conditional true branch, a conditional
  type-parameter constraint, and an arrow's function return type.

The count at a node is the pairs the printer may write there, less the pairs the author
wrote: what the printer writes is a function of the tree and its comments, which a format
keeps, so on the output — whose pairs are the ones the printer wrote — the count is none,
and the reparse counts no more than the parse did. A pair is counted in the frame of its
node, against the nesting limit with the frame's deepest nesting under it, and against the
spine limit with the frame's links beside it. The frames open where they would for the
output, since no frame decision reads the pairs, so **the output of an accepted input
parses again**. `tests/depth_limit.rs` grades that — with the output being its own format —
for every shape it generates, a prefix-operator alphabet among them that nests every
prefix operator over every other, bare and commented, so a site the parse does not charge
fails the gate. The cost is a lower limit wherever the printer parenthesizes link by link:
an `==`, `%` or `<<` chain ends below the nesting limit's 256 operators — the 32 levels
every chain is charged come off it first — rather than near the spine limit, and a run of
`- - -` or of `<T>` casts at a half or a third of the 256 levels.

The refusal is an ordinary syntax error at the token where the count tripped (`Nesting
exceeds tsv's depth limit of 256 wire levels`, `Chain of operators, member accesses, calls,
assertions or type suffixes exceeds tsv's length limit` — no number, since the spine limit
counts weighted units with the nesting charged on top, which no count of links names; a
CSS value's at the `(` that passes the limit): `parse` and `format` report it like any other,
and its `Error::kind` (`ErrorKind::TooDeep`) tells it apart — as the npm packages' `kind:
'too_deep'` does, from every export, where both bins print it as a parse error. A speculative parse that meets it hands it
back rather than trying the other reading, since that reading would be chosen for the
stack's sake, not the grammar's — and for the same reason a format's module goal refused by
it is not retried as a script, which could only succeed by reading `await` as a name. It is a deliberate over-rejection — every canonical
parser accepts deeper input, up to its own stack
([conformance_tsc.md §The reject-vs-defer line](./conformance_tsc.md#the-reject-vs-defer-line),
[conformance_svelte.md §Depth Limits](./conformance_svelte.md#depth-limits)) — set above
every input the conformance gates parse, the decision both limits rest on: the deepest
nesting is tsc's `parsingDeepParenthensizedExpression.ts` at 137 counted levels, the
longest spine tsc's two `binderBinaryExpressionStress` files, whose 4,953 operators come
to 5,440 units with the nesting charge.

### The stack contract

**Every walk of an accepted tree fits a 2 MiB thread in an optimized build, and a 16 MiB
thread in a debug one.** `tests/depth_limit.rs` holds the contract: for every shape the
limits count — each TypeScript expression, statement and type shape, the flat chains, CSS
rules, at-rules, selectors and value parens, Svelte elements, blocks and islands, the two
counts at once, a **catalog of grammar positions** (positions that hold an
expression, a statement, a type, a pattern, a member or a selector which can hold the
position again, each nested in itself — a position the catalog lacks is one the gate cannot see), and a **generated sweep** of every ordered pair, and a seeded sample of
triples, over the whole link alphabet (every chain link kind and every binary operator)
behind each of a set of heads, with the same links again with comments in their gaps; the prefix
alphabet: every prefix operator over every other, bare and with a comment in its gap, over
operands ending in each link and as each binary operator's operand, and over an authored
pair in each commented form; and the decorators: a class nested in a decorator's argument
on a class expression, a member and a parameter, behind every callee shape and inside
every payload (a spread, an assertion, a `!`, a member) — it generates
the deepest accepted input, checks that no path through its wire passes either limit (the
count charges at least what the walks recurse through, so a construct the parse leaves
uncounted fails here, whatever its stack), runs parse, both wire writers (span-only and
`loc`), format and the type strip on a thread nine tenths of the contract's size, checks
that the format's output parses again and is its own format, and that one level more is
refused. In an optimized build, a flat chain — thousands of links under a shallow wire —
runs its walks again on a thread a small fraction of the contract's, since no walk may
spend a frame per spine link ([below](#the-other-surfaces)): a recursion down the spine
whose frames add up past that thread fails there natively, where the contract's thread
still fits it. The flat array, indexed-access and qualified-name type chains are also built
where a group measures their doc (a type argument), so a printer that nests a doc level per
link fails there, in the doc's own layout walks; the commented non-null run, already
measured at an assignment, is built at a call argument too. An overflow aborts the test
binary. The tenth kept in hand is the minimum margin the gate enforces: a frame that grows
fails the gate while every accepted input still fits the contract. Frame sizes move with
every printer change, and differ between optimizations by more than that margin, so the
gate runs in each world it speaks for: `npm run test:depth:napi` in the shipped
binaries' optimization (the `napi` profile, gating every release in publish.ts and every
push in CI's `artifacts` job) over the whole sweep, but without the profile guidance the
published pair is built with — no test build can carry that profile, whose functions are
named by a build hash the test graph's other features change — `npm run test:depth` in `npm run check`'s
`corpus` world over a smaller one — the pairs behind two of the heads, a smaller triple
sample, every commented link, the bare prefix pairs, a sample of the rest of the prefix
alphabet and of the decorators — and a plain `cargo test` against the debug contract, over the
named shapes and a fixed stride of that smaller sweep. The profile-guided addon that ships
is graded as the binary itself: the release workflow, on every platform row, and
`npm run build:pgo` run the whole sweep's shapes at the same depths through the staged
addon on a `worker_threads` worker whose stack is the contract's less the tenth
(`scripts/pgo/addon_depth.ts`), after a control pass on a far smaller thread has
overflowed — the setting shrinks the thread below what the deepest shape needs, so it is a
live limit. That the gate's thread is no larger than asked is the platform's rule: pthread
sizes it to the request (Linux, macOS); on Windows the request is the thread's commit and
its reserve the running node.exe's own unless the commit is not smaller (then the commit
rounded up to a MiB), so each pass runs under its own scratch copy of node.exe whose PE
stack reserve sits just above that pass's request — each thread is that reserve, within
64 KiB of its page-rounded request, so the gate grades at nearly the tenth margin there — and the run
reads each reserve back to print both threads. Where that still cannot grade — a copy
does not start, the gate's thread would exceed the contract, or the control survives on
a thread the reserve rather than its request sized — the `win32-x64` row's profile-guided
addon is graded by the plain-profile native gate (`test:depth:napi`'s run) instead, which
says so in its log and as a workflow warning. A surviving control anywhere else fails the gate. `npm run test:depth:wasm` runs the
whole sweep's shapes at the same depths through the WASM package on a Node main thread
(below), in CI's `artifacts` job and publish's artifact validation.

**A consumer's debug tests sit below the debug contract.** Rust's test harness runs each
test on a 2 MiB thread, so `cargo test` over code that hands tsv its deepest accepted
input can overflow in a debug build. Each language crate re-exports a helper for exactly
this: `run_with_stack(f)` (`tsv_ts::run_with_stack`, and the same item from `tsv_css` and
`tsv_svelte`) runs `f` on a scoped thread reserving `STACK_SIZE` (32 MiB, twice the debug
contract), so `f` may borrow, and returns its value; it fails only when the OS refuses the
thread, and a panic in `f` resumes on the caller, so a test's assertion fails as it would
inline. Any thread of your own that runs tsv on input it does not control can take it the
same way, or reserve `STACK_SIZE` itself. Two alternatives need no code: raise the test
threads' stack to the debug contract with `RUST_MIN_STACK=16777216`, or build tsv optimized
in the dev profile (`[profile.dev.package.tsv_ts] opt-level = 2`, and the same for
`tsv_lang`, `tsv_css` and `tsv_svelte`), which keeps a dev build's checks and brings its
frames within the optimized contract's 2 MiB — the harness's own default.

### The CLI's stack reservation

`main` runs the whole subcommand on a thread with `STACK_SIZE` reserved (32 MiB — the
constant lives in `tsv_lang`, re-exported by each language crate beside `run_with_stack`,
which the CLI's `cli/stack.rs` builds on), and the format workers reserve the same, so the
stack is a property of tsv rather than of the route, the host and the platform: inherited,
the main thread's stack is the process `RLIMIT_STACK` on Unix — commonly 8 MiB, but
whatever the machine says — and **1 MiB on Windows**, where the linker writes it into the
executable header,
below the contract; a spawned thread takes Rust's 2 MiB. The reservation also keeps a
debug build of the CLI above its contract, and it names the threads (`tsv`,
`tsv-format`), because the runtime's `thread '<name>' has overflowed its stack` line is
the one diagnostic an overflow leaves. A reservation is address space, not memory: pages
commit lazily. Where the library's helper reports a refused spawn as an error, the CLI
warns and runs the subcommand on the inherited stack rather than failing the run, and it
answers a panic that reaches the top with exit 101.

**The wire has no reader ceiling of its own.** `tsv parse --pretty` re-indents the compact
wire bytes in one linear pass (`json_utils::indent_json_with_tabs`) rather than reading
them back into a tree, so it reads whatever the parser accepts; fixture
[`typescript/expressions/objects/nested_deep`](../tests/fixtures/typescript/expressions/objects/nested_deep/)
pins the pipeline past `serde_json`'s default recursion limit of 128 JSON levels. The
one reader of the wire left is `tsv_debug`'s `json` module, which reads with that limit
disabled on the same reservation.

### The other surfaces

The bindings run on their host's thread, so the host's stack decides whether the
contract holds there:

| surface | stack | at the limits |
| --- | --- | --- |
| `tsv` (this CLI), every route | `STACK_SIZE`, explicit | holds |
| N-API addon on the host's main thread | the host process's `RLIMIT_STACK` | holds at 2 MiB and up |
| N-API addon on a `worker_threads` worker | Node's 4 MiB `stackSizeMb` default | holds |
| FFI library | the calling thread (Deno's main thread: the process stack) | the `release` contract: holds at 2 MiB and up |
| WASM on Node or Bun, main thread | the 1 MiB shadow stack, and the engine's own | holds, cold and tiered up |
| WASM on a Node or Bun worker | as above, on the worker's stack | holds |

Every row was measured with every shape `tests/depth_limit.rs` generates, at its deepest
accepted depth, through the packages' API (parse with and without `locations`, format,
strip); the WASM main-thread row on Node is the standing gate,
`npm run test:depth:wasm`. That gate adds the import records to the calls above and cuts
V8's stack to nine tenths of its default, the native gate's margin. A WASM build keeps its spilled frames on a 1 MiB shadow stack in
linear memory (the size rustc's wasm32 target passes to the linker) and its call frames on the engine's native stack, about
1 MiB on a V8 main thread — and **an engine's tier decides those frames**: V8's optimizing
compiler lays a recursive walk's frames out larger than its baseline compiler does, so a
call that fits a fresh process can overflow the same process once its code has tiered up.
The gate grades both, each pass in fresh processes: on the baseline compiler alone, and
after a warm-up pass has tiered up every function the run makes hot — under V8's default
dynamic tiering, which optimizes what runs hot; an engine flagged to compile everything
optimized up front (`--no-liftoff`) lays out larger frames still, and is outside the
contract. That is also why the walks over a binary operator chain, the wire writers over
a member, call and non-null chain and over an array, indexed-access or qualified-name type
chain, and the type strip over any expression chain past its first few links, iterate the
spine rather than recurse down it: a frame per link of a chain thousands of links long
spends the optimized engine's main-thread stack whatever the per-link frame, where an
iteration spends none. The printer builds those type chains and a commented non-null run
into one flat doc for the same reason, since every later walk of a doc nested a level per
link would recurse once per link.

The packages' `{locations: true}` builds `loc` inside the tape decode, whose fast pass recurses
but falls back on a `RangeError` to an interpreter that recurses nowhere
([tape_format.md §Decoding](tape_format.md#decoding)); the `reconstruct_locations` walk
(`locations.js`) uses an explicit stack, so neither adds depth of its own.

Below those stacks, a WASM overflow is a trap the process survives but the *instance* does
not — the shadow stack pointer stays where the deep call left it, poisoning every later
call. The npm packages ship a `reinstantiate()` recovery hook, and the JS CLI (`cli.js`)
calls it on any trap in `format_one` — and on the `RangeError` an engine raises when a deep
call exhausts its native stack first, which strands the instance too — so a file that meets
either is one per-file error (`… (WASM engine trapped and was reinstantiated)`) and the
rest of the run formats normally, on the sequential path and in every pool worker alike. See
[tsv_wasm/CLAUDE.md §Panic Reporting](../crates/tsv_wasm/CLAUDE.md#panic-reporting).
`cli.js` gives every pool worker the native CLI's `STACK_SIZE` (`resourceLimits.stackSizeMb`,
restated as `WORKER_STACK_SIZE_MB`) where the engine honors it, and re-runs a file whose
main-thread format hit a `RangeError` in a one-worker pool (`retry_overflowed_files`). On
the N-API engine an overflow is a process-fatal `SIGSEGV` rather than a `RangeError`, so
`cli.js` never formats a path on the N-API main thread: a `--jobs 1` run there is a pool of
one worker (`resolve_route`); its single-input mode (`--content`/`--stdin`, `parse`) runs
on the main thread, under the table's main-thread row.

### What a level costs

A walk's stack per level is its frames', and **a frame is sized once for its widest arm**:
every level pays all of it whichever arm it takes, so a dispatcher that holds one by-value
AST node per arm multiplies that node's size by its arm count, at every level. That is why
no `parse_*` on the expression cycle hands its caller a bare `Expression` by value, and no
`parse_*` on the type ladder a bare `TSType`: a node builder either places the node at its
own tail (`Parser::push_ret` into the expression store, leaving the caller a word-wide
`ExprRet`, and `Parser::push_ty_ret` into the type store, leaving a word-wide `TyRet`) or
returns its own concrete node struct, whose wrapping temporary the
compiler merges with its sibling arms'. The printer answers the same pressure the same
way — the chain entry points fill a caller-owned `ChainNodeVec` rather than returning one.
The node enums answer it by density: a variant wide enough to set its enum's size on its
own, and rare enough that a store row apiece is free, holds its payload by id
(`Expression`'s five widest variants, `TSType`'s three, `Statement`'s rare declaration
heads), and a by-value field that would only copy a node out of a store holds its id
instead (`Property`, `VariableDeclarator`, every `Expression`-holding statement head). The `size_of` asserts beside the AST pin those widths, so a variant that widens an
enum fails the test build (`cargo test`) instead of quietly eating the limits' margin (each
is rustc's layout, so `cfg(test)`-only; the wasm32 widths are pinned in `tsv_wasm`); the
margin itself is graded by `tests/depth_limit.rs`.

## Multi-File Formatting

`tsv format <paths...>` formats any mix of files and directories. Give it at least one path: `tsv format .`
formats the current directory, and `tsv format` alone is a usage error.

- **Writes are in place**, and only where the output differs, so an already formatted file keeps its
  mtime. The write is a plain truncate-and-write, as prettier's is, which keeps the inode, its mode and
  any hard link to it. A process killed or a disk filled mid-write can therefore leave the file
  truncated. (An atomic temp-file-and-rename would swap the inode and break hard links; not planned.)
- **The changed paths print to stdout**, sorted. Errors, warnings and the summary line go to stderr.
- **A file's error stops that file alone.** A read, parse or write error is reported to stderr and the
  run continues.
- **`--check`** writes nothing, and lists the files that would change. It is for CI.
- **`--list`** prints the files in scope, one per line, without formatting them. It shows the set
  `format` would touch once the ignore files are applied, for debugging those files or scripting over
  the set. It can't be combined with `--check` or `--jobs`.
- **There are no per-file options**: the style is fixed
  ([CLAUDE.md §Configuration](../CLAUDE.md#configuration)). In particular
  `<svelte:options preserveWhitespace />` is not detected. Whitespace handling is uniform, and only
  `<pre>`/`<textarea>` content is whitespace-sensitive
  ([conformance_svelte.md §Template Whitespace](./conformance_svelte.md#template-whitespace-clean_nodes)).

With `--content` or `--stdin`, `format` prints the formatted source to stdout. `--check` works there too,
for editor integrations: nothing prints to stdout, and the exit code is the API. `--list` and `--jobs`
are usage errors there.

### Exit codes

- **0**: clean. Warnings do not change it.
- **1**: with `--check` only, at least one file would change.
- **2**: an error. This covers a bad argument, a file that could not be read, parsed or written, a
  directory that could not be read, and an empty scope. It takes precedence over 1.

**An empty scope is an error** (`No files to format`), with one exception. A run whose every argument was
an excluded **file** exits 0, since that is what a pre-commit hook hands over when only ignored files
are staged. A run left empty by an excluded **directory** is still the error, so a mis-scoped command
fails loudly.

`--list` differs: an empty scope is a valid answer there (exit 0, no output). A bad argument or a
traversal error still exits 2.

**Bad arguments fail the whole run before anything is written**, and every bad one is reported. A path is
a bad argument when it is neither a file nor a directory, or is a file whose extension tsv does not
format. An error below a valid root, such as an unreadable subdirectory, is a **traversal error**: it is
reported and discovery continues. So is a relative path that cannot be made absolute because the working
directory was deleted during the run (`cannot resolve a relative path: the working directory is
unavailable`). Walking it anyway would read none of its ancestors' ignore files.

### What a directory brings in

A directory is searched recursively for these files:

- the JS/TS family: `.ts`, `.mts`, `.cts`, `.js`, `.mjs`, `.cjs` (`.jsx` and `.tsx` are out of scope);
- `.svelte`;
- `.css`.

Compound forms like `.svelte.ts` are included. An extension is read ASCII-case-insensitively (`A.TS`,
`styles.CSS`), as prettier infers a parser from the lowercased name. A walk, a named path and every choice
made from an extension read it the same way, on both bins.

A walk then skips, in every directory it reaches:

- **The safety nets**, always: `.git`, `node_modules`, `.sl`, `.hg`, `.svn`, `.jj`.
- **What an [ignore file](#ignore-files) excludes.** An excluded directory is pruned with its whole
  subtree.
- **What looks like build output, where no `.gitignore` is in scope**: hidden directories, and
  directories named `dist`, `build` or `target`. A `.gitignore` in any directory from the repo root down to
  the one being searched is **authoritative** and turns this heuristic off, even if the file is empty. An explicit
  `!` re-include in a `.formatignore` or `.prettierignore` overrides the heuristic for that directory.
- **Symbolic links.** Name one explicitly to format what it points at.

Hard links are not detected. Two names for one inode are two files in scope, each read and formatted by
its own name, so `--check` lists both. A format rewrites the inode through whichever name it reaches
first and finds the other already formatted, so it reports one name or both, with the same bytes either
way. In a parallel run the second name can also read the first's write in flight, as it could any other
process's write.

### Paths you name

**A named file must have an extension tsv formats.** Naming a `.json`, a `.md` or an extensionless file is
a bad argument, the line prettier draws with "No parser could be inferred". This check comes before the
ignore files. Without it the file would be parsed as TypeScript, which is usually a baffling syntax error
and occasionally a *successful* rewrite of a file tsv doesn't support: a top-level-array `.json` reprints
as a TS expression statement, semicolon and all, which is no longer valid JSON. A **directory** is a scope
rather than a target, so the check doesn't apply to it, and the walk filters out the unsupported files
inside.

**Beyond that, only the ignore files bound a named path.** The safety nets and the build-output heuristic
prune what a walk *discovers*. They are tsv's guesses about a tree, and a guess never overrides a path
someone typed. They grade neither a named path nor its ancestors, so `tsv format node_modules/pkg`,
`dist/sub` or `.cache/x` walks the directory. Below it they classify every child as usual.

**A path an ignore file excludes is skipped, even when you name it.** The user or their repo wrote that
rule. It bounds a named file or directory exactly as it bounds the walk that would have reached it,
through an ancestor or at the path itself. Naming `pkg/dist` doesn't override a `dist/` rule, nor naming
`vendor/x.ts` a `vendor/` one. prettier, ESLint, oxfmt and deno fmt draw the same line.

The skip is quiet or comes with a warning on stderr:

- **Quiet: a named file that a `.formatignore` or `.prettierignore` rule excludes**, as in prettier. Those
  files exist to say what not to format, and a pre-commit hook names such a file on every commit that
  touches one. (ESLint warns there, and ships `--no-warn-ignored` for exactly that noise; tsv has no flag
  to offer.) It stays quiet whether or not a `.gitignore` excludes the file too, and whichever rule sits
  higher.
- **Warned: everything else.** A `.gitignore` rule is about version control, so one excluding a named file
  is a surprise, and a named directory is a scope someone typed.
  [Warnings about excluded paths](#warnings-about-excluded-paths) says what the warning offers.

A shell glob (`tsv format *`) names directories as well. It walks a safety-net or heuristic one
(`node_modules`, `dist`), and skips one an ignore file excludes, with the directory warning.

**A named symbolic link is graded where it was typed**, by the ignore files at its own path, as
`git check-ignore` and prettier read it. Where it points does not matter:

- A `.gitignore` naming `link.ts` excludes the link, and a link into a gitignored `build/` is not under
  `build/`.
- A linked directory is bounded by the rules of the repo the link sits in, even when it points outside
  that repo.

Only the last part of the path is read this way. A link earlier in it is resolved first, so `link/a.ts` is
graded where the link's target sits.

A named link is also graded **as a link**, whatever it points at, as git grades it. A directory-only rule (`foo/`)
does not match a symlinked directory (`git check-ignore foo` says not ignored), and the link is walked as a
directory once it is in scope. One that a rule does exclude counts as an excluded *file*, so a run naming
only such links exits 0.

**A file reached twice is formatted once.** Overlapping spellings (`src` and `./src`, absolute and
relative, symlink aliases) dedupe by canonical path, keeping the first spelling in sorted order. Unlike
the grading above, this reads a link's target.

Traversal errors and warnings about an ignore file itself (a shadowed `.prettierignore`, an unreadable
file, a `.prettierignore` outside a repo) collapse the same way. Each names its directory by absolute path,
whichever argument reached it. So `tsv format . sub` and `tsv format . ./` warn once about a directory, and
`tsv format t ./t` reports an unreadable `t/locked` once.

### Ignore files

Which ignore files count depends on whether the target is in a git repo. tsv decides that once for each
path you name, from the path itself and never from the cwd.

**Inside a repo**, it reads all three, from the repo root down. The repo root is a hard stop: nothing above
it is read, so `--check` is reproducible.

- **`.gitignore`** is hierarchical and repo-rooted exactly like git
  ([gitignore syntax](https://git-scm.com/docs/gitignore#_pattern_format), matched against
  `git check-ignore` on case-sensitive filesystems). The few places the matcher differs from git are
  listed in the `tsv_ignore` crate docs, §Differences from git.
- **`.formatignore`** is tsv's own. It is hierarchical too, one per directory, and a deeper one wins. It is
  applied after every `.gitignore`, so its `!` can re-include a gitignored path (subject to git's
  parent-directory rule, [below](#re-including-a-path)).
- **`.prettierignore`** is read for drop-in compatibility, in any directory that has no `.formatignore` of
  its own. There it works as a `.formatignore` would.

`.formatignore` and `.prettierignore` are the **override layers**: one file per directory, read after every
`.gitignore`.

**Outside a repo**, only `.formatignore` is read, from the filesystem root down. A `~/.formatignore` is
therefore global config for loose files. git reads no `.gitignore` there either, and with none in scope
the build-output heuristic is on. A `.prettierignore` in the **target root**, the directory tsv was pointed
at, raises a warning where no `.formatignore` sits beside it: rename it to `.formatignore`, or `git init`.
The warning doesn't change what gets formatted. It is one heads-up at the entry point, so a
`.prettierignore` in an ancestor or a subdirectory raises none.

**From a subdirectory**, the repo root's rules still apply, because tsv walks up to find them. Naming a
subdirectory gives the same ignore rules as reaching it from above. Only the safety nets and the
heuristic, which grade no named path, can tell the two apart.

**A tree that *contains* repos** (a non-repo directory with `.git` subdirectories below it) does not honor
the inner repos' `.gitignore`s. Run tsv per repo.

**`--check` is reproducible only if the ignore files are committed.** A local, uncommitted `.formatignore`
or `.prettierignore` makes a clean CI checkout disagree. So do git's `.git/info/exclude` and
`core.excludesFile`, which tsv does not read.

#### Where this differs from Prettier

- **Nested files count.** Prettier reads one `.gitignore` and one `.prettierignore`, both relative to its
  own directory (the cwd by default), and ignores nested ones entirely. A monorepo that runs `prettier`
  per package, each with its own `.prettierignore`, is therefore honored from one tsv run at the repo root.
- **A `.formatignore` shadows the `.prettierignore` beside it**, where Prettier applies its ignore files
  together. The `.prettierignore`'s rules are dropped for that directory, so tsv warns wherever this
  happens and points at merging the patterns into `.formatignore`. The shadow holds even if the
  `.formatignore` can't be read, so that a read error can't silently demote tsv's native file to
  prettier's.
- **A `.prettierignore` `!` can re-include a path `.gitignore` excluded**, subject to git's
  parent-directory rule. Prettier treats the two files as independent sources OR'd together, so there the
  `!` can't rescue a gitignored file.
- **Matching is case-sensitive on every filesystem.** Prettier's `ignore` matches case-insensitively, so a
  rule spelled in another case than the path applies in prettier and not in tsv.

#### Re-including a path

To format something under a directory that the heuristic or an ignore rule prunes, re-include the directory
first, in an override layer. `!/dist/` admits the whole directory, and two more lines narrow it to the files
you want:

```
!/dist/
/dist/*
!/dist/keep.ts
```

A bare `!dist/keep.ts` does **nothing**, whether the heuristic or an ignore rule prunes `dist`. tsv skips
the directory before looking inside, which mirrors git's parent-directory rule. The leading `/` anchors a
line to the directory of the ignore file holding it. Without it, a one-segment `!dist/` re-includes a
`dist` at every depth. A safety net can't be re-included.

tsv warns on stderr about a re-include like that bare one, once per pruned directory. The warning says what
pruned the directory, names the file the re-include was written in, and gives the lines to add to that file.
It has no effect on stdout or the exit code. [Re-include lines](#re-include-lines) says how the lines are
built.

#### Ignore files that can't be read

A file that is present but unreadable (invalid UTF-8, or a permission error) is **not** silently treated as
absent. tsv warns on stderr and drops that file's rules. An unreadable `.gitignore` therefore leaves the
build-output heuristic *on* for its subtree. This is a `--check` reproducibility hazard, and surfacing it
is the point.

- A file that isn't there, or is deleted between the directory listing and the read, is silent.
- *Present* means a regular file, or a symlink to one. A directory of that name is not an ignore file and
  is silent.
- **A symlinked `.gitignore` is the exception.** git never reads one through a link in a working tree
  (gitignore(5)), so tsv doesn't apply it either. It warns, and the heuristic stays on, as for an
  unreadable one. `.formatignore` and `.prettierignore` are read through links, as in prettier.

### Warnings about excluded paths

The warning for an excluded argument names the file the excluding rule sits in and says how to undo it.
Two cases cover most of them:

- **Only a `.formatignore` or `.prettierignore` rule excludes the path** (a named directory, since a named
  file is quiet there): narrow or negate that rule.
- **Only a `.gitignore` rule does**: add the lines the warning gives to the repo root's own override file.
  That file is read after every `.gitignore`, so its `!` wins. The lines re-include the path and nothing
  beside it.

The root's override file is its `.formatignore`, existing or new, unless the root has only a
`.prettierignore`. Then it is that file, since a `.formatignore` created beside it would shadow every rule in
it.

**Where both kinds of rule exclude a named directory**, one warning states both, so you don't meet them one
rerun at a time. It names the shallowest rule, and the override rule where both sit at the same level.
Narrowing an override rule isn't enough while a `.gitignore` rule at or below it still applies, and a `!`
under an excluded directory does nothing. So the warning gives lines for the root's override file that
re-include the path level by level, from the shallowest exclusion down. What it says
about the override rule depends on where that rule is:

- **In the root's override file, and named**: the lines go "after that rule", since a later line wins
  there.
- **In the root's override file, below a named `.gitignore` rule**: the lines "also override" it.
- **In a deeper file**: that file is read after the root's lines, so the rule stays yours to narrow. The warning
  says to do that as well as add the lines.

No ignore file inside an excluded directory is read for a named path, just as the walk that prunes the
directory reads none. Nothing in one is warned about. A rule in one can exclude the path only once the
directory is re-included and the path is named again.

#### Re-include lines

For a path the `.gitignore` rule matched itself, the line is `!/src/a.gen.ts`. For one under an excluded
directory, the directory is re-included, its contents are excluded again, and so on one level at a time down
to the path: `!/build/`, `/build/*`, `!/build/a.ts`.

- Every line is anchored with a leading `/`, without which a one-segment pattern matches at every depth.
- Every line spells its path literally, with each `*`, `?`, `[`, `]`, `\` and trailing space escaped. A
  `[slug]` directory then names itself rather than a character class.
- A symlinked directory is named as a file (`!/foo`), since a `!/foo/` reaches no link.
- A path holding a control character other than a tab gets no lines, and the warning says to narrow the rule
  instead. A line feed splits any line, a carriage return at a file name's end is dropped with the line's
  end, and the others could only be held raw, which the warning will not print.

The warning about [a re-include that does nothing](#re-including-a-path) builds its lines the same way, with
these differences:

- **The lines are for the file the re-include was written in**, relative to its directory. A line spelled
  from the repo root does nothing in a nested file. Outside a repo, one spelled from the format root, which
  is the filesystem root there, does nothing in any file.
- **Every directory down to the target is opened.** `!dist/keep.ts` gets `!/dist/`, `/dist/*`,
  `!/dist/keep.ts`. A nested `!dist/sub/keep.ts` gets `!/dist/sub/`, `/dist/sub/*` between, since a `/dist/*`
  alone would close `dist/sub` again.
- **The last lines are every re-include written under the directory**, since a `/dist/*` line would silence
  any it did not re-spell after it. Each is the author's own pattern, anchored, so a glob (`!dist/*.ts`)
  keeps its glob.
- **A rule reaching below the directory** (`!dist/**/keep.ts`) opens it with `/dist/**` + `!/dist/**/` in
  place of `/dist/*`, git's idiom for every directory and no file.
- **Where no line can spell the re-include**, because it holds such a control character, the warning offers
  `!/dist/` alone, or no line at all where the directory can't be spelled either.
- **A deeper override rule is the exception.** The lines override the excluding rule wherever it sits, except
  an override rule in a file deeper than the re-include's, which is read after it. The warning says to
  narrow or negate that rule instead. Where a `.gitignore` rule stands behind it, the warning gives the
  lines that pass that one too, since narrowing alone would leave it in force.

### How each file is read

**A JS/TS file is parsed as a module, and retried as a script only if that fails.** Path mode takes no
`--source-type`: a directory can hold Svelte and CSS beside JS/TS, so no one grammar fits the run. The retry
is what lets a legacy sloppy script format from a bare path (a `with` statement, a leading-zero literal or
escape, `await` as an ordinary name). Nothing the module grammar already accepts is ever reinterpreted, so
no module-valid file's output changes.

- **`.mjs` and `.mts` are modules, with no retry.** They are ES modules whatever any config says: Node loads
  a `.mjs` as ESM unconditionally, and TypeScript maps both to `ModuleKind.ESNext` with the extension
  overriding `module`. With a retry, `tsv format a.mjs` would format a `with` statement that no runtime
  would load.
- **A module the depth limit refuses takes no retry** ([§Recursion Depth](#recursion-depth)). The limit is no
  verdict on the grammar, and the script grammar could accept the text only by reading `await` as a name
  (`await <T>a` as `await < T > a`).
- **When both grammars reject the file**, the error shown is the one for the grammar the file was written
  against ([Which error is reported](#which-error-is-reported)).

**The extension settles the dialect**: JS for `.js`, `.mjs` and `.cjs`, and TypeScript for `.ts`, `.mts` and
`.cts` ([§Languages and dialects](#languages-and-dialects)). `f(a < b, c > (d))` passes two comparisons in
JS and is one generic call in TypeScript, so a JS file is read as JS wherever the two part. This holds for a
`.svelte.js` module and a file with a `@flow` pragma, and for both attempts of the script retry. A type
argument list in an expression that JS has no reading for (`new A<B>`, `f<T>()`) is an error there. TypeScript
that is no JS (a type annotation, an `interface`) is still accepted in a JS file, and formatted as TypeScript
formats it.

**A source file must be valid UTF-8.** An invalid one is reported as
`read failed: stream did not contain valid UTF-8`, counts as an error, and keeps every byte. Substituting
U+FFFD instead would not be cosmetic: a stray byte inside a string literal still parses after substitution,
so the repaired text would be written back over the author's file and called formatted. The same rule holds
for `--stdin` and for `parse`, each with its own message (`Error reading from stdin: …`,
`Error reading file <path>: …`).

**Calling tsv without a path** leaves the caller to say what the path would have settled. `--content` and
`--stdin` take `--parser` and `--source-type`. A library caller takes the `dialect` (`'js'` or `'ts'`) and
`sourceType` options. An **editor** passes `sourceType: 'module'` for a `.mjs` or `.mts`, and `dialect: 'js'`
for a JS document. A call that names neither reads TypeScript with the script fallback.

**`parse <file>` takes its dialect from the extension too**, unless `--parser` names one, but has no script
retry. Its wire's `Program.sourceType` is a claim about which grammar produced the AST, so one settled goal
has to produce it: a module unless `--source-type` says otherwise. An explicit `--source-type script` on a
`.mts` is honored rather than refused.

### Paths in output

**Order.** Changed paths and `--list` print in sorted-path order, regardless of the order files finish in.
Paths sort component by component, each component by code point, which is the order a path's UTF-8 bytes sort
in. Both bins give the same order.

**Quoting.** A path prints verbatim unless it holds a control character (U+0000–U+001F, U+007F) or a double
quote. Then the whole path is wrapped in double quotes and C-escaped, the way `git ls-files` prints such a
name under `core.quotePath=false`:

- `\a` `\b` `\t` `\n` `\v` `\f` `\r` `\"` `\\` are escaped by name, and any other control character as three
  octal digits (`"r\033s.ts"`).
- Every other byte is itself. A character outside ASCII prints raw even inside the quotes, as git prints it.
- A backslash does not trigger the quoting on its own, since every Windows path holds one: a plain `src\a.ts`
  prints as it is.

One rule covers every path either bin prints, on stdout and stderr. A diagnostic that names such a path
therefore stays one line, where a raw line feed in the name would split the `warning:` line in two and a
carriage return garble the terminal. The stdout listings stay parseable by whatever already reads
`git ls-files` or `git status`: a line beginning with `"` is a quoted path, and any other line names the file
exactly. A script over `tsv format --list` or the changed paths can unquote with the routine it uses for git.

The one text that stays literal is a re-include **pattern** a warning offers (`` `!/build/n<TAB>o.ts` ``). It
is meant to be pasted into an ignore file, which reads no escapes, so it is spelled as the file must hold it,
a tab included.

**A non-UTF-8 file NAME.** On unix the native CLI discovers, formats and lists such a file or directory by its
own bytes, so the changed paths and `--list` print it raw. Elsewhere the U+FFFD spelling is all there is. A
stderr diagnostic spells the name with U+FFFD on every platform: a diagnostic is prose for a reader, and a
script reads stdout.

- **The matcher sees the U+FFFD spelling**, so a `?` or a character class counts one U+FFFD where git counts
  each byte. (This is the multibyte edge in the `tsv_ignore` crate docs, §Differences from git, by which git
  parity holds for ASCII names only.)
- **Such a path can't be given as an argument.** The binary refuses any non-UTF-8 argument, a path or not
  (`Invalid utf8: …`, exit 2), so the file is reachable only through a directory.
- **Through npm the refusal differs.** Node decodes argv into strings, an invalid byte becoming U+FFFD, before
  any JS runs, so `cli.js` and the `@fuzdev/tsv` dispatcher never see the bytes. A path argument then names no
  file (exit 2, the read or argument error of whichever command). A `--content` value is processed as
  substituted (exit 0 when it still parses or formats).
- **The JS mirror can't format such a file.** It sees the name only as Node spells it, so it reports the file
  as unreadable.

Both npm differences are deliberate and permanent.

### Piped output

**A consumer that closes the pipe is not a failure.** `tsv format . | head` fills the 64 KiB pipe buffer on any
tree whose changed-path report exceeds it, so `head` has exited by the time the rest is written. **Both bins
stop writing and finish the run on their own terms.** The exit code still reports the work (0 clean, 1
`--check` would-change, 2 errors), and the stderr summary still prints when stderr is not the closed fd. The
rule covers **both fds**, since `2>&1 | head` closes the same pipe for both. It covers `parse` too, where a
closed reader does not report `1`, its parse-error code.

**A slow consumer gets every line**, on both bins. **Any other write error is a failure** and aborts loudly: a
report truncated by a full disk, with nothing said about it, is worse than a crash.

### Parallelism

Files format concurrently. `--jobs N` sets the number of workers:

- **The default is `min(logical CPUs, ceil(1.5 × physical cores))`**, not one worker per logical CPU. The
  per-file work is memory-bound and barely scales onto SMT siblings, so the rule gives up a little wall time
  for a larger saving in CPU time and memory. The JS mirror has
  [defaults of its own](#--jobs-in-the-mirror).
- **`--jobs 0` means `--jobs 1`.** It is a width, not an opt-out.
- **The most is `4 × logical CPUs`**, with a warning on stderr when it bites. That is far past what the
  workload can use, so the ceiling is about blast radius, not throughput. Each worker reserves `STACK_SIZE` of
  address space, and an unbounded count takes task slots until the OS refuses. On a systemd machine that is the
  login session's whole `TasksMax`, which wedges every other process on it.
- **If the OS refuses a thread, the run narrows instead of failing.** tsv warns
  (`warning: only N of M format workers started`) and formats the tree with the workers it has. If not one could
  be started, it says so and formats on the calling thread. Both messages are the JS CLI's, word for word.

`--jobs` applies to paths alone. With `--content`, `--stdin` or `--list` it is an error.

### How path mode works

This section is for contributors.

**Discovery is shared by construction.** The matcher is the `tsv_ignore` crate's `IgnoreStack`. The
per-directory prune/descend policy (the heuristic, the safety nets, the shadow warning) is the `tsv_discover`
crate's verdict. The WASM CLI, the native npm package and editors call into the same two crates rather than
hand-mirroring the logic, so every surface agrees. See `cli/discover.rs`.

**The format root** is the scope boundary the ignore files are read from: the repo root inside a git tree, or
the filesystem root outside one. File arguments share one ignore scope, which moves from each argument's
directory to the next's by popping back to their common ancestor and pushing down. The ignore files above many
named files are then read and parsed once, rather than once per directory holding one.

**Streaming discovery.** A single directory root, the common invocation, feeds the workers *as the walk finds
files*. The walk runs beside the first files' parse and format rather than in front of an idle pool. A worker
with no file ready walks a directory instead of waiting, so a walk that outlasts the files is shared too. This
is worth having because the walk is a small share of the wall on an application repo, and a large one on a repo
with a large tree and few files to format. Other argument shapes (explicit files, multiple roots) discover the
whole set first, because the canonical-path dedup is set-wide. The set of files and the reporting order are
identical either way.

**The pool** is `std::thread::scope` workers claiming one file at a time from a shared queue: dynamic load
balancing with no thread-pool dependency. Work is *claimed* rather than partitioned, so however many workers
exist drain the whole list between them.

- The width is clamped to the file count where that is known up front, for explicit files and multiple roots. A
  streaming root can't know the count before it walks, so it spawns the full width, and a worker with no file to
  claim helps the walk or parks.
- Each worker reserves the same stack every other tsv thread runs on (`STACK_SIZE`, `cli/stack.rs`), so the pool
  has no depth ceiling of its own ([§Recursion Depth](#recursion-depth)).
- The default's SMT width is read once from `/sys/devices/system/cpu/cpu0/topology/thread_siblings_list`. Where
  that is unavailable (no SMT, or a non-Linux platform) the cap is inert and the default is the logical count,
  so it can only ever lower the worker count.

**Panics.** A formatter panic is caught per file by `catch_unwind`, which works only in a build with
`panic = "unwind"`. A `cargo install` build unwinds, and the prebuilt binaries use `panic = "abort"`
([Binary Structure](#binary-structure)).

**Deduplication costs only what can overlap.** The per-file canonicalization runs only when a file argument is
among several, or when one directory root is an ancestor-or-self of another. A single root or disjoint roots
can't produce duplicates, so they skip it.

**Canonical paths on Windows.** Every canonical path the native walk takes (the dedup key, the working directory,
a named path's parent) is read through one `canonicalize`, which strips the verbatim prefix Windows'
`fs::canonicalize` returns: `\\?\C:\…` becomes `C:\…`, and `\\?\UNC\s\v` becomes `\\s\v`. It is a no-op on unix.

- A diagnostic naming the format root outside a repo then prints `C:\`. And an argument whose parent would not
  canonicalize, spelled by the lexical fallback, does not read as a different format root from a neighbor whose
  parent did.
- The strip opens no access path the walk did not already use. This was verified against std's own Windows path
  code rather than on a Windows runner. Every fs call re-adds the prefix itself where a path is long enough to
  need it (`maybe_verbatim`, behind `read_dir`, `metadata`, and the `File::open` under `read_to_string` and
  `write`). It passes a shorter absolute path to Win32 as spelled, which is the spelling every walked path,
  joined from the argument, already takes.
- The one residual is a name only a verbatim path reaches: a trailing dot or space Win32 normalizes away, or a
  reserved device name. git refuses to check those out on Windows, and the walk never reached them through the
  argument's spelling either.
- Node's `realpathSync` never returns the prefix, so `cli.js` needs no strip.

**The goal and the dialect from an extension** are `tsv_ts::Goal::from_extension` and
`tsv_ts::Dialect::from_extension`. The native CLI applies them per file in `format_file`, and
`crates/tsv_wasm/npm/cli.js` from a hand-restated copy, pinned on both sides.

- `.js` and `.ts` are ambiguous by design, so they settle no goal. `.cjs` and `.cts` are the CommonJS half of
  the same switch: script *code*, but nothing in tsv's output turns on it, so they keep the fallback with the
  rest.
- The `.mjs`/`.mts` narrowing can only ever *reject* a file the fallback would have formatted. The retry runs on
  a module-parse failure alone, and the printer never reads the goal, so no module-valid source formats
  differently.
- An explicit `--source-type` is **exact**: `--source-type module` refuses a script-only source rather than
  retrying. That is why it is a usage error in path mode rather than a per-run override.
- For `parse`, an explicit goal beats the extension's, the precedence prettier draws too (its `__babelSourceType`
  option beats `getSourceType(filepath)`).
- The fallback reaches every format surface that takes no source type from its caller: the JS CLI's path mode, an
  editor's `format_typescript(source)`, and the `format_*` exports of all three bindings called with no
  `sourceType`. The type strip reads an unset goal the same way, in `tsv strip` and `strip_typescript`
  ([strip.md §The parse goal](./strip.md#the-parse-goal)).

#### Which error is reported

When both the module and the script attempt fail, the reported error is decided in two steps:

1. **A script retry that died on a goal gate proves the file a module, so the module error is reported.** A goal
   gate is a construct only a module holds: a top-level `import`/`export`, an `import.meta`, a top-level
   `for await`, or the operand a module reads after a top-level `await`. It counts wherever it sits. In a broken
   module with definitions first and `export` at the bottom, the script attempt dies at the `export` even though
   the real error comes earlier, and position alone would blame the valid `export` line.
2. **Otherwise the error that reached further into the source is reported**, the module's on a tie. A broken
   *sloppy script*'s module attempt dies early, at its first `with`, legacy literal or `await` name, which is the
   construct the retry exists to admit. The script error, the real typo, is reported rather than a pointer at a
   line tsv accepts.

prettier's babel parser reaches the same answer by tolerating those strict-mode productions at the module goal
(`allowedReasonCodes`). Pinned by `tests/format_fallback_error_attribution.rs`.

#### Strict reads

The native CLI refuses invalid UTF-8 because Rust's `read_to_string` does. `cli.js` decodes through
`TextDecoder(..., {fatal: true})` rather than `readFileSync(path, 'utf-8')`, which would substitute U+FFFD.

#### How paths are printed

The quoting rule is stated once, in `tsv_discover::quote_path`. The warnings are built in that crate already. The
native CLI routes its own paths through `cli::out::path_bytes` (stdout) and `path_text` (stderr), and `cli.js`
restates the rule by hand, as it does `clamp_worker_count`. It applies to the `--list` and changed-path lines on
stdout, the per-file `error:` lines, the traversal errors, the ignore-file warnings and the warning naming an
excluded argument, a bad path argument, and `parse`'s read failure. The ignore-file names in prose
(`the repo-root .gitignore`) hold nothing to quote.

`cli.js` sorts by code point rather than by UTF-16 unit, which would put an astral-plane name ahead of
U+E000..U+FFFF.

`cli.js` could reach a non-UTF-8 name only as a `Buffer` (`readdir`'s `encoding: 'buffer'`). That would have to
travel as a second path type through the walk, the ignore-file reads, the sort, the canonical-path dedup
(`realpathSync` resolves a `Buffer` path through its lossy spelling and fails), the worker handoff and the report,
for a name no published repo holds.

Pinned by `tests/cli_tests/` (`test_format_quotes_a_path_holding_a_control_character_wherever_it_prints_it`,
`test_argument_errors_quote_a_path_holding_a_control_character`) and `scripts/test_npm.ts`'s twin row. The
spellings themselves are pinned by `tsv_discover`'s `quote_path_*` tests, taken from git 2.47's own output.

#### How a closed or slow pipe is handled

**Why the exit code ignores the reader.** Exiting **141** (what a tool killed by `SIGPIPE` reports) and
**restoring `SIGPIPE` to `SIG_DFL`** both replace the 0/1/2 verdict with "the reader left", and for `--check` the
exit code *is* the API. Exiting 0 is also the honest answer for `format`, whose stdout is a *report* of files
already rewritten rather than the product: a reader that left does not un-format them. And only this answer is one
both bins can give identically. Node ignores `SIGPIPE` too, so `cli.js` could never die by the signal, only fake a
code where the native side died by one.

**Native.** Rust sets `SIGPIPE` to `SIG_IGN` at startup, so the write returns `EPIPE`, and `println!`/`eprintln!`
panic on it. Every byte therefore goes through `cli/out.rs` (`write_stdout` / `write_stderr`, and the `out_line!` /
`err_line!` macros over them), which does three things:

- absorbs `BrokenPipe`;
- waits out `WouldBlock`, with a backoff capped at a millisecond and partial writes honored;
- panics on anything else.

`WouldBlock` is reachable because whether an fd blocks belongs to the open file description, which a child shares
with its parent. A Node parent that opens its own piped `process.stdout` after spawning `tsv` asynchronously, such
as a task runner logging beside it, flips that description to non-blocking under the running child. The
`@fuzdev/tsv` dispatcher never does. Either the binary has replaced it, or libuv reset fds 0–2 to blocking at the
spawn and it is waiting in `spawnSync`.

**`cli.js`** writes both fds **synchronously**, because an async `process.stdout.write` before `process.exit`
truncates. That is only safe while the fd stays blocking, and `cli.js` takes that away from itself: spawning the
worker pool pipes the workers' stdio through the parent, which flips fd 1 to non-blocking. Its `write_fd` therefore
loops over `writeSync` and honors partial writes:

- on `EAGAIN` it sleeps 1 ms and retries;
- on `EPIPE` it goes quiet;
- on any other error it prints `failed printing to stdout: …` and exits with the shipped native binary's abort
  status (134). It never exits with a verdict code, since an uncaught throw's 1 reads as `--check`'s would-change.

**The read side takes the same rule.** A parent that opens its own piped `process.stdin` flips fd 0 the same way.
`--stdin` on either bin (`Input::from_stdin`, `cli.js`'s `read_fd_to_end`) waits out `EAGAIN` there too, rather than
reporting a slow writer as a read error the moment the pipe is momentarily empty.

Pinned by `tests/cli_tests/` (`*_closed_pipe_*`, `*_slow_pipe_*`, `*_non_blocking_stdout_*`) and
`scripts/test_npm.ts`'s twin rows.
