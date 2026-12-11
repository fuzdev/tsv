//! The wire writer's site macros, shared by both of its mounts (`write/mod.rs`'s module doc, §One
//! walk, two products).
//!
//! A site states its bytes ONCE, as the JSON literal it writes. The JSON copy writes it; the tape
//! copy replays what the literal means on the tape — read from it at compile time by
//! `tsv_lang::tape::literal_ops`, in a `const` — inside the mount's `tape!`, which the JSON mount
//! expands to nothing, so the JSON copy holds no tape call. A site whose literal holds a key
//! names the entry its keys belong to, so each key's field is resolved at build time and a key
//! the entry lacks fails the tape copy's build — nothing is looked up by name at run time:
//!
//! - `raw!(w, "CallExpression", ",\"optional\":false")`: the entry by name;
//! - `raw!(w, @E, …)`: a helper shared by several entries takes its caller's entry as a const
//!   generic (`fn write_x<const E: u16>`, called `write_x::<{ at!("T") }>(…)`), so each of the
//!   tape copy's instances resolves its keys at build time (the JSON copy has one instance,
//!   `at!` being `0` there);
//! - `raw!(w, @in e => "A" | "B", …)`: a site whose record is one of a few entries chosen at run
//!   time resolves its keys against each, and the run-time entry `e` picks one.
//!
//! The open record must be the named entry's, which the sink checks as it writes the key, in
//! every build. A key's value is written as its field lays it down (`tsv_lang::tape::
//! TapeWriter`'s keyed values), whether the literal holds it or a data call after it writes it;
//! a keyword field's value is its index, resolved at build time — the literal's own word by the
//! reader, a word chosen at run time by `keyword!`, an exhaustive match over its enum's variants.
//!
//! The JSON-only half of each macro is inside `json_only!`: the tape copy's sink has no `raw`, so
//! a literal written past these macros fails its build rather than vanishing from the tape.

/// The compile-time id of the tape entry named `$e` (`"Literal"`, `"Literal/RegexLiteral"`).
#[cfg_attr(
    not(feature = "_tape"),
    expect(unused_macros, reason = "expanded inside `tape!` alone")
)]
macro_rules! entry {
    ($e:literal) => {{
        const E: u16 = ::tsv_lang::tape::entry_id($e);
        E
    }};
}

/// A helper's const-generic entry argument: the entry named `$e` in the tape copy, `0` in the
/// JSON copy, which reads no entry (so it instantiates the helper once).
macro_rules! at {
    ($e:literal) => {
        copy_pick!(0, entry!($e))
    };
}

/// A run-time entry argument (`Ent`, the mount's type): the entry named `$e` in the tape copy,
/// nothing in the JSON copy (`()`, which a call passes no register for).
macro_rules! ent {
    ($e:literal) => {
        copy_pick!((), entry!($e))
    };
}

/// A literal's tape ops, in a `const`: its keys entry `$e`'s (`@gen E`: a const generic's; `@none`:
/// a literal holding no key — one that holds a key fails the build). A literal holding a key is
/// folded (`tsv_lang::tape::literal_ops_folded`: each key and the constant value after it become
/// the words they lay down), trimmed to its folded op count where the entry is a literal. Every
/// record a literal opens writes its header at the open, so a literal may open only a record
/// with no optional field but its comments, and a `[]` is its count's word, folded with its key
/// (`tsv_lang::tape::literal_ops_at_open`).
#[cfg_attr(
    not(feature = "_tape"),
    expect(unused_macros, reason = "expanded inside `tape!` alone")
)]
macro_rules! lit_ops {
    ($e:literal, $s:expr) => {{
        const S: &str = $s;
        const E: Option<u16> = Some(::tsv_lang::tape::entry_id($e));
        const FOLDED: ::tsv_lang::tape::Folded<{ ::tsv_lang::tape::literal_len(S) }> =
            ::tsv_lang::tape::literal_ops_at_open(E, S);
        const OPS: [::tsv_lang::tape::LitOp; FOLDED.count()] = FOLDED.trimmed();
        &OPS
    }};
    (@gen $e:ident, $s:expr) => {{
        const S: &str = $s;
        const N: usize = ::tsv_lang::tape::literal_len(S);
        const { &::tsv_lang::tape::literal_ops_at_open::<N>(Some($e), S) }.ops()
    }};
    (@none $s:expr) => {{
        const S: &str = $s;
        const FOLDED: ::tsv_lang::tape::Folded<{ ::tsv_lang::tape::literal_len(S) }> =
            ::tsv_lang::tape::literal_ops_at_open(None, S);
        const OPS: [::tsv_lang::tape::LitOp; FOLDED.count()] = FOLDED.trimmed();
        &OPS
    }};
}

/// The tape half of a literal site: the literal's ops under the site's naming of its entry
/// (`raw!`'s forms).
#[cfg_attr(
    not(feature = "_tape"),
    expect(unused_macros, reason = "expanded inside `tape!` alone")
)]
macro_rules! t_lit {
    ($w:ident, [$e:literal], $s:literal) => {
        $w.t_lit_site(lit_ops!($e, $s))
    };
    ($w:ident, [@ $g:ident], $s:literal) => {
        $w.t_lit_site(lit_ops!(@gen $g, $s))
    };
    ($w:ident, [@in $t:expr => $($c:literal)|+], $s:literal) => {{
        let t: u16 = $t;
        $(if t == entry!($c) {
            $w.t_lit_site(lit_ops!($c, $s));
        } else)+ {
            $w.t_wrong_entry();
        }
    }};
    ($w:ident, [], $s:literal) => {
        $w.t_lit_site(lit_ops!(@none $s))
    };
}

/// A literal site (`JsonWriter::raw`): its keys entry `$e`'s (`@E`: a const generic's; `@in t =>
/// "A" | "B"`: whichever of those entries the run-time entry `t` is), or none (a literal with no
/// key).
macro_rules! raw {
    ($w:ident, $e:literal, $s:literal) => {{
        tape! { t_lit!($w, [$e], $s); }
        json_only! { $w.raw($s); }
    }};
    ($w:ident, @ $g:ident, $s:literal) => {{
        tape! { t_lit!($w, [@ $g], $s); }
        json_only! { $w.raw($s); }
    }};
    ($w:ident, @in $t:expr => $($c:literal)|+, $s:literal) => {{
        tape! { t_lit!($w, [@in $t => $($c)|+], $s); }
        json_only! { $w.raw($s); }
    }};
    ($w:ident, $s:literal) => {{
        tape! { t_lit!($w, [], $s); }
        json_only! { $w.raw($s); }
    }};
}

/// The tape half of a stated-key site (`keyed!`): the key's presence bit, resolved at build
/// time for entry `$e` (`tsv_lang::tape::stated_key`, which fails the build for a literal that
/// is not one key whose value its data call writes in its own encoding — a keyword key's
/// included), with no field pending — and the field (`t_stated_debug`), which a debug build of
/// the sink checks the data call after it against. `keyword [$e]` is a keyword key's
/// (`keyword_key!`): resolved through `tsv_lang::tape::stated_keyword`, the one path that accepts
/// one, so a keyword key is stated only beside an index whose vocabulary `stated_vocab` reads from
/// the same literal.
#[cfg_attr(
    not(feature = "_tape"),
    expect(unused_macros, reason = "expanded inside `tape!` alone")
)]
macro_rules! t_stated {
    ($w:ident, [$e:literal], $s:literal) => {{
        const E: u16 = ::tsv_lang::tape::entry_id($e);
        const F: ::tsv_lang::tape::Field = ::tsv_lang::tape::stated_key(E, $s);
        $w.t_key_stated(E, F.bit);
        $w.t_stated_debug(F);
    }};
    ($w:ident, [@ $g:ident], $s:literal) => {{
        let f: ::tsv_lang::tape::Field = const { ::tsv_lang::tape::stated_key($g, $s) };
        $w.t_key_stated($g, f.bit);
        $w.t_stated_debug(f);
    }};
    ($w:ident, keyword [$e:literal], $s:literal) => {{
        const E: u16 = ::tsv_lang::tape::entry_id($e);
        const F: ::tsv_lang::tape::Field = ::tsv_lang::tape::stated_keyword(E, $s);
        $w.t_key_stated(E, F.bit);
        $w.t_stated_debug(F);
    }};
}

/// A stated-key site: a literal holding one key whose value the data call after it writes — a
/// record or a list it opens, a ref — so the tape states the key (`t_stated!`) rather than
/// replaying the literal through the reader. Its entry as `raw!`'s. A record field that may be
/// `null` writes it through `write_or_null` (the tape's `null_or_record`). A keyword key is not
/// one: it goes through `keyword!` (or `keyword_key!` beside an index read from its own
/// literal), and a `keyed!` naming one fails the build.
macro_rules! keyed {
    ($w:ident, $e:literal, $s:literal) => {{
        tape! { t_stated!($w, [$e], $s); }
        json_only! { $w.raw($s); }
    }};
    ($w:ident, @ $g:ident, $s:literal) => {{
        tape! { t_stated!($w, [@ $g], $s); }
        json_only! { $w.raw($s); }
    }};
    ($w:ident, @in $t:expr => $($c:literal)|+, $s:literal) => {{
        tape! {
            let t: u16 = $t;
            $(if t == entry!($c) {
                t_stated!($w, [$c], $s);
            } else)+ {
                $w.t_wrong_entry();
            }
        }
        json_only! { $w.raw($s); }
    }};
}

/// A keyword field's key, stated (`t_stated!`'s `keyword` form): the key of a site whose value
/// is a keyword index in the vocabulary `tsv_lang::tape::stated_vocab` reads from the same key
/// literal `$s` — `keyword!`'s key, and a hand-written keyword site's.
macro_rules! keyword_key {
    ($w:ident, $e:literal, $s:literal) => {{
        tape! { t_stated!($w, keyword [$e], $s); }
        json_only! { $w.raw($s); }
    }};
}

/// A literal site through `JsonWriter::raw_fixed` (a fixed-width append); its entry as `raw!`'s.
macro_rules! fixed {
    ($w:ident, $e:literal, $s:literal) => {{
        tape! { t_lit!($w, [$e], $s); }
        json_only! { $w.raw_fixed(lit_bytes!($s)); }
    }};
}

/// A `JsonWriter::raw_pick` site: one fused literal per value of the condition; its entry as
/// `raw!`'s.
macro_rules! pick {
    ($w:ident, $e:literal, $b:expr, $t:literal, $f:literal) => {
        pick!(@ $w, [$e], $b, $t, $f)
    };
    ($w:ident, @ $g:ident, $b:expr, $t:literal, $f:literal) => {
        pick!(@ $w, [@ $g], $b, $t, $f)
    };
    (@ $w:ident, [$($e:tt)*], $b:expr, $t:literal, $f:literal) => {{
        let b: bool = $b;
        tape! {
            if b {
                t_lit!($w, [$($e)*], $t);
            } else {
                t_lit!($w, [$($e)*], $f);
            }
        }
        json_only! { $w.raw_pick(b, lit_bytes!($t), lit_bytes!($f)); }
    }};
}

/// A run-time enum value's build-time answer: an exhaustive match over the variants named, each
/// arm `$f` of that variant (bound to `$x`) evaluated in a `const` — a name the tables lack
/// fails the build, and a variant left out fails the match (`else $d`: the arm of every other
/// variant, for a value the caller has narrowed).
#[cfg_attr(
    not(feature = "_tape"),
    expect(unused_macros, reason = "expanded inside `tape!` alone")
)]
macro_rules! by_variant {
    ($v:expr, $($t:ident)::+ => [$($var:ident),+ $(,)?], |$x:ident| -> $r:ty { $f:expr }
        $(else $d:expr)?) => {{
        type T = $($t)::+;
        match $v {
            $(T::$var => {
                const R: $r = {
                    let $x = T::$var;
                    $f
                };
                R
            })+
            $(_ => $d,)?
        }
    }};
}

/// A keyword field: its key (`keyword_key!`), then its value chosen at run time — `$v.$m()`, a
/// word of enum `$t` — the word on the JSON wire (`quoted`: between the quotes the literals hold,
/// `token`: an escape-free token), its index on the tape, resolved at build time per variant
/// (`by_variant!`) in the vocabulary of the field the key literal `$s` names
/// (`tsv_lang::tape::stated_vocab`, which fails the build for a key that is not a keyword
/// field's). The index's vocabulary is the stated key's, so the two cannot disagree. Its entry
/// as `keyed!`'s, but for `@in "A" | "B"` with `|$x| $e`: the entry per variant, which states
/// the key too (`tsv_lang::tape::stated_keyword`), so each variant's key and vocabulary name one
/// entry — one of those listed, checked at build time.
macro_rules! keyword {
    (@value $w:ident, $s:literal, $mode:ident, $v:expr => $m:ident,
        $($t:ident)::+ => [$($var:ident),+], |$x:ident| $e:expr) => {{
        let v = $v;
        tape! {
            let (vocab, index) = by_variant!(v, $($t)::+ => [$($var),+], |$x| -> (u16, u32) {{
                let vocab = ::tsv_lang::tape::stated_vocab(::tsv_lang::tape::entry_id($e), $s);
                (vocab, ::tsv_lang::tape::keyword_id(vocab, $x.$m()))
            }});
            $w.t_keyword_id(vocab, index);
        }
        json_only! { keyword!(@json $mode $w, v.$m()); }
    }};
    (@json quoted $w:ident, $s:expr) => {
        $w.raw($s)
    };
    (@json token $w:ident, $s:expr) => {
        $w.token($s)
    };
    ($w:ident, @in $($c:literal)|+, $s:literal, $mode:ident, $v:expr => $m:ident,
        $($t:ident)::+ => [$($var:ident),+ $(,)?], |$x:ident| $e:expr) => {{
        json_only! { $w.raw($s); }
        let v = $v;
        tape! {
            let (entry, field, index) = by_variant!(v, $($t)::+ => [$($var),+],
                |$x| -> (u16, ::tsv_lang::tape::Field, u32) {{
                    let entry = ::tsv_lang::tape::entry_id($e);
                    assert!(
                        $(entry == ::tsv_lang::tape::entry_id($c))||+,
                        "a keyword site's entry per variant is one the site names"
                    );
                    let field = ::tsv_lang::tape::stated_keyword(entry, $s);
                    (entry, field, ::tsv_lang::tape::keyword_id(field.aux, $x.$m()))
                }});
            $w.t_key_stated(entry, field.bit);
            $w.t_stated_debug(field);
            $w.t_keyword_id(field.aux, index);
        }
        json_only! { keyword!(@json $mode $w, v.$m()); }
    }};
    ($w:ident, $e:literal, $s:literal, $mode:ident, $v:expr => $m:ident,
        $($t:ident)::+ => [$($var:ident),+ $(,)?]) => {{
        keyword_key!($w, $e, $s);
        keyword!(@value $w, $s, $mode, $v => $m, $($t)::+ => [$($var),+], |x| $e);
    }};
}

/// A literal's bytes as a fixed-length array, for the appends that take `&[u8; N]`.
macro_rules! lit_bytes {
    ($s:literal) => {{
        const S: &str = $s;
        const B: [u8; S.len()] = $crate::ast::convert::write_macros::lit_array(S);
        &B
    }};
}

/// An import's `phase` field (`$p`, a `crate::imports::ImportPhase`), always written: its key,
/// then the word (`'source'` / `'defer'`) or `null` — a nullable keyword field, so a tagged value
/// on the tape (the key is `raw!`'s, its value the data call's).
macro_rules! phase_keyword {
    ($w:ident, $p:expr, $e:literal, $s:literal) => {{
        raw!($w, $e, $s);
        match $p.as_str() {
            Some(word) => $w.token(word),
            None => $w.null(),
        }
    }};
}

/// The tape half of a node's header (`node_header!`): the record of entry `$e` opens with its
/// header written, its optional fields `$k` present where `$c` holds. Each key resolves at build
/// time (`tsv_lang::tape::open_bit_list`), which fails the build for a key the entry lacks, a
/// required or comment field, or a list that leaves out one of the entry's optional fields — so
/// a mask cannot miss a field its record may hold, and the bare form (no mask) asserts the entry
/// has none. Up to `HEADER_TABLE_MAX_BITS` conditions index a build-time table of headers
/// (`tsv_lang::tape::header_table`); more ask `header_of` at run time. The conditions must state
/// what the site's fields then write: a debug build's sink checks the header against the fields'
/// bits at the close. Comment fields are never named: the attach patches them in at the close,
/// at the header's slot, which the macro evaluates to (`TapeWriter::t_comments_patch`).
///
/// `@in e => "A" mask { … } | "B" mask { … }`: a record whose entry `e` (a `u16`) is one of a few chosen at
/// run time, each candidate with its own mask, checked and tabled at build time as a literal
/// site's is; `e` picks the candidate (a constant `e` — a const generic — folds the choice). An
/// `e` that is none of them refuses the tape (`t_wrong_entry`). `@in e => "A" | "B" mask { … }`:
/// the candidates share one mask.
#[cfg_attr(
    not(feature = "_tape"),
    expect(unused_macros, reason = "expanded inside `tape!` alone")
)]
macro_rules! open_header {
    ($w:ident, $e:literal) => {
        open_header!($w, $e; mask {})
    };
    ($w:ident, $e:literal; mask { $($k:literal => $c:expr),* $(,)? }) => {{
        const E: u16 = ::tsv_lang::tape::entry_id($e);
        const KEYS: &[&str] = &[$($k),*];
        const N: usize = KEYS.len();
        const BITS: [u8; N] = ::tsv_lang::tape::open_bit_list::<N>(E, KEYS);
        let conditions: [bool; N] = [$($c),*];
        if N <= ::tsv_lang::tape::HEADER_TABLE_MAX_BITS {
            // Evaluated whichever branch runs, so a wide site's dead table is built empty.
            const M: usize = if N <= ::tsv_lang::tape::HEADER_TABLE_MAX_BITS { 1 << N } else { 1 };
            const TABLE: [u32; M] = if N <= ::tsv_lang::tape::HEADER_TABLE_MAX_BITS {
                ::tsv_lang::tape::header_table::<M>(E, &BITS)
            } else {
                [0; M]
            };
            // the packing is below `M` already; the mask says so to the bounds check
            $w.t_open_header(E, TABLE[::tsv_lang::tape::pack_conditions(conditions) & (M - 1)])
        } else {
            $w.t_open_with(E, ::tsv_lang::tape::mask_of(&BITS, conditions))
        }
    }};
    ($w:ident, @in $x:expr => $($c:literal mask $m:tt)|+) => {{
        let e: u16 = $x;
        $(if e == entry!($c) {
            open_header!($w, $c; mask $m)
        } else)+ {
            $w.t_wrong_entry();
            $w.t_open(e)
        }
    }};
    ($w:ident, @in $x:expr => $($c:literal)|+ mask $m:tt) => {
        open_header!($w, @in $x => $($c mask $m)|+)
    };
}

/// Debug builds: a run-time header's tape entry `$e` is its JSON type `$t`'s.
#[cfg_attr(
    not(feature = "_tape"),
    expect(unused_macros, reason = "expanded inside `tape!` alone")
)]
macro_rules! assert_entry_type {
    ($e:expr, $t:expr) => {
        #[cfg(debug_assertions)]
        {
            assert_eq!(
                ::tsv_lang::tape::shapes::ENTRIES[usize::from($e)].ty,
                Some($t),
                "a header's tape entry is its JSON type's"
            );
        }
    };
}

/// A node's header (`node_header`): the record of entry `$t` opens on the tape with its header
/// written (`open_header!`) — `$t @ $e`: the wire type `$t`, the tape entry `$e` (a named
/// variant); `@dyn t => e`: a type chosen at run time, `t` its name on the JSON wire and `e` its
/// entry on the tape, an `Ent` or a `u16` resolved at build time.
///
/// The bare form is an entry with no optional field but its comments, asserted at build time
/// (`@dyn`: at run time, in a debug build). `; mask { "key" => cond, … }` names every optional
/// field of the entry but the comment fields, each with the condition under which the site writes
/// it. `@dyn` takes a mask per candidate entry, `; @in "A" mask { … } | "B" mask { … }` (or one
/// shared, `; @in "A" | "B" mask { … }`): `open_header!`'s `@in`, each candidate checked at build
/// time.
macro_rules! node_header {
    ($w:ident, $t:literal, $span:expr, $ctx:expr $(; mask $m:tt)?) => {{
        let slot = copy_pick!((), open_header!($w, $t $(; mask $m)?));
        node_header($w, $t, $span, $ctx, slot);
    }};
    ($w:ident, $t:literal @ $e:literal, $span:expr, $ctx:expr $(; mask $m:tt)?) => {{
        let slot = copy_pick!((), open_header!($w, $e $(; mask $m)?));
        node_header($w, $t, $span, $ctx, slot);
    }};
    ($w:ident, @dyn $t:expr => $e:expr, $span:expr, $ctx:expr; @in $($in:tt)+) => {{
        let t: &'static str = $t;
        let slot = copy_pick!((), {
            let e: u16 = $e;
            assert_entry_type!(e, t);
            open_header!($w, @in e => $($in)+)
        });
        node_header($w, t, $span, $ctx, slot);
    }};
    ($w:ident, @dyn $t:expr => $e:expr, $span:expr, $ctx:expr) => {{
        let t: &'static str = $t;
        let slot = copy_pick!((), {
            let e: u16 = $e;
            assert_entry_type!(e, t);
            #[cfg(debug_assertions)]
            assert_eq!(
                ::tsv_lang::tape::open_bits(e),
                0,
                "a bare `@dyn` header's entry has no optional field but its comments"
            );
            $w.t_open_header(e, ::tsv_lang::tape::header_of(e, 0))
        });
        node_header($w, t, $span, $ctx, slot);
    }};
}

/// A `null` in a list (an array hole): the `null` record on the tape.
macro_rules! null_item {
    ($w:ident) => {{
        tape! { $w.t_null_record(); }
        json_only! { $w.null(); }
    }};
}

/// `s`'s bytes as an array of its own length (`lit_bytes!`'s const helper).
pub(super) const fn lit_array<const N: usize>(s: &str) -> [u8; N] {
    let b = s.as_bytes();
    let mut a = [0u8; N];
    let mut i = 0;
    while i < N {
        a[i] = b[i];
        i += 1;
    }
    a
}

/// A key chosen at run time (a spine link's child key — `ChildKey`, the mount's type, made by
/// `child_key!`): the literal on the JSON wire, a stated key on the tape (`keyed!`).
macro_rules! key_raw {
    ($w:ident, $k:expr) => {{
        let k: ChildKey = $k;
        tape! {
            $w.t_key_stated(k.0, k.1);
            $w.t_stated_debug(::tsv_lang::tape::Field {
                key: "",
                enc: ::tsv_lang::tape::Enc::Record,
                bit: k.1,
                aux: ::tsv_lang::tape::NO_AUX,
            });
        }
        json_only! { $w.raw(k); }
    }};
}

/// A spine link's child key (`ChildKey`): the literal `$s`, entry `$e`'s, on the JSON wire; the
/// entry and the literal's ops on the tape, resolved at build time.
macro_rules! child_key {
    ($e:literal, $s:literal) => {
        copy_pick!($s, {
            const E: u16 = ::tsv_lang::tape::entry_id($e);
            const F: ::tsv_lang::tape::Field = ::tsv_lang::tape::stated_key(E, $s);
            const _: () = assert!(
                matches!(F.enc, ::tsv_lang::tape::Enc::Record),
                "a spine link's child is a record"
            );
            (E, F.bit)
        })
    };
}
