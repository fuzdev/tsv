# tsv_check

> **EXPERIMENTAL — may never ship.** TypeScript binder + checker targeting
> exact TS7/tsgo error conformance — early scaffolding: the pipeline skeleton
> is real (parse → lower+bind → check → sort/dedup), the semantic phases are
> being built family by family.

- **How the phases run and what each module holds**: read the crate docs in
  `src/lib.rs`, then `src/program.rs` for the entry points, the goal rule, and why a
  rejected unit never suppresses its siblings.
- **A symbol, a duplicate or a conflict within one file**: read `src/binder/sym/mod.rs`,
  and `src/binder/symbols.rs` for the flag and conflict-mask tables.
- **A conflict across files, global scope, lib files**: read `src/merge.rs`.
- **Node ids and the walk that assigns them**: read `src/binder/mod.rs` and
  `src/binder/keyed.rs`.
- **Control flow**: read `src/binder/flow/mod.rs`; its consumer, for unreachable code and
  unused labels, is `src/check/unreachable.rs`.
- **A check that needs only one node's syntax**: read `src/check/mod.rs`; its walk is where
  the next one hooks in.
- **Diagnostic order and dedup**: read `src/diag.rs`.
- **The conformance sweep, its families, its pins and the triage commands**: read
  [docs/typechecker.md](../../docs/typechecker.md). The inner loop is
  `tsv_debug tsc_conformance check-test <name>`, one test against its baseline; the
  binder's perf anchor is `tsv_debug profile --bind <paths>`.

## Position & invariants

- **Experimental, and it may never ship.** A research crate, not a committed
  product surface: its conformance gates are on-demand only (not in
  `npm run check`, not in `npm run conformance`, not release-gating — see
  ../../docs/typechecker.md), and the bet is allowed to come out negative.
- **Zero cost to shipped artifacts.** No format/parse artifact links this
  crate — `tsv_cli`/`tsv_ffi`/`tsv_wasm`/`tsv_napi` never reference it; the
  only consumer is `tsv_debug` (the conformance harness). Verify with
  `cargo tree -i tsv_check`. The existing parser and formatter are never
  modified in service of checking.
- **Faithful semantics, novel engine.** Observable behavior (which
  diagnostics exist, their codes/spans/order, budget limits, circularity
  outcomes) is ported from tsgo — the reference checkout is a pinned
  `../typescript-go` — while representation (dense u32 ids, SoA side
  columns, rows read in place from the parse's stores) is tsv's own.
- **Reference anchors.** Semantic-core functions carry a
  `// tsgo: <file.go> <function>` comment tying them to their counterpart
  in the pinned checkout. A deliberate structural departure is documented
  at the departure site; drift from the reference is always intentional,
  never incidental.
- **The oracle is tsgo's committed `.errors.txt` baselines** over the tsc
  test corpus, graded by `tsv_debug tsc_conformance` (see
  ../../docs/typechecker.md).
- `unsafe_code = "forbid"` (workspace lints inherited).

## Rules

- **The pipeline is tsgo's baseline path, not `tsc`'s.** The **product-mode short-circuit**
  (`program.go GetDiagnosticsOfAnyProgram`: syntactic errors ⇒ skip semantic
  program-wide) is a deliberate mode distinction deferred to the `tsv check`
  path, NOT modelled here (see the header of `src/program.rs`). `tsv check` is not built.
- **Read every row in place, and key a node only by `addr_of`** on that row. Every AST row
  is `Copy`, so a `*deref` puts a copy on the stack with no clone syntax to flag, and a key
  taken from the copy is the address of a slot the next copy reuses. `binder/keyed.rs`
  refuses an id slot, a `&&Row` or a raw integer at compile time; only the store-range guard
  (`debug_assert_stored_key`) of a debug build catches a stack copy, so run a new walk in a
  debug build.
- **Key and look up by `(address, kind)`**: a `MethodDefinition` and its inline
  `value: FunctionExpression` share an address.
- **The flow builder resolves a node strictly, and a miss aborts** (`require_node_id`): a
  fallback would attach an edge to the wrong node. The unreachable-code walk and the symbol
  bind look up leniently on purpose, since a miss there means "not a candidate" or an id
  nothing reads.
- **The lowering walk and the symbol bind stay two walks.** The symbol bind takes functions
  first, which would break the strict pre-order ids the descendant test rests on.
- **No map's iteration order may reach a diagnostic, a span or the flow pool.** The tables
  use `tsv_lang`'s `FxHashMap`, whose order is the hasher's. Use them through
  `get`/`insert`/`entry`/`contains_key`, or sort first on a **total** order, as
  `SymbolBinder::resolve_table` and `FlowBuilder::finish` do. The canonical
  `compare_diagnostics` sort is the backstop, not a license.
- **The syntactic check pass never consults the binder's symbol tables**: walking the shared
  interface member table would break declaration-merging.
- **Bind products stay owned and file-local.** An atom means nothing in another file, so the
  merge compares names as strings, and a program's merge never writes to the shared lib base.
- **The binder and the check pass take a computed key's span from `src/span_scan.rs`**, so a
  conflict both report collapses to one diagnostic.
- **Lib files get no flow graph** (a recorded deviation): nothing reads one.
- **Suggestions stay out of `CheckResult::diagnostics`**: they go to `suggestions`, which the
  conformance grading never reads.
- **A type-dependent verdict is out of scope, not a bug**: reachability after a
  never-returning call or an exhaustive switch, and late-bound member names, wait for a type
  engine. The harness pins each as a deferred miss.
