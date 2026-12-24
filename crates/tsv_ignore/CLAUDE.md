# tsv_ignore

> gitignore-style path matching for tsv's file discovery — pure functions, zero deps.

The shared matcher behind tsv's one configuration carve-out: file *scope*.
tsv's style is non-configurable, but gitignore-shaped files decide which files
`tsv format` reformats. This crate implements only the matching; locating ignore
files, resolving relative paths, and walking directories belong to the callers.

- **What a query answers, how a path is read, how layers combine, the differences
  from git**: read the crate docs in `src/lib.rs`. They are the docs.rs page, so how
  the inside works goes in a private item's comment.
- **Parsing a line, layer precedence, the parent-directory prune**: read `parse_line`,
  `last_match_layer` and `first_excluded_prefix` in `src/lib.rs`.
- **Wildcards, bracket classes, `**`**: read `src/glob.rs`. `parse_line` also finds where
  a class ends, so that a `/` inside one doesn't split the pattern: change it with
  `parse_class`.
- **Checking a change against git**: add a case to `tests/git_oracle.rs`, which asks
  `git check-ignore`.
- **What a walk prunes, a named path's scope, any warning's text**: read
  [`tsv_discover`](../tsv_discover/CLAUDE.md).
- **Which ignore files tsv reads, and where**: read [docs/cli.md](../../docs/cli.md)
  §Multi-File Formatting, and `tsv_cli`'s `cli/discover.rs` for the code.

## Rules

- **Zero dependencies** (no `tsv_*` crates, no external crates — not even the `ignore`
  crate). Hand-rolled on purpose: keeps the format-only WASM artifact
  (`@fuzdev/tsv-format-wasm`) tiny by avoiding `regex`/`globset`, and sidesteps the
  dependency-approval gate.
- **Matcher, not policy.** This crate answers only "does *this rule set* ignore
  this path." The build-output heuristic, the always-pruned safety nets, the
  formattable-extension check and the warnings live one layer up, in `tsv_discover`, so
  the matcher stays reusable beyond tsv's own discovery rules.
- **Binding-agnostic.** The binding wrappers live in `tsv_wasm` / `tsv_napi`, not here,
  and are method-for-method twins: change one with the other.
- **Push layers shallowest-first**, and pop them on a DFS unwind: precedence among layers
  of a kind is push order, not anchor depth, so a deeper layer pushed before its
  ancestor's gives a wrong answer. Only debug builds assert it.
- **Never call `is_ignored_leaf` on an arbitrary path whose ancestors haven't been
  cleared.** It skips the parent-directory prune, so a file under an excluded `build/`
  reads as not ignored; `is_ignored` is the query for any other path. Pinned by
  `stack_is_ignored_leaf_skips_the_ancestor_prune`.
- **The queries that exist only for `tsv_discover` are `#[doc(hidden)]`**, with the
  `Negation*` types: they are tsv's plumbing, outside semver. The other public signatures
  follow 0.x semver. No public doc may link one of the hidden items (`docs:audit:docsrs`
  fails a dead render).
- **The README's Rust example is a doctest** (`ReadmeDoctests` in `lib.rs`).

## Known edges

Each is deliberate, not a bug to fix, and is listed for users in the crate docs'
§Differences from git: change the two together.

- **Case-insensitive filesystems** — matching is always case-sensitive, while git
  auto-sets `core.ignorecase=true` on macOS/Windows, so `git check-ignore` parity holds
  only on case-sensitive filesystems. prettier's `ignore` matches case-insensitively
  everywhere, so a `.prettierignore` rule spelled in another case applies there and not
  here. Honoring git's setting would mean reading machine-local git config, breaking the
  reproducibility that keeps `tsv format --check` giving the same answer everywhere.
- **`.git/info/exclude` and `core.excludesFile` are not read**, for the same reason: both
  are uncommitted/local, so a clean CI checkout lacks them.
- **Multibyte granularity** — `?` and `[...]` match per Unicode **code point**, whereas
  `git check-ignore` matches per **byte** and prettier's `ignore` per **UTF-16 code
  unit** (`*` is unaffected). On non-ASCII path segments those two oracles themselves
  disagree, so tsv can't match both; the common case (a BMP char) tracks prettier.
  `git check-ignore` parity is thus scoped to ASCII segments: keep `git_oracle`'s cases
  ASCII, and pin a multibyte one in `glob_is_code_point_granular`. A name that is not
  UTF-8 reaches the matcher in its lossy spelling, one U+FFFD per maximal invalid
  sequence (crate docs §Paths).
- **POSIX bracket classes** (`[[:alpha:]]`) are not supported — prettier's matcher doesn't
  rely on them either. They are read as ordinary class members (`parse_class` in
  `glob.rs`).
- **A `**` glued to a literal prefix** (`foo**/bar.ts`) is two stars within one segment by
  gitignore(5) — no directory crossing — and tsv follows that. git's matcher crosses
  directories there, a quirk against its own documentation, deliberately not followed
  (`parse_segment` in `glob.rs`).
