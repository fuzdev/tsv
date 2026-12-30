# tsv_binding

> The substrate tsv's three bindings share: the goal axis their exports are generated over, the format path that prints into `tsv_lang`'s per-thread doc arena, and the tape export over the writers' tape copies.

## Why this crate exists

The parse and format export bodies of `tsv_ffi`, `tsv_napi` and `tsv_wasm`, and the imports bodies of the last two, are generated from this crate's macros, so the bindings agree by construction on which languages have a goal axis, how a format folds and parses, and how a parse error is mapped. *Which languages have a goal axis at all* is one fact, and three copies of it agree only until one is edited; the crate's scope is the bindings' shared substrate.

**The type strip has no macro**: `tsv_napi` and `tsv_wasm` each write its body by hand, so change both.

What stays the binding's own is its host's idiom: its `lang_bindings!`, decoding the source type and building the error it reports.

- **An export's body**: read the doc comment of its macro in `src/lib.rs` — it says how an unset goal is read, whether the source is folded, and what the macro expands to.
- **The parked tape sink**: read `src/tape.rs`; the format it writes, [../../docs/tape_format.md](../../docs/tape_format.md).
- **The doc arena**: read `tsv_lang`'s `doc/arena_slot.rs`.
- **A language's per-thread stores**: read that crate's `ast/stores.rs`; `park` in `tsv_lang`'s `store` is the protocol.

## Rules

- **One `$goalness` tag drives every macro**: a language with no axis *rejects* a set goal rather than ignoring it, and the macro that picks the parse call and the macro that licenses the refusal can't come to disagree about which languages those are. The strip and imports exports of `tsv_napi` and `tsv_wasm` sit outside `lang_bindings!` and pass the axis to their decoder as a literal `true` or `false`: change those with the tag.
- **This crate depends on no language crate.** A macro's `$lang` resolves in the *caller's* scope, and a function takes what it needs of a language as an argument (`decode_source_type`'s `parse_goal`).
- **The doc arena's slot lives in `tsv_lang`, not here**, so that the bindings and the language crates' free `format` functions reach one slot: the language crates cannot depend on this one. A thread that runs both holds one arena, not two.
- **A parse runs no fallback and no fold.** Its wire carries `Program.sourceType`, which must be the grammar the caller asked for, never whichever of two happened to parse, and the wire's offsets are a contract over the caller's own bytes. A format does both. A strip and an imports parse (`parse_imports_*`) run the fallback alone: their product carries no `sourceType`, and their positions are over the caller's own source.
- **`failure_kind`, `decode_source_type` and `decode_dialect` are the one spelling for the two JS bindings, and `format_panic` for the two native ones**, so swapping one for the other changes nothing a caller reads. The C FFI returns no kind and words its own source-type refusals, since it takes a code, and takes no dialect; a panic in `tsv_wasm`, whose shipped profile aborts, reaches the host as a trap. Copies made by hand, to change with them: the kinds, in `crates/tsv_wasm/npm/` (the `*_KINDS` sets of `api.js` and `api_strip.js`, the `facade_*.d.ts` types, `cli.js`); the goalless refusal, in its `api.js`; and the `panic: ` prefix, which `benches/js/lib/divergence/panic_errors.ts` matches and `benches/js/lib/loc_wire_client.ts` writes.

## Abort safety: take and park

A parked slot — the doc arena's, a language's stores, the tape sink's — is emptied for the call and filled again after. **Never hold a `RefCell` borrow guard across the call**: a WASM trap runs no `Drop` but leaves the instance callable, so a held guard bricks every later call. **Nothing borrowed from a slot may outlive the next call's `reset()`**: a format returns an owned `String`, and a tape's words are valid only until the thread's next tape. The argument and its two consequences — a panicking call loses its thread's warm arena, and re-entrancy gets a fresh fallback rather than a panic — are in `tsv_lang`'s `doc/arena_slot.rs` module docs, with the tests that pin them.

The bindings park uncapped, whatever the call grew, and the free functions capped: the bindings' thread is the host's, which retires it to release the memory (on WASM, it calls `reinstantiate()`).

## Features

`format` adds `parse_format!`, `tape` adds `parse_tape!` and `src/tape.rs`. The **workspace dependency entry is `default-features = false`**, so a binding gets neither by default. Each turns on `format` from its own `format` feature, and `tape` from its `parse` feature beside the language crates' `_tape`, so a format-only build compiles no tape code. A standalone `cargo test -p tsv_binding` uses the crate's own `default = ["format"]`, which leaves `tape` out.
