//! A wire literal's tape meaning, read at compile time: what a writer's constant JSON fragment
//! (`,"optional":false,"typeAnnotation":`) says on the tape — a record opening, a field present,
//! a boolean, a list's brackets — as a short list of [`LitOp`]s.
//!
//! A tape copy's site hands its JSON literal to [`literal_ops_at_open`] in a `const` (through
//! its site macro), so the literal is the site's one statement of its bytes: the JSON copy writes
//! it, the tape copy replays its ops with [`super::TapeWriter::t_lit_site`] — read
//! ([`literal_ops`]), then folded ([`fold`]: a key and the constant value after it become the
//! words they lay down, with no field left pending at run time). A literal holding a key names
//! the entry its keys belong to, and every key is resolved here: a key the entry lacks, or a key
//! in a literal that names no entry, fails the build — nothing about a literal is looked up by
//! name at run time. A keyword field's value the literal holds is resolved here too, to its
//! index in the field's vocabulary ([`LitOp::Keyword`]). Any other value is resolved against
//! the field its key declared ([`super::TapeWriter`]'s pending field), so `false` is a boolean
//! word where the field is a boolean and a tag where it is a tagged value.
//!
//! The reader takes the writers' literals, not JSON in general: compact, escape-free strings, no
//! number but an unsigned integer, and a `type`-less object only under a key whose field names
//! its entry. One split is read: a string value whose text the site writes between two literals
//! (`,"operator":"` … `","prefix":true`) — a literal's trailing opening quote and its leading
//! closing one belong to that value, whose own data call writes it.

use super::{Enc, Field, NO_AUX, shapes};

/// One step of a literal on the tape. Module doc.
#[derive(Clone, Copy)]
pub enum LitOp {
    /// A record of the entry opens with its header written at the open ([`literal_ops_at_open`]:
    /// a `{"type":"T"`, or a `{` under a key whose field names a `type`-less entry, of an entry
    /// with no optional field but its comments, its header the all-required one).
    OpenHeader {
        /// The record's entry.
        entry: u16,
        /// Its header word (`tape::header_of(entry, 0)`).
        header: u32,
    },
    /// `}`: the open record closes.
    Close,
    /// `"k":`: the field `k` of the entry the site names.
    Key {
        /// The entry the site names (the open record must be its record — checked as the
        /// tape is written, in a debug build).
        entry: u16,
        /// Its field `k`.
        field: Field,
    },
    /// A keyword field's value: its index in the field's vocabulary.
    Keyword {
        /// The vocabulary (the field's `aux`).
        vocab: u16,
        /// The word's index in it.
        index: u32,
    },
    /// `true`.
    True,
    /// `false`.
    False,
    /// `null`.
    Null,
    /// `{}`.
    EmptyObject,
    /// A string value.
    Str(&'static str),
    /// An unsigned integer value.
    Int(u32),
    /// `[]` read by [`literal_ops_at_open`]: an empty list, its count the word `0`, which a
    /// list field's key before it folds with it (the reader's folding).
    EmptyList,
    /// A run of keys of entry `entry`, each followed by a value whose words its field fixes at
    /// build time, folded by [`literal_ops_at_open`]: the keys' presence bits `bits`, then the
    /// values' words `words[..n]`. The unfolded read (the reader's `Read`) never yields one.
    Words {
        /// The entry the keys belong to (the open record must be its record — checked as the
        /// tape is written, in a debug build, as for [`LitOp::Key`]).
        entry: u16,
        /// How many of `words` the values lay down.
        n: u8,
        /// The keys' presence bits, OR-ed (`0` for keys every record carries).
        bits: u32,
        /// The values' words, in order.
        words: [u32; FOLD_WORDS],
    },
}

/// One step of a literal as the reader reads it, before [`literal_ops_at_open`] turns its record
/// openings into [`LitOp::OpenHeader`] and its `[]` into [`LitOp::EmptyList`] — the steps no
/// [`LitOp`] can be, so a site's ops hold none of them.
#[derive(Clone, Copy)]
enum Read {
    /// A step `literal_ops_at_open` keeps as it is.
    Lit(LitOp),
    /// `{"type":"T"`: a typed record of the entry opens.
    Open(u16),
    /// `{` under a key whose field names a `type`-less entry: that entry's record opens.
    OpenObject(u16),
    /// `[`.
    ListOpen,
    /// `]`.
    ListClose,
}

/// The most words one [`LitOp::Words`] holds: two values of the widest folded encoding (a
/// nullable ref's `null`, two words), so a run of two keys folds into one op wherever both fit.
pub const FOLD_WORDS: usize = 4;

/// A literal's ops with its constant key–value pairs folded ([`literal_ops_at_open`]): `N` slots,
/// the first [`Self::count`] in use. A site whose entry is a literal trims it to that count in a
/// `const` ([`Self::trimmed`]), so the build keeps only the ops it replays; a site whose entry is
/// a const generic cannot (an array's length may not depend on a generic parameter on stable
/// Rust) and keeps the `N` slots, reading [`Self::ops`].
#[derive(Clone, Copy)]
pub struct Folded<const N: usize> {
    ops: [LitOp; N],
    len: usize,
}

impl<const N: usize> Folded<N> {
    /// How many ops are in use.
    #[must_use]
    #[inline]
    pub const fn count(&self) -> usize {
        self.len
    }

    /// The ops in use.
    #[must_use]
    #[inline]
    pub const fn ops(&self) -> &[LitOp] {
        self.ops.split_at(self.len).0
    }

    /// The ops in use, as an array of exactly their count — `M` must be [`Self::count`].
    #[must_use]
    #[inline]
    pub const fn trimmed<const M: usize>(&self) -> [LitOp; M] {
        assert!(
            M == self.len,
            "a trimmed literal's length is its folded op count"
        );
        let mut out = [LitOp::Close; M];
        let mut i = 0;
        while i < M {
            out[i] = self.ops[i];
            i += 1;
        }
        out
    }
}

/// A literal's ops, read and folded (each key and the constant value after it become the words
/// they lay down), for a writer whose every record writes its header at the open and whose every
/// list its writer counts (`tsv_ts`'s and `tsv_svelte`'s tape copies, the literal-reading ones):
/// each record opening (the reader's `Read::Open`, `Read::OpenObject`) is a
/// [`LitOp::OpenHeader`] — the literal states the record's whole open, so its entry may hold no
/// optional field but its comments (`tape::open_bits`), and its header is the all-required one —
/// and each `[]` is a [`LitOp::EmptyList`], the word `0`, folded with a key before it. A literal
/// opening any other record, or holding a list bracket that is not one of a `[]` (a list with
/// items, which its writer opens and closes itself, `TapeWriter::t_list_reserve` /
/// `t_list_patch`), fails the build. `N` must be `literal_len(lit)`.
#[must_use]
#[expect(
    clippy::panic,
    reason = "a compile-time reader: evaluated in a `const`, the panic is a build error"
)]
pub const fn literal_ops_at_open<const N: usize>(
    start: Option<u16>,
    lit: &'static str,
) -> Folded<N> {
    let ops = literal_ops::<N>(start, lit);
    let mut out = [LitOp::Close; N];
    let mut m = 0;
    let mut i = 0;
    while i < N {
        out[m] = match ops[i] {
            Read::Open(entry) | Read::OpenObject(entry) => {
                assert!(
                    super::open_bits(entry) == 0,
                    "a literal opens only a record with no optional field but its comments"
                );
                LitOp::OpenHeader {
                    entry,
                    header: super::header_of(entry, 0),
                }
            }
            Read::ListOpen if i + 1 < N && matches!(ops[i + 1], Read::ListClose) => {
                i += 1;
                LitOp::EmptyList
            }
            Read::ListOpen | Read::ListClose => {
                panic!("a literal holds no list bracket but a `[]`: its writer counts each list")
            }
            Read::Lit(op) => op,
        };
        m += 1;
        i += 1;
    }
    fold(out, m)
}

/// The first `len` of `ops` with each key whose value lays down constant words folded with that
/// value into a [`LitOp::Words`], and a run of such keys of one entry folded into one op while
/// the words fit — the form a tape copy's site replays (`TapeWriter::t_lit_site`).
///
/// A key leaves its field pending, and the value's data call writes it as the field lays it
/// down (`TapeWriter`'s keyed values). When the value is in the literal and the field's
/// encoding fixes what that call writes — a boolean's word, a tagged value's `true` / `false` /
/// `null` tag, a keyword's index in the field's own vocabulary, a `null` field's nothing, a
/// nullable ref's `null`, a nullable record's `null` record ([`fold_value`]) — the words are
/// known here, from the field the key resolved to, so the pair needs no pending field at run
/// time: the sink sets the presence bits and appends the words. Every other pair (a value the
/// field could not hold, which the replay refuses; a value the next data call writes) stays a
/// [`LitOp::Key`] and its value, replayed as before.
const fn fold<const N: usize>(ops: [LitOp; N], len: usize) -> Folded<N> {
    let mut out = [LitOp::Close; N];
    let mut m = 0;
    let mut i = 0;
    while i < len {
        if i + 1 < len
            && let LitOp::Key { entry, field } = ops[i]
            && let Some((n, w)) = fold_value(field, ops[i + 1])
        {
            let bits = if field.bit == super::NO_BIT {
                0
            } else {
                1u32 << field.bit
            };
            // the previous op a run of the same entry with room for these words: extend it
            if m > 0
                && let LitOp::Words {
                    entry: run_entry,
                    n: run_n,
                    bits: run_bits,
                    words: mut run_words,
                } = out[m - 1]
                && run_entry == entry
                && run_n as usize + n <= FOLD_WORDS
            {
                let mut k = 0;
                while k < n {
                    run_words[run_n as usize + k] = w[k];
                    k += 1;
                }
                out[m - 1] = LitOp::Words {
                    entry,
                    n: run_n + n as u8,
                    bits: run_bits | bits,
                    words: run_words,
                };
            } else {
                let mut words = [0; FOLD_WORDS];
                words[0] = w[0];
                words[1] = w[1];
                out[m] = LitOp::Words {
                    entry,
                    n: n as u8,
                    bits,
                    words,
                };
                m += 1;
            }
            i += 2;
            continue;
        }
        out[m] = ops[i];
        m += 1;
        i += 1;
    }
    Folded { ops: out, len: m }
}

/// The words a value `value` of field `field` lays down, when the field's encoding fixes them
/// at build time: their count and the words — exactly what the sink's keyed value call writes
/// under that pending field (`bool`, `null`, `t_keyword_id`). `None` for a pair the sink would
/// refuse or whose words depend on run time.
const fn fold_value(field: Field, value: LitOp) -> Option<(usize, [u32; 2])> {
    use super::{NULL_REF, TAG_FALSE, TAG_NULL, TAG_TRUE};
    match (field.enc, value) {
        // `bool`: a boolean's word
        (Enc::Boolean, LitOp::True) => Some((1, [1, 0])),
        (Enc::Boolean, LitOp::False) => Some((1, [0, 0])),
        // `bool` / `null`: a tagged value's tag, with no payload
        (Enc::Value, LitOp::True) => Some((1, [TAG_TRUE, 0])),
        (Enc::Value, LitOp::False) => Some((1, [TAG_FALSE, 0])),
        (Enc::Value, LitOp::Null) => Some((1, [TAG_NULL, 0])),
        // `t_keyword_id`: the index, when its vocabulary is the field's
        (Enc::Keyword, LitOp::Keyword { vocab, index }) if vocab == field.aux => {
            Some((1, [index, 0]))
        }
        // `null`: nothing for a `null` field, `NULL_REF` and its zero word for a nullable ref,
        // the `null` record (one zero header word) for a record field
        (Enc::Null, LitOp::Null) => Some((0, [0, 0])),
        (Enc::RefNullable, LitOp::Null) => Some((2, [NULL_REF, 0])),
        (Enc::Record, LitOp::Null) => Some((1, [0, 0])),
        // `t_list_reserve` / `t_list_patch`: an empty list's count
        (Enc::List, LitOp::EmptyList) => Some((1, [0, 0])),
        _ => None,
    }
}

/// What the reader knows about one open level of the literal.
#[derive(Clone, Copy)]
enum Level {
    /// A record: its entry, or `None` for one the literal did not open and no key of it has
    /// read yet (the site's named entry is its keys' record).
    Record(Option<u16>),
    /// A list.
    List,
}

const MAX_DEPTH: usize = 16;

/// The ops of literal `lit`, its keys belonging to entry `start` (`None`: a literal that holds
/// no key — one that does fails the build). `N` must be `literal_len(lit)`.
#[must_use]
const fn literal_ops<const N: usize>(start: Option<u16>, lit: &'static str) -> [Read; N] {
    let mut out = [Read::ListOpen; N];
    assert!(
        scan(start, lit, &mut out, true) == N,
        "a literal's op count must be its `literal_len`"
    );
    out
}

/// How many ops literal `lit` has (the reader's, before folding) — a count of its tokens alone,
/// whatever entry its keys belong to, so a site whose entry is a const generic sizes its ops
/// without naming it.
///
/// `#[inline]`, as every reader here is in effect: a writer evaluates it in a `const`, so no
/// build carries it as code — the attribute keeps the crate from emitting it (and the reader
/// beneath it) into every build that enables `_tape`, the bindings' among them.
#[must_use]
#[inline]
pub const fn literal_len(lit: &'static str) -> usize {
    scan(None, lit, &mut [], false)
}

/// The field of the one key literal `lit` holds, of entry `entry` — a stated key's
/// (`TapeWriter::t_key_stated`): a key whose value the next data call writes in its own
/// encoding (a record or a list it opens, a ref), so the tape states the key's presence bit with
/// no field pending. A literal that is not exactly one key, or a key of any other encoding,
/// fails the build — a keyword key's among them: its index's vocabulary must be the key's, which
/// only [`stated_keyword`] (`keyword!` / `keyword_key!`) ties, so a keyword key stated without it
/// is refused.
#[must_use]
#[expect(
    clippy::panic,
    reason = "a compile-time reader: evaluated in a `const`, the panic is a build error"
)]
pub const fn stated_key(entry: u16, lit: &'static str) -> Field {
    let field = one_key(entry, lit);
    match field.enc {
        Enc::Record | Enc::List | Enc::Ref => field,
        Enc::Keyword => panic!(
            "a keyword key is stated through `keyword!` (`stated_keyword`), which ties its index's vocabulary to the key"
        ),
        _ => panic!("a stated key's value writes its own encoding"),
    }
}

/// The field of the one keyword key literal `lit` holds, of entry `entry` — a stated key whose
/// value is a keyword index (`TapeWriter::t_keyword_id`), in the vocabulary [`stated_vocab`]
/// reads from the same literal: the path a keyword key is stated through (`keyword!` /
/// `keyword_key!`), so the key and its index's vocabulary are one build-time fact. A literal
/// that is not exactly one key, or a key of any other encoding, fails the build.
#[must_use]
#[expect(
    clippy::panic,
    reason = "a compile-time reader: evaluated in a `const`, the panic is a build error"
)]
pub const fn stated_keyword(entry: u16, lit: &'static str) -> Field {
    let field = one_key(entry, lit);
    match field.enc {
        Enc::Keyword => field,
        _ => panic!("a stated keyword key's field is a keyword field"),
    }
}

/// The vocabulary of the one keyword key literal `lit` holds, of entry `entry`
/// ([`stated_keyword`]'s field's): the site takes its keyword index's vocabulary from the key it
/// states, so the two cannot disagree. A literal that is not exactly one key, or a key of any
/// other encoding, fails the build.
#[must_use]
pub const fn stated_vocab(entry: u16, lit: &'static str) -> u16 {
    stated_keyword(entry, lit).aux
}

/// The field of the one key literal `lit` holds, of entry `entry`.
#[expect(
    clippy::panic,
    reason = "a compile-time reader: evaluated in a `const`, the panic is a build error"
)]
const fn one_key(entry: u16, lit: &'static str) -> Field {
    assert!(literal_len(lit) == 1, "a stated key's literal is one key");
    let ops: [Read; 1] = literal_ops(Some(entry), lit);
    match ops[0] {
        Read::Lit(LitOp::Key { field, .. }) => field,
        _ => panic!("a stated key's literal is one key"),
    }
}

/// `lit[from..to]`, borrowed for `'static` (the literal is ASCII-checked by [`scan`]).
#[expect(
    clippy::panic,
    reason = "a compile-time reader: evaluated in a `const`, the panic is a build error"
)]
const fn slice(lit: &'static str, from: usize, to: usize) -> &'static str {
    let (_, rest) = lit.as_bytes().split_at(from);
    let (mid, _) = rest.split_at(to - from);
    match core::str::from_utf8(mid) {
        Ok(text) => text,
        Err(_) => panic!("a literal's strings are ASCII"),
    }
}

/// Opens a level.
const fn push(levels: &mut [Level; MAX_DEPTH], depth: &mut usize, level: Level) {
    assert!(*depth < MAX_DEPTH, "a literal nests too deep");
    levels[*depth] = level;
    *depth += 1;
}

/// Reads `lit` into `out` (when it is long enough to hold every op; `&mut []` only counts) and
/// returns the op count. `resolve`: look each name up (else count tokens only, naming nothing).
#[expect(
    clippy::panic,
    clippy::too_many_lines,
    reason = "a compile-time reader: evaluated in a `const`, the panic is a build error; one \
              match over the literal's bytes"
)]
const fn scan(start: Option<u16>, lit: &'static str, out: &mut [Read], resolve: bool) -> usize {
    let bytes = lit.as_bytes();
    let mut levels = [Level::List; MAX_DEPTH];
    levels[0] = Level::Record(None);
    let mut depth = 1;
    // whether a key has taken the site's named entry
    let mut start_taken = false;
    // the field the last key declared, for a `type`-less `{` or a keyword value after it
    let mut last: Option<Field> = None;
    let mut count = 0;
    let mut at = 0;
    while at < bytes.len() {
        let op;
        match bytes[at] {
            b',' => {
                at += 1;
                continue;
            }
            b'{' => {
                if at + 1 < bytes.len() && bytes[at + 1] == b'}' {
                    op = Read::Lit(LitOp::EmptyObject);
                    at += 2;
                } else if starts_with_at(bytes, at + 1, b"\"type\":\"") {
                    let from = at + 9;
                    let to = string_end(bytes, from);
                    let entry = if resolve {
                        match shapes::entry_named(slice(lit, from, to).as_bytes()) {
                            Some(entry) => entry,
                            None => panic!("no tape entry of that name"),
                        }
                    } else {
                        0
                    };
                    op = Read::Open(entry);
                    push(&mut levels, &mut depth, Level::Record(Some(entry)));
                    at = to + 1;
                } else {
                    let entry = match last {
                        Some(field) if field.aux != NO_AUX => field.aux,
                        _ if !resolve => 0,
                        _ => panic!("a type-less object opens under a key that names no entry"),
                    };
                    op = Read::OpenObject(entry);
                    push(&mut levels, &mut depth, Level::Record(Some(entry)));
                    at += 1;
                }
            }
            b'}' => {
                op = Read::Lit(LitOp::Close);
                pop(&mut levels, &mut depth);
                at += 1;
            }
            b'[' => {
                op = Read::ListOpen;
                push(&mut levels, &mut depth, Level::List);
                at += 1;
            }
            b']' => {
                op = Read::ListClose;
                pop(&mut levels, &mut depth);
                at += 1;
            }
            // a string value's quotes split across two literals, its text a data call between
            // them (an operator written between the quotes): the closing quote at a literal's
            // start and the opening one at its end, after a key, are the value's, not a string
            b'"' if at == 0 && (bytes.len() == 1 || matches!(bytes[1], b',' | b'}' | b']')) => {
                at += 1;
                continue;
            }
            b'"' if at + 1 == bytes.len() && at > 0 && bytes[at - 1] == b':' => {
                at += 1;
                continue;
            }
            b'"' => {
                let from = at + 1;
                let to = string_end(bytes, from);
                let text = slice(lit, from, to);
                if to + 1 < bytes.len() && bytes[to + 1] == b':' {
                    let entry = match levels[depth - 1] {
                        Level::Record(Some(entry)) => entry,
                        // the site's named entry: the first key of a record the literal did
                        // not open
                        Level::Record(None) => match start {
                            Some(entry) if !start_taken => {
                                start_taken = true;
                                levels[depth - 1] = Level::Record(Some(entry));
                                entry
                            }
                            _ if !resolve => 0,
                            Some(_) => panic!("a literal's keys belong to two records it names"),
                            None => panic!("a literal holding a key must name its entry"),
                        },
                        Level::List => panic!("a key inside a list"),
                    };
                    let field = if resolve {
                        match shapes::field_named(entry, text.as_bytes()) {
                            Some(index) => shapes::ENTRIES[entry as usize].fields[index as usize],
                            None => panic!("the tape entry has no field of that key"),
                        }
                    } else {
                        Field {
                            key: "",
                            enc: Enc::Own,
                            bit: super::NO_BIT,
                            aux: NO_AUX,
                        }
                    };
                    last = Some(field);
                    op = Read::Lit(LitOp::Key { entry, field });
                    at = to + 2;
                    if count < out.len() {
                        out[count] = op;
                    }
                    count += 1;
                    continue;
                }
                op = Read::Lit(match last {
                    Some(Field {
                        enc: Enc::Keyword,
                        aux,
                        ..
                    }) if resolve => match shapes::keyword_named(aux, text.as_bytes()) {
                        Some(index) => LitOp::Keyword { vocab: aux, index },
                        None => panic!("the keyword is outside its field's vocabulary"),
                    },
                    _ => LitOp::Str(text),
                });
                at = to + 1;
            }
            b't' if starts_with_at(bytes, at, b"true") => {
                op = Read::Lit(LitOp::True);
                at += 4;
            }
            b'f' if starts_with_at(bytes, at, b"false") => {
                op = Read::Lit(LitOp::False);
                at += 5;
            }
            b'n' if starts_with_at(bytes, at, b"null") => {
                op = Read::Lit(LitOp::Null);
                at += 4;
            }
            b'0'..=b'9' => {
                let mut value: u32 = 0;
                while at < bytes.len() && bytes[at].is_ascii_digit() {
                    value = value * 10 + (bytes[at] - b'0') as u32;
                    at += 1;
                }
                op = Read::Lit(LitOp::Int(value));
            }
            _ => panic!("a byte the literal reader does not take"),
        }
        // a value, a record or a list ends the key's turn (a key, a comma or a split string quote `continue`s past this)
        last = None;
        if count < out.len() {
            out[count] = op;
        }
        count += 1;
    }
    count
}

/// Closes a level; closing past the literal's first level reaches a record the literal did not
/// open, whose keys are the site's named entry's.
const fn pop(levels: &mut [Level; MAX_DEPTH], depth: &mut usize) {
    if *depth > 1 {
        *depth -= 1;
    } else {
        levels[0] = Level::Record(None);
    }
}

const fn starts_with_at(b: &[u8], at: usize, needle: &[u8]) -> bool {
    if at + needle.len() > b.len() {
        return false;
    }
    let mut k = 0;
    while k < needle.len() {
        if b[at + k] != needle[k] {
            return false;
        }
        k += 1;
    }
    true
}

/// The index of the `"` closing the string whose text starts at `from`.
#[expect(
    clippy::panic,
    reason = "a compile-time reader: evaluated in a `const`, the panic is a build error"
)]
const fn string_end(b: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < b.len() {
        match b[i] {
            b'"' => return i,
            b'\\' => panic!("a literal's strings are escape-free"),
            c if c >= 0x80 => panic!("a literal's strings are ASCII"),
            _ => i += 1,
        }
    }
    panic!("an unterminated string in a literal")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tape::shapes::ENTRIES;
    use crate::tape::{Enc, SinkError, TapeSink, entry_id, field_aux, keyword_id};
    use crate::{LeadingBom, LineRule, Wire, WireCoordinates, WireTables};

    const COORDS: WireCoordinates = WireCoordinates::new(LineRule::Lf, LeadingBom::Elided);

    #[test]
    fn literal_reads_keys_values_and_records() {
        const E: Option<u16> = Some(entry_id("Identifier"));
        const S: &str = ",\"optional\":false,\"typeAnnotation\":";
        const OPS: [Read; literal_len(S)] = literal_ops(E, S);
        assert_eq!(OPS.len(), 3);
        assert!(
            matches!(OPS[0], Read::Lit(LitOp::Key { field, .. }) if field.key == "optional"
            && field.enc == Enc::Boolean)
        );
        assert!(matches!(OPS[1], Read::Lit(LitOp::False)));
        assert!(
            matches!(OPS[2], Read::Lit(LitOp::Key { field, .. }) if field.key == "typeAnnotation")
        );

        // a literal that closes a record it did not open: its key is the named entry's
        const TE: Option<u16> = Some(entry_id("TemplateElement"));
        const D: &str = "},\"tail\":true";
        const DOPS: [Read; literal_len(D)] = literal_ops(TE, D);
        assert!(matches!(
            DOPS,
            [
                Read::Lit(LitOp::Close),
                Read::Lit(LitOp::Key { entry, field }),
                Read::Lit(LitOp::True),
            ] if Some(entry) == TE && field.key == "tail"
        ));

        const T: &str = "{\"type\":\"Literal\",\"value\":{}";
        const TOPS: [Read; literal_len(T)] = literal_ops(None, T);
        assert!(matches!(TOPS[0], Read::Open(e) if e == entry_id("Literal")));
        assert!(matches!(TOPS[2], Read::Lit(LitOp::EmptyObject)));

        // a keyword field's value resolves to its index
        const V: Option<u16> = Some(entry_id("VariableDeclaration"));
        const K: &str = ",\"kind\":\"let\"";
        const KOPS: [Read; literal_len(K)] = literal_ops(V, K);
        const VOCAB: u16 = field_aux(entry_id("VariableDeclaration"), "kind");
        assert!(matches!(
            KOPS[1],
            Read::Lit(LitOp::Keyword { vocab, index })
                if vocab == VOCAB && index == keyword_id(VOCAB, "let")
        ));

        // the count reads no name
        assert_eq!(literal_len("}],\"x\":[]"), 5);
    }

    #[test]
    fn folding_merges_a_run_of_one_entry() {
        const E: Option<u16> = Some(entry_id("Property"));
        const S: &str = ",\"method\":false,\"shorthand\":true,\"computed\":false,\"key\":";
        const FOLDED: Folded<{ literal_len(S) }> = literal_ops_at_open(E, S);
        const OPS: [LitOp; FOLDED.count()] = FOLDED.trimmed();
        assert!(matches!(
            OPS,
            [
                LitOp::Words { n: 3, words: [0, 1, 0, _], .. },
                LitOp::Key { field, .. },
            ] if field.key == "key"
        ));
        assert_eq!(FOLDED.ops().len(), 2);
    }

    /// The presence bits `ops` set on a record of entry `entry` (a key or a folded run of
    /// another entry sets none).
    fn bits(entry: u16, ops: &[LitOp]) -> u32 {
        ops.iter().fold(0, |mask, op| match *op {
            LitOp::Key { entry: e, field } if e == entry && field.bit != super::super::NO_BIT => {
                mask | 1 << field.bit
            }
            LitOp::Words { entry: e, bits, .. } if e == entry => mask | bits,
            _ => mask,
        })
    }

    /// What `ops` writes on a fresh tape, into a record of entry `open`, after `before`: the
    /// record opens with the header of the bits they set, which is the tape's (a debug build
    /// checks it at the close), so the replay and the fold are compared on the words they write.
    fn replay(
        open: u16,
        before: &[LitOp],
        ops: &[LitOp],
        site: bool,
    ) -> Result<Vec<u8>, SinkError> {
        let source = "a";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        let mut sink = TapeSink::new();
        let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
        w.t_open_with(open, bits(open, before) | bits(open, ops));
        w.t_lit(before);
        if site {
            w.t_lit_site(ops);
        } else {
            w.t_lit(ops);
        }
        w.t_close();
        sink.finish_bytes()
    }

    /// The values a literal can hold that some field's encoding folds.
    fn values(field: Field) -> [LitOp; 5] {
        let keyword = LitOp::Keyword {
            vocab: field.aux,
            index: 0,
        };
        [
            LitOp::True,
            LitOp::False,
            LitOp::Null,
            keyword,
            LitOp::EmptyList,
        ]
    }

    /// Every key of every entry, with each value its field folds, writes the tape its replay
    /// writes — alone, after another folded key of its entry, and under the two writer bugs
    /// the replay refuses it for, each with the replay's first error: a key still pending, in
    /// every build, and the open record another entry's, in a debug build (a release build
    /// checks no key's entry, and writes the same words for both).
    #[test]
    fn a_folded_pair_writes_what_its_replay_writes() {
        let mut folded_pairs = 0;
        for (index, entry) in ENTRIES.iter().enumerate() {
            let e = index as u16;
            let other = if e == 0 { 1 } else { 0 };
            let mut prev: Option<[LitOp; 2]> = None;
            for &field in entry.fields {
                for value in values(field) {
                    if fold_value(field, value).is_none() {
                        continue;
                    }
                    folded_pairs += 1;
                    let pair = [LitOp::Key { entry: e, field }, value];
                    let folded = fold(pair, 2);
                    assert!(matches!(folded.ops(), [LitOp::Words { .. }]));
                    let expect = replay(e, &[], &pair, false);
                    assert!(expect.is_ok(), "{}.{} replays", entry.name, field.key);
                    assert_eq!(replay(e, &[], folded.ops(), true), expect);
                    assert_eq!(
                        replay(other, &[], folded.ops(), true),
                        replay(other, &[], &pair, false),
                    );
                    let pending = [LitOp::Key { entry: e, field }];
                    assert_eq!(
                        replay(e, &pending, folded.ops(), true),
                        replay(e, &pending, &pair, false),
                    );
                    if let Some([k, v]) = prev {
                        let run = [k, v, pair[0], pair[1]];
                        let folded = fold(run, 4);
                        assert!(folded.count() <= 2);
                        assert_eq!(
                            replay(e, &[], folded.ops(), true),
                            replay(e, &[], &run, false)
                        );
                    }
                    prev = Some(pair);
                }
            }
        }
        assert!(folded_pairs > 0);
    }
}
