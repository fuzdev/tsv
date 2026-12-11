//! The wire writer's tape copy: `write/` mounted a second time, writing the tape
//! (`docs/tape_format.md`) into a `tsv_lang::tape::TapeWriter` — `write/mod.rs`'s module doc,
//! §One walk, two products. Here are what the copy needs that the JSON copy takes from
//! elsewhere: its `tape!` / `json_only!`, its list helpers, its own copy of the BigInt helper
//! (`bigint.rs` says why), and its forms of the functions each copy writes its own way
//! (`write_json.rs` holds the JSON copy's).

use crate::ast;
use tsv_lang::Span;
use tsv_lang::tape::TapeWriter;
use write::Ctx;
use write::expressions::{ExprFlags, write_chain_general};

/// The tape copy compiles its tape code.
macro_rules! tape {
    ($($t:tt)*) => { $($t)* };
}

/// The tape copy drops the JSON copy's own code.
macro_rules! json_only {
    ($($t:tt)*) => {};
}

/// The tape copy's half of an expression each copy spells its own way.
macro_rules! copy_pick {
    ($json:expr, $tape:expr) => {
        $tape
    };
}

/// A run-time entry argument (`ent!`): the entry's id.
type Ent = u16;

/// A record's header slot (`node_header!`'s): where the comment attach patches the record's
/// comment bits into the header written at its open (`TapeWriter::t_comments_patch`).
type Slot = u32;

/// A spine link's child key (`child_key!`): the link's entry and its stated key's presence bit
/// (the key's field is a record's).
type ChildKey = (u16, u8);

#[path = "bigint.rs"]
#[expect(
    clippy::duplicate_mod,
    reason = "a per-copy helper, mounted once per copy of the writer (`bigint.rs`)"
)]
mod bigint;
use bigint::bigint_to_decimal;

#[path = "write/mod.rs"]
#[expect(
    clippy::duplicate_mod,
    reason = "the writer's tape copy, mounted beside its JSON copy (`write/mod.rs`'s module doc)"
)]
mod write;
// The embedded entry points `tsv_svelte`'s tape copy composes (`__private`'s `*_tape` names).
pub(crate) use write::write_program_tape;
pub use write::{
    write_expression_embedded as write_expression_embedded_tape,
    write_identifier_expression_with_character as write_identifier_expression_with_character_tape,
    write_pattern_embedded as write_pattern_embedded_tape,
    write_program_embedded as write_program_embedded_tape,
    write_variable_declaration_embedded as write_variable_declaration_embedded_tape,
};

/// A list: its count, then its items — `tsv_lang::write_array` on the tape. Each item writes
/// one record (or `null` record), so the count is the items', patched into the slot the list
/// reserved.
#[inline]
fn write_array<T>(
    w: &mut TapeWriter<'_>,
    items: impl IntoIterator<Item = T>,
    mut f: impl FnMut(&mut TapeWriter<'_>, T),
) {
    let slot = w.t_list_reserve();
    let mut n = 0;
    for item in items {
        f(w, item);
        n += 1;
    }
    w.t_list_patch(slot, n);
}

/// A nullable child: the item through `f`, or the `null` its field holds — `tsv_lang::
/// write_or_null` on the tape, after a `raw!` key or a stated one (`keyed!`).
#[inline]
fn write_or_null<T>(
    w: &mut TapeWriter<'_>,
    item: Option<&T>,
    f: impl FnOnce(&mut TapeWriter<'_>, &T),
) {
    match item {
        Some(v) => f(w, v),
        None => w.null_or_record(),
    }
}

/// A node header's tape half: the record is open (the site's `node_header!`), so its two
/// offsets. `CHARACTER` lives in `loc`, which no tape carries.
#[inline]
fn header_run<const CHARACTER: bool>(
    w: &mut TapeWriter<'_>,
    _: &'static str,
    span: Span,
    ctx: &Ctx<'_>,
) {
    w.span_start_end(ctx.positions, span.start, span.end);
}

/// An identifier's `name` field: the source slice it occupies, or its decoded pool text. The
/// field is a required ref in every entry that holds an identifier's name, so it declares no
/// key: a key would set no bit and leave the value a ref, at a run-time lookup per name — the
/// tape copy's hottest.
#[inline]
fn write_name_field(w: &mut TapeWriter<'_>, name: ast::IdentName, name_start: u32, ctx: &Ctx<'_>) {
    w.t_top_field_debug("name", |field| {
        assert!(
            field.is_some_and(
                |f| f.enc == tsv_lang::tape::Enc::Ref && f.bit == tsv_lang::tape::NO_BIT
            ),
            "an identifier's name is a required ref of the open record"
        );
    });
    match name.escaped {
        Some(id) => w.string(ctx.view.escaped_text(id)),
        None => {
            let start = name_start as usize;
            w.string(&ctx.source[start..start + name.raw_len as usize]);
        }
    }
}

/// A numeric literal's tagged value: the `f64` the JSON text spells (a `-0` reads back as
/// `0`), or `null` for one past the `f64` range.
#[inline]
fn write_number_value(w: &mut TapeWriter<'_>, n: f64) {
    if n.is_finite() {
        w.number(n + 0.0);
    } else {
        w.null();
    }
}

/// A `Literal`'s fields, field by field (the JSON copy's fused write has no tape form).
#[inline]
fn write_literal_fields_any(w: &mut TapeWriter<'_>, lit: &ast::Literal, ctx: &Ctx<'_>) {
    write::write_literal_fields(w, lit, ctx);
}

/// A plain `Identifier` (the JSON copy stages its common case as one run).
#[inline]
fn write_identifier_plain(w: &mut TapeWriter<'_>, id: &ast::Identifier, ctx: &Ctx<'_>) {
    write::write_identifier_parts(w, id.span, id.ident_name(), false, None, None, ctx);
}

/// A call/member/non-null spine (the JSON copy stages its ordinary case).
#[inline]
fn write_chain_any(
    w: &mut TapeWriter<'_>,
    expr: &ast::Expression,
    ctx: &Ctx<'_>,
    flags: ExprFlags,
) {
    write_chain_general(w, expr, ctx, flags);
}

/// The tape of an embedded expression island written under `env` (a Svelte template island's
/// shape — its comment attach included), for the tape gates, which grade the comment emitter
/// through it apart from a Svelte host.
pub(crate) fn write_expression_island_tape(
    expr: &ast::Expression,
    env: super::EmbedWriter<'_>,
    sink: &mut tsv_lang::tape::TapeSink,
) {
    let mut w = sink.writer(env.source, env.positions, crate::WIRE_COORDINATES.bom);
    write::write_expression_embedded(&mut w, expr, env);
}

#[cfg(test)]
mod tests {
    use tsv_lang::tape::{Header, TapeSink, TapeWriter, entry_id, field_bit, read_header};
    use tsv_lang::{Wire, WireTables};

    /// `PropertyDefinition`'s open fields, in the order the site below names them.
    const KEYS: [&str; 10] = [
        "declare",
        "abstract",
        "accessor",
        "accessibility",
        "readonly",
        "override",
        "optional",
        "definite",
        "typeAnnotation",
        "decorators",
    ];

    /// A site past `HEADER_TABLE_MAX_BITS`: its header is asked at run time
    /// (`TapeWriter::t_open_with`), not read from a table.
    fn open_wide(w: &mut TapeWriter<'_>, c: [bool; 10]) {
        ::tsv_lang::open_header!(w, "PropertyDefinition"; mask {
            "declare" => c[0],
            "abstract" => c[1],
            "accessor" => c[2],
            "accessibility" => c[3],
            "readonly" => c[4],
            "override" => c[5],
            "optional" => c[6],
            "definite" => c[7],
            "typeAnnotation" => c[8],
            "decorators" => c[9],
        });
    }

    /// The header of a `PropertyDefinition` the wide site opens under `open`, whose fields
    /// then set the bits of `written`.
    fn header(open: [bool; 10], written: [bool; 10]) -> Option<Header> {
        let source = "";
        let tables = WireTables::new(source, crate::WIRE_COORDINATES, Wire::Span);
        let mut sink = TapeSink::new();
        let mut w = sink.writer(source, tables.positions(), crate::WIRE_COORDINATES.bom);
        open_wide(&mut w, open);
        let entry = entry_id("PropertyDefinition");
        for (key, _) in KEYS.iter().zip(written).filter(|&(_, on)| on) {
            w.t_bit(field_bit(entry, key));
        }
        w.t_close();
        let tape = sink.finish_bytes().expect("finishes");
        let word = tape
            .as_chunks::<4>()
            .0
            .get(tsv_lang::tape::HEADER_WORDS)
            .map(|&b| u32::from_le_bytes(b))?;
        read_header(word)
    }

    /// A wide site's run-time header is the one its fields set, under every condition alone,
    /// none, all, and a mix: the open's header is the tape's in every build, and a debug build's
    /// verifier checks it against the fields' bits at the close.
    #[test]
    fn a_wide_sites_header_is_its_fields() {
        let entry = entry_id("PropertyDefinition");
        let mut cases: Vec<[bool; 10]> = vec![[false; 10], [true; 10]];
        cases.extend((0..10).map(|i| std::array::from_fn(|j| j == i)));
        cases.push(std::array::from_fn(|j| j % 3 == 0));
        for c in cases {
            let mask = KEYS
                .iter()
                .zip(c)
                .filter(|&(_, on)| on)
                .fold(0, |m, (key, _)| m | 1 << field_bit(entry, key));
            assert_eq!(header(c, c), Some(Header::Typed { entry, mask }), "{c:?}");
        }
    }

    /// A wide site whose condition disagrees with what its fields write trips the verifier at
    /// the close, in a debug build.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "is not the one its fields set")]
    fn a_wide_sites_wrong_condition_trips_the_verifier() {
        let mut written = [false; 10];
        written[9] = true;
        header([false; 10], written);
    }
}
