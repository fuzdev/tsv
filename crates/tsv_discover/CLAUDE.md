# tsv_discover

> tsv's file-discovery **policy** — pure verdict functions over a `tsv_ignore`
> matcher. Zero external deps.

The single home of the decisions `tsv format`'s directory walk makes. The three
discovery surfaces — the native CLI (`tsv_cli`), the JS CLI
(`crates/tsv_wasm/npm/cli.js`, also `@fuzdev/tsv`'s fallback), and the VS Code
extension — call into it instead of reimplementing the decision, so they agree **by
construction** rather than by hand-mirrored constants and templates, which drift.

**No public API.** Published only because `tsv_cli` (a published crate) depends on it; it
exists for tsv's own tools. Every public item is `#[doc(hidden)]` (the re-exports in
`lib.rs`), so none of its signatures is semver-graded and any may change in any release.
No public doc (rustdoc, README) may link one of its items — a hidden link renders dead,
which `docs:audit:docsrs` fails.

- **What a walk prunes or formats, the extension set, the refusal of a file tsv doesn't
  handle, the replay for a caller with no walk (the VS Code extension)**: read
  `src/policy.rs`.
- **Any warning, and the re-include lines two of them offer**: read `src/warnings.rs`.
- **How a printed path is quoted, and what an ignore-file line can spell**: read
  `src/quote.rs`.
- **Pattern syntax, layers, how a path is read**: read
  [`tsv_ignore`](../tsv_ignore/CLAUDE.md).
- **The walk itself — listing directories, reading ignore files, finding the format
  root**: read `tsv_cli`'s `cli/discover.rs` and its mirror in `cli.js`.
- **The rules as a user meets them**: read [docs/cli.md](../../docs/cli.md) §Multi-File
  Formatting, and change it with the behavior.

## Rules

- **Depends only on `tsv_ignore`** — no other `tsv_*` crates, no external crates, for
  `tsv_ignore`'s reasons.
- **Policy vs. matcher.** `tsv_ignore` stays a pure gitignore(5) matcher and must
  **not** absorb tsv discovery policy — the `dist`/`build`/`target` list, the
  hidden-dir rule, the safety nets, the warning text all live **here**.
- **Pure, not FS-bound.** Everything here is a decision over already-resolved inputs. It
  touches no filesystem. Reading directories, reading ignore files, finding the
  repo/format root, and the recursion driver stay in each caller — that's why the same
  verdict works across the WASM boundary, where disk access is impossible.
- **This is file *scope*, not language dispatch.** tsv's "Closed Scope, Open Convention"
  forbids a central `Language` trait / registry / dyn dispatch. This crate adds none — it
  is the policy half of the one sanctioned *scope* carve-out. See
  [docs/architecture.md §Closed Scope, Open Convention](../../docs/architecture.md#closed-scope-open-convention).
- **A path an argument names is bounded by the ignore files alone.** The safety nets and
  the build-output heuristic prune what a walk *discovers*, so they grade neither a named
  path nor its ancestors. Both CLIs gate every named path on `IgnoreStack::is_ignored`,
  never on `is_path_pruned`; `excluded_argument_warning` decides only whether saying so
  helps.
- **A walk gates its root with `IgnoreStack::is_ignored` before asking `classify_dir` or
  `should_format_file`**, which ask the matcher the leaf-only `is_ignored_leaf` and are
  sound only below cleared ancestors. The `fully_ignored_target_is_empty` scenario pins it.
- **The build-output heuristic has no standalone predicate, by design**: it's contextual
  (needs the stack + a `BuildOutputHeuristic`), so `classify_dir` is its only entry point
  for a walk, and `is_path_pruned` for a caller with no walk, paired with
  `IgnoreStack::is_ignored` on the file itself, which it never grades.
- **A re-include under a pruned directory is a no-op, deliberately**: `!dist/keep.ts`
  without `!/dist/` does nothing, under the heuristic as under an ignore rule (git's
  parent-directory rule). `shadow_warning` spells the lines that work.
- **Each verdict and each text is produced once, here.** When the JS CLI or the extension
  needs one, add a method for it to the `IgnoreStack` wrappers of `tsv_wasm` **and**
  `tsv_napi`, which are method-for-method twins.
- **Every path a warning or error prints goes through `quote_path`**, here and in both
  CLIs. The re-include *patterns* a warning offers stay literal, since they are pasted
  into an ignore file, which reads no escapes; one that `line_can_spell` refuses is not
  offered.
- **What `cli.js` restates from this crate by hand**, to change with its original:
  `quote_path`, for the paths it names itself; the strip's extension sets and refusal
  (`unstrippable_extension_error`); and the extension list in its nothing-in-scope error.
  The list in its `format` help is a generated copy of `crates/tsv_cli/help/format.txt`.
- **The VS Code extension restates `SAFETY_NET_DIRS` by hand** (`safety_net_dirs` in its
  `src/format_provider.ts`), to skip the ignore files under one: say so when you change
  the set, since that repo needs the same edit.
- **Changing `FORMATTABLE_EXTENSIONS`** also takes the parser dispatches (named above
  `is_formattable`), the list in `crates/tsv_cli/help/format.txt` (then
  `npm run help:update`, which copies it into `cli.js`), `cli.js`'s nothing-in-scope error,
  `TSV_EXTENSIONS` in `scripts/discovery_audit.ts`, `DEFAULT_EXTENSIONS` in
  `benches/js/lib/corpus.ts`, and the prose, which no test grades: docs/cli.md,
  docs/audits.md, `crates/tsv_wasm/README_all.md`, `crates/tsv_napi/npm/README.md`, and
  whatever else a search for `.cjs` finds. Every dispatch reads an extension without
  regard to ASCII case.
- **`tsv_debug`'s corpus walks reuse the safety nets, the heuristic's names and the
  extension set**, so a change to one moves what the audits scan. The source-corpus walks
  read no ignore file and keep the heuristic always on (`is_pruned_dir` in its
  `profile.rs`); the walk over installed packages reads none either, and enters
  `node_modules` and the build-output names (`is_pruned_package_dir`).
  `conformance_audit`'s Markdown walk takes the safety nets and an `IgnoreStack` over the
  repo's `.gitignore` files, without the heuristic.

## Behavior is pinned, not asserted

The shared discovery-parity table
(`../../tests/discovery/scenarios.json`) runs through every walker
(`../../tests/discovery_parity.rs` native; `scripts/discovery_parity_suite.ts` drives
cli.js over the WASM and N-API bindings for `test_npm.ts` /
`test_napi_npm.ts`): put a case there for any change to the walk. Its `_doc` describes a
case's shape. `npm run check` runs only the native half: for the JS walkers, run
`npm run test:npm:all` and `npm run test:napi:npm`, which also grade the texts `cli.js`
restates by hand.

The table grades which files are in scope and formats none, so what a run *writes* is
pinned by the per-surface tests beside it (`tests/cli_tests/`, `scripts/test_npm.ts`):
that a rejected argument leaves its file byte-identical, and that a directory run still
formats its supported files while skipping the rest. The matcher is pinned against
real `git check-ignore` by `tsv_ignore`'s `git_oracle`, and each verdict branch by the
unit tests here.
