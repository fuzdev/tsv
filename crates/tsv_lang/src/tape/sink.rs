//! The direct tape producer: what a language crate's wire writer writes the tape into, from
//! the same walk and the same sites that write the JSON wire (`docs/tape_format.md` §Producing a
//! tape).
//!
//! [`TapeSink`] owns the buffers, which keep their capacity from call to call; [`TapeWriter`] is
//! one document's view of it (the source, the emitted-offset map), the sink a writer's tape copy
//! is written against. A writer states what each of its JSON sites means on the tape — a record
//! opening, a field present, a list's brackets — through the `t_*` methods, and its data
//! through the [`WireSink`] methods it calls on the JSON wire, which here write the words the
//! data carries and nothing for the JSON-only bytes.
//!
//! Records are written pre-order (§Records). Every writer's site knows its record's mask at the
//! open and writes the header there ([`TapeWriter::t_open_header`], [`TapeWriter::t_open_with`]),
//! the comment attach patching its comment bits in at the close
//! ([`TapeWriter::t_comments_patch`]); that header is the one the tape carries, the close writing
//! nothing. Each list's count is the writer's own, its slot reserved at the open
//! ([`TapeWriter::t_list_reserve`]) and patched at the close ([`TapeWriter::t_list_patch`]), as
//! is a self-describing record's key count. Strings are **true-offset** refs: a string the
//! writer borrowed from the source is the slice it occupies, any other is appended to the pool
//! at once, in write order — the relaxed refs the format accepts (§String refs). Such a tape is
//! graded by printing it back to the JSON wire and by the transcoder as a canonicalizer
//! (`transcode(tape_to_json(direct)) == transcode(json)`), not byte for byte against the
//! transcoder's own.
//!
//! **The verifier is a debug build's.** A debug build of this crate keeps a frame per open
//! record, list and self-describing record, which sets each record's presence bits as its fields
//! are written and counts each list's items; at the close it asserts the header written at the
//! open, patched, is the one those bits make, and that the count handed in is the frame's. A
//! release build keeps no frame and does none of that work — no presence bit, no item count,
//! no check of a key's entry — so a wrong mask or count there is written as given, and the
//! tape gates, which grade every tape against the JSON wire, are what catch it.
//!
//! A writer bug the sink can see is recorded as the first [`SinkError`] and refuses the tape at
//! [`TapeSink::finish_words`] / [`TapeSink::finish_bytes`]: no such tape is handed out. Which
//! bugs it can see differs by build — [`SinkError`]'s variants say which each build records.

#[cfg(any(feature = "_tape_literals", debug_assertions))]
use super::NO_BIT;
#[cfg(feature = "_tape_literals")]
use super::{
    Enc, FOLD_WORDS, Field, LitOp, TAG_FALSE, TAG_NULL, TAG_NUMBER, TAG_OBJECT, TAG_STRING,
    TAG_TRUE,
};
use super::{HEADER_NULL, HEADER_WORDS, MAGIC, NULL_REF, header_of, shapes};
use crate::{LeadingBom, SpanWords, WirePositions, WireSink, leading_bom_len};

/// Why a tape could not be finished. A release build records the refusals it can see from the
/// pending field and the record header alone, with no frame; a debug build records those and
/// the ones its frames see too (module doc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinkError {
    /// A source, tape or pool past the format's sizes.
    TooLarge,
    /// A keyword field's value written as a word rather than its index (a writer that states
    /// its keys writes every keyword by its build-time index), or an index of a vocabulary
    /// other than its field's.
    Keyword,
    /// A site whose run-time entry is none of its candidates (`TapeWriter::t_wrong_entry`,
    /// `t_wrong_entry_open`), or a comment bit patched into a record whose entry has no such
    /// field. Debug builds also: a key written for an entry other than the open record's, or a
    /// comment key asked of a record whose entry lacks the field.
    Name,
    /// A key declared while the previous key's value is not yet written, a record or a
    /// self-describing record closed with a field still pending, an object key with no value
    /// before the next, a boolean with no key ahead of it, a value its pending field cannot
    /// hold, a comment patch of a slot that holds no typed header, or a JSON-only path taken on
    /// the tape. Debug builds also: a record, list or self-describing record closed with none
    /// open or left open at the finish, a mask bit with no record open on top, an object key
    /// with no self-describing record open, a self-describing record written as that record's
    /// value with no key ahead of it, a `strings` field's ref outside its list or a record
    /// inside one.
    Unbalanced,
}

impl std::fmt::Display for SinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::TooLarge => "the source or the tape is too large for a tape",
            Self::Keyword => {
                "a writer bug: a keyword field written as its word, or a foreign index"
            }
            Self::Name => "a writer bug: a key or field the open record's entry does not hold",
            Self::Unbalanced => {
                "a writer bug: a record, list or object opened, closed or written out of order"
            }
        })
    }
}

impl std::error::Error for SinkError {}

/// [`Frame::entry`] of a list frame (debug builds' frames; module doc).
const LIST: u16 = u16::MAX;

/// [`Frame::entry`] of a self-describing record's frame (`TapeWriter::t_object_reserve`). Every
/// entry id is below it, so `entry < OBJECT` is "a typed record".
const OBJECT: u16 = u16::MAX - 1;
const _: () = assert!(shapes::ENTRIES.len() < OBJECT as usize);

/// [`Frame::mask`] of a list frame opened for a `strings` field, whose items are counted refs
/// ([`TapeWriter::t_list_ref`]) and never records.
#[cfg(all(feature = "_tape_literals", debug_assertions))]
const STRINGS_LIST: u32 = 1;

/// An open record or list: the verifier's, debug builds alone (module doc).
#[cfg(debug_assertions)]
#[derive(Clone, Copy)]
struct Frame {
    /// The header slot (a record) or the count slot (a list). A typed record's slot holds the
    /// header its site wrote at the open ([`TapeWriter::t_open_header`],
    /// [`TapeWriter::t_open_with`]) — never [`HEADER_NULL`], which no typed record's header is
    /// — or `HEADER_NULL` for a record a refused site opened (`TapeWriter::t_wrong_entry_open`).
    slot: u32,
    /// The record's entry, or [`LIST`], or [`OBJECT`].
    entry: u16,
    /// The record's presence mask so far (a list's: `STRINGS_LIST` for a `strings` field's).
    mask: u32,
    /// The list's items so far (a self-describing record's: its keys).
    count: u32,
}

/// The direct producer's reusable buffers. Module doc.
#[derive(Default)]
pub struct TapeSink {
    /// The header and the body, as words.
    tape: Vec<u32>,
    pool: Vec<u8>,
    /// The pool's length in UTF-16 code units.
    pool_units: u32,
    /// The tape text's length in UTF-16 code units (header word 7).
    units: u32,
    /// The open records and lists: the verifier's (module doc).
    #[cfg(debug_assertions)]
    frames: Vec<Frame>,
    error: Option<SinkError>,
    /// The finished tape's byte length once `finish_words` has laid the words out in place
    /// (body stored little-endian, the pool packed after it) — so a later finish reads the
    /// laid-out words rather than laying them out again.
    finished: Option<usize>,
}

impl std::fmt::Debug for TapeSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TapeSink").finish_non_exhaustive()
    }
}

/// UTF-16 units in UTF-8 `bytes`.
#[inline]
fn utf16_len(bytes: &[u8]) -> u32 {
    if bytes.is_ascii() {
        return bytes.len() as u32;
    }
    let mut n = 0u32;
    for &c in bytes {
        n += u32::from((c & 0xC0) != 0x80) + u32::from(c >= 0xF0);
    }
    n
}

impl TapeSink {
    /// A sink with empty buffers.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a document. `source` is the text the writer reads (a leading byte-order mark
    /// included), `positions` its span-only wire's emitted-offset map, and `bom` how that wire
    /// counts a leading mark — the language's `WIRE_COORDINATES.bom`: an [`LeadingBom::Elided`]
    /// mark is not part of the tape's text, so no source ref reaches into it.
    pub fn writer<'a>(
        &'a mut self,
        source: &'a str,
        positions: WirePositions<'a>,
        bom: LeadingBom,
    ) -> TapeWriter<'a> {
        self.tape.clear();
        self.tape.resize(HEADER_WORDS, 0);
        self.pool.clear();
        self.pool_units = 0;
        #[cfg(debug_assertions)]
        self.frames.clear();
        self.error = None;
        self.finished = None;
        self.units = positions.pos(source.len() as u32);
        let skip = match bom {
            LeadingBom::Elided => leading_bom_len(source),
            LeadingBom::Counted => 0,
        };
        TapeWriter {
            sink: self,
            source,
            positions,
            skip,
            #[cfg(feature = "_tape_literals")]
            pending: None,
            #[cfg(all(feature = "_tape_literals", debug_assertions))]
            stated: None,
        }
    }

    /// The header of the finished tape, or why it cannot be finished.
    fn header(&self) -> Result<[u32; HEADER_WORDS], SinkError> {
        if let Some(e) = self.error {
            return Err(e);
        }
        #[cfg(debug_assertions)]
        if !self.frames.is_empty() {
            return Err(SinkError::Unbalanced);
        }
        // past `i32::MAX` UTF-16 units a pool ref's first word would read as a source slice
        if self.pool_units >= i32::MAX as u32 || self.units >= i32::MAX as u32 {
            return Err(SinkError::TooLarge);
        }
        let words =
            u32::try_from(self.tape.len() - HEADER_WORDS).map_err(|_| SinkError::TooLarge)?;
        let pool_bytes = u32::try_from(self.pool.len()).map_err(|_| SinkError::TooLarge)?;
        Ok([
            MAGIC,
            shapes::TAPE_FORMAT_VERSION,
            shapes::SHAPES_HASH,
            words,
            pool_bytes,
            0,
            self.pool_units,
            self.units,
        ])
    }

    /// The finished tape as words, the form a binding hands its host (`tsv_binding`'s
    /// `parse_tape!`): the header and body stored little-endian, the pool packed after them,
    /// the last word zero-padded. Returns the words and the tape's length in bytes; the sink
    /// keeps the words until its next document, and asking again — either finish — reads them
    /// as laid out.
    ///
    /// # Errors
    ///
    /// The first [`SinkError`] the document recorded, [`SinkError::TooLarge`] past the format's
    /// sizes; in a debug build, [`SinkError::Unbalanced`] for a record or list left open.
    pub fn finish_words(&mut self) -> Result<(&[u32], usize), SinkError> {
        if let Some(len) = self.finished {
            return Ok((&self.tape, len));
        }
        let header = self.header()?;
        let len = self.tape.len() * 4 + self.pool.len();
        self.tape[..HEADER_WORDS].copy_from_slice(&header);
        for word in &mut self.tape {
            *word = word.to_le();
        }
        let (words, rest) = self.pool.as_chunks::<4>();
        self.tape
            .extend(words.iter().map(|&word| u32::from_ne_bytes(word)));
        if !rest.is_empty() {
            let mut last = [0u8; 4];
            last[..rest.len()].copy_from_slice(rest);
            self.tape.push(u32::from_ne_bytes(last));
        }
        self.finished = Some(len);
        Ok((&self.tape, len))
    }

    /// The finished tape as bytes, the form `tsv_debug`'s transcoder returns.
    ///
    /// # Errors
    ///
    /// As [`TapeSink::finish_words`].
    pub fn finish_bytes(&self) -> Result<Vec<u8>, SinkError> {
        if let Some(len) = self.finished {
            // already laid out: each word's bytes in memory are the tape's bytes in order
            let mut out: Vec<u8> = self.tape.iter().flat_map(|w| w.to_ne_bytes()).collect();
            out.truncate(len);
            return Ok(out);
        }
        let header = self.header()?;
        let mut out = Vec::with_capacity(self.tape.len() * 4 + self.pool.len());
        for word in header.iter().chain(&self.tape[HEADER_WORDS..]) {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(&self.pool);
        Ok(out)
    }
}

/// One document being written into a [`TapeSink`]. Module doc.
pub struct TapeWriter<'a> {
    sink: &'a mut TapeSink,
    source: &'a str,
    positions: WirePositions<'a>,
    /// The leading bytes no source ref may start in: an elided byte-order mark's.
    skip: usize,
    /// The field a key declared whose value is not written yet — its encoding and `aux` — so
    /// the value's data call writes it as that field lays it down (§Keyed values below).
    /// `None` between fields, and always for a writer that declares no key (`tsv_css`'s,
    /// which states each value's tape meaning at its site). Behind `_tape_literals`, with every
    /// keyed form: in a world without it the sink is the plain one, compiled as before.
    #[cfg(feature = "_tape_literals")]
    pending: Option<(Enc, u16)>,
    /// The encoding of a stated key's field whose value is not written yet (§Stated keys
    /// below) — debug builds alone, which check that the next data call is that encoding's.
    #[cfg(all(feature = "_tape_literals", debug_assertions))]
    stated: Option<(Enc, u16)>,
}

impl TapeWriter<'_> {
    /// Records `e` unless an earlier error stands.
    #[cold]
    #[inline(never)]
    fn fail(&mut self, e: SinkError) {
        self.sink.error.get_or_insert(e);
    }

    /// The byte offset of `s` in the source, when the writer borrowed it from there (past an
    /// elided byte-order mark).
    #[inline]
    fn offset_of(&self, s: &[u8]) -> Option<usize> {
        let base = self.source.as_ptr() as usize;
        let p = s.as_ptr() as usize;
        (p >= base + self.skip && p - base + s.len() <= self.source.len()).then(|| p - base)
    }

    #[inline]
    fn push2(&mut self, a: u32, b: u32) {
        self.sink.tape.extend_from_slice(&[a, b]);
    }

    /// Debug builds: counts an item opening under a list frame (a `strings` field's list holds
    /// refs alone, so a record there refuses the tape). Empty in a release build.
    #[inline]
    #[cfg_attr(
        not(debug_assertions),
        expect(
            clippy::needless_pass_by_ref_mut,
            reason = "the debug build's frames count through it"
        )
    )]
    fn count_item(&mut self) {
        #[cfg(debug_assertions)]
        if let Some(f) = self.sink.frames.last_mut()
            && f.entry == LIST
        {
            f.count += 1;
            #[cfg(feature = "_tape_literals")]
            if f.mask == STRINGS_LIST {
                self.record_in_strings();
            }
        }
    }

    /// A record opened inside a `strings` field's list.
    #[cfg(all(feature = "_tape_literals", debug_assertions))]
    #[cold]
    #[inline(never)]
    fn record_in_strings(&mut self) {
        self.fail(SinkError::Unbalanced);
    }

    #[inline]
    fn push_frame(&mut self, entry: u16) {
        self.push_frame_with(entry, 0);
    }

    /// Writes `word` into a new slot — a record's header, a list's count until its patch — and,
    /// in a debug build, opens its frame of `entry`.
    #[inline]
    fn push_frame_with(&mut self, entry: u16, word: u32) {
        #[cfg(debug_assertions)]
        self.sink.frames.push(Frame {
            slot: self.sink.tape.len() as u32,
            entry,
            mask: 0,
            count: 0,
        });
        #[cfg(not(debug_assertions))]
        let _ = entry;
        self.sink.tape.push(word);
    }

    /// Hands `check` the open record's entry's field `key` (`None` with no record open, or a
    /// key it lacks) — for a writer's assertion about a field it writes without declaring the
    /// key. Debug builds of this crate alone: it asks the generated lookup by name, which no
    /// release build carries. A site calls it in every build, so a writer crate and this one
    /// may differ in debug assertions; in a release build of this crate it is empty.
    #[cfg(feature = "_tape_literals")]
    #[expect(
        clippy::inline_always,
        reason = "empty in a release build: no call may survive at a site"
    )]
    #[inline(always)]
    pub fn t_top_field_debug(&self, key: &str, check: impl FnOnce(Option<Field>)) {
        #[cfg(debug_assertions)]
        check(match self.sink.frames.last() {
            Some(f) if f.entry < OBJECT => shapes::field_named(f.entry, key.as_bytes())
                .map(|i| shapes::ENTRIES[usize::from(f.entry)].fields[usize::from(i)]),
            _ => None,
        });
        #[cfg(not(debug_assertions))]
        let _ = (key, check);
    }

    /// The open record's entry, or `None` with no record open on top (debug builds' frames).
    #[cfg(all(feature = "_tape_literals", debug_assertions))]
    #[inline]
    fn top_entry(&self) -> Option<u16> {
        match self.sink.frames.last() {
            Some(f) if f.entry < OBJECT => Some(f.entry),
            _ => None,
        }
    }

    // ── tape structure: what a site's JSON literal means on the tape ──────────────────────
    //
    // A record or a `null` record, opening under a list, counts as one of its items (a debug
    // build's frames count them).

    /// A typed record of entry `entry` opens with its header `header` known at the open — a
    /// site whose mask is a build-time constant, or one of a build-time table its conditions
    /// index (`tape::header_table`): the header is written now, and is the one the tape
    /// carries. The fields the site then writes must set exactly the bits its header states,
    /// its comment fields' aside (the attach decides those at the close and patches them in,
    /// [`Self::t_comments_patch`]); a debug build asserts it at the close, and a release build
    /// leaves it to the tape gates. The header's slot is returned, for that patch.
    #[inline]
    pub fn t_open_header(&mut self, entry: u16, header: u32) -> u32 {
        debug_assert_ne!(
            header, HEADER_NULL,
            "a typed record's header is never `null`'s"
        );
        self.enter_record();
        self.count_item();
        let slot = self.sink.tape.len() as u32;
        self.push_frame_with(entry, header);
        slot
    }

    /// A typed record of entry `entry` opens with presence mask `mask` decided at the open:
    /// [`Self::t_open_header`] with the mask's header, asked at run time (`tape::header_of`).
    #[inline]
    pub fn t_open_with(&mut self, entry: u16, mask: u32) -> u32 {
        self.t_open_header(entry, header_of(entry, mask))
    }

    /// The open record closes; a field still pending refuses the tape. The header written at its
    /// open stands — the close writes nothing. A debug build pops the record's frame there and
    /// asserts the header is the one its fields set ([`Self::verify_open_header`]).
    #[inline]
    pub fn t_close(&mut self) {
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        self.stated_value(None);
        #[cfg(feature = "_tape_literals")]
        if self.pending.is_some() {
            self.fail(SinkError::Unbalanced);
        }
        #[cfg(debug_assertions)]
        match self.sink.frames.pop() {
            Some(f) if f.entry < OBJECT => self.verify_open_header(f),
            _ => self.fail(SinkError::Unbalanced),
        }
    }

    /// Debug builds, at a record's close: the header written at its open, with the comment bits
    /// the attach patched in since ([`Self::t_comments_patch`]), is the header of the bits its
    /// fields set. A tape already refused is not checked: it is never handed out, and a refused
    /// site's open leaves [`HEADER_NULL`] (`t_wrong_entry_open`).
    #[cfg(debug_assertions)]
    fn verify_open_header(&self, f: Frame) {
        if self.sink.error.is_some() {
            return;
        }
        let open = self.sink.tape[f.slot as usize];
        let mask = f.mask;
        let want = header_of(f.entry, mask);
        assert!(
            open == want,
            "a record's header written at its open is not the one its fields set: entry \
                 {:?}, open header {open} ({:?}), fields' mask {mask:#b} (header {want})",
            shapes::ENTRIES[usize::from(f.entry)].name,
            super::read_header(open),
        );
    }

    /// A field with presence-mask bit `bit` is present ([`NO_BIT`]: a required field, nothing
    /// to record): the verifier's, set on the open record's frame for its close's check, and a
    /// bit with no record open on top refuses the tape — in debug builds of this crate alone. A
    /// site calls it in every build (`tsv_css`'s `key` tokens), so a writer crate and this one
    /// may differ in debug assertions; in a release build of this crate it is empty.
    #[expect(
        clippy::inline_always,
        reason = "empty in a release build: no call may survive at a site"
    )]
    #[inline(always)]
    pub fn t_bit(&mut self, bit: u8) {
        #[cfg(debug_assertions)]
        {
            if bit == NO_BIT {
                return;
            }
            if let Some(f) = self.sink.frames.last_mut()
                && f.entry < OBJECT
            {
                f.mask |= 1 << bit;
                return;
            }
            self.fail(SinkError::Unbalanced);
        }
        #[cfg(not(debug_assertions))]
        let _ = bit;
    }

    /// A list's `[` whose writer counts its own items: its count slot, returned for
    /// [`Self::t_list_patch`]. Under a declared `strings` field it is that field's list, whose
    /// items are counted refs ([`Self::t_list_ref`]).
    #[inline]
    pub fn t_list_reserve(&mut self) -> u32 {
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        self.stated_value(Some(Enc::List));
        #[cfg(feature = "_tape_literals")]
        let strings = match self.pending.take() {
            None | Some((Enc::List, _)) => false,
            Some((Enc::Strings, _)) => true,
            Some(_) => {
                self.fail(SinkError::Unbalanced);
                false
            }
        };
        let slot = self.sink.tape.len() as u32;
        self.push_frame(LIST);
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        if strings && let Some(f) = self.sink.frames.last_mut() {
            f.mask = STRINGS_LIST;
        }
        #[cfg(all(feature = "_tape_literals", not(debug_assertions)))]
        let _ = strings;
        slot
    }

    /// A list's `]`, its count `n` the writer's own — its items, filtered ones left out — written
    /// into the slot [`Self::t_list_reserve`] returned. A debug build pops the list's frame and
    /// asserts it is that slot's and counted `n` items (a frame that is no list's refuses the
    /// tape).
    #[inline]
    pub fn t_list_patch(&mut self, slot: u32, n: u32) {
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        self.stated_value(None);
        #[cfg(debug_assertions)]
        match self.sink.frames.pop() {
            Some(f) if f.entry == LIST => assert!(
                f.slot == slot && f.count == n,
                "a list's patched count is not its own: slot {slot} (frame {}), count {n} \
                 (frame {})",
                f.slot,
                f.count,
            ),
            _ => {
                self.fail(SinkError::Unbalanced);
                return;
            }
        }
        self.sink.tape[slot as usize] = n;
    }

    /// A `null` in a record position.
    #[inline]
    pub fn t_null_record(&mut self) {
        self.enter_record();
        self.count_item();
        self.sink.tape.push(0);
    }

    /// An empty self-describing record (`{}` where no entry is named).
    #[inline]
    pub(crate) fn t_empty_object(&mut self) {
        self.enter_record();
        self.count_item();
        self.push2(super::HEADER_ESCAPE, 0);
    }

    /// A `null` in a nullable-ref position.
    #[inline]
    pub fn t_null_ref(&mut self) {
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        self.stated_value(Some(Enc::RefNullable));
        #[cfg(feature = "_tape_literals")]
        if let Some((enc, _)) = self.pending.take()
            && enc != Enc::RefNullable
        {
            self.fail(SinkError::Unbalanced);
        }
        self.push2(NULL_REF, 0);
    }

    /// A boolean field's word.
    #[inline]
    pub fn t_bool(&mut self, b: bool) {
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        self.stated_value(Some(Enc::Boolean));
        self.sink.tape.push(u32::from(b));
    }

    /// A number's two words.
    #[inline]
    pub(crate) fn t_number(&mut self, n: f64) {
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        self.stated_value(Some(Enc::Number));
        let bits = n.to_bits();
        self.push2(bits as u32, (bits >> 32) as u32);
    }

    /// A tagged value's tag word (`TAG_*`), its payload written after it.
    #[inline]
    pub fn t_tag(&mut self, tag: u32) {
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        self.stated_value(Some(Enc::Value));
        self.sink.tape.push(tag);
    }

    /// A keyword field's value: `index`, the word's index in vocabulary `vocab`, which the
    /// site resolved at build time (`tape::keyword_id` in a `const`). Under a declared key, the
    /// key's field must be a keyword field of that vocabulary, or the tape is refused.
    #[inline]
    pub fn t_keyword_id(&mut self, vocab: u16, index: u32) {
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        {
            let aux = self.stated_value(Some(Enc::Keyword));
            assert!(
                aux == super::NO_AUX || aux == vocab,
                "a stated keyword key's value is of its vocabulary"
            );
        }
        #[cfg(feature = "_tape_literals")]
        if self.pending.is_some() {
            self.keyword_keyed(vocab, index);
            return;
        }
        let _ = vocab;
        self.sink.tape.push(index);
    }

    /// A string value: the source slice it occupies when the writer borrowed it from there,
    /// else a pool entry.
    #[inline]
    pub fn t_ref(&mut self, s: &[u8]) {
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        self.stated_value(Some(Enc::Ref));
        if let Some(p) = self.offset_of(s) {
            let (a, b) = (
                self.positions.pos(p as u32),
                self.positions.pos((p + s.len()) as u32),
            );
            self.push2(a, b);
        } else {
            let sink = &mut *self.sink;
            sink.tape
                .extend_from_slice(&[(1 + sink.pool_units).wrapping_neg(), 0]);
            sink.pool.extend_from_slice(s);
            sink.pool_units += utf16_len(s);
            let end = sink.tape.len() - 1;
            sink.tape[end] = sink.pool_units;
        }
    }

    // ── data: the `JsonWriter` calls a writer makes, as the tape reads them ───────────────
    //
    // Inherent, so the tape copy of a writer calls them as the JSON copy calls `JsonWriter`'s,
    // with no trait in scope; the `WireSink` impl below forwards to them.

    // ── keyed values: a value written as the field its key declared lays it down ──────────
    //
    // A writer that states its keys through `t_key` / `t_comments_key` / `t_lit` (`tsv_ts`'s)
    // leaves each value's encoding to the field: its data call writes a ref, a keyword index,
    // nothing (an `own` string, a `null` field) or a tagged value as the field says. With no
    // key declared (`tsv_css`'s writer, which states each value's tape meaning at its site), a
    // data call keeps its plain meaning: a string a ref, a `u32` a number, `null` and `token`
    // nothing. A key declared while another's value is still unwritten, or a value its field
    // cannot hold, refuses the tape.

    //
    // The keyed bodies are out of line: a tape copy's sites are many and its recursion deep, and
    // inlined, each site carried the whole field-encoding match — the tape copy's frames and code
    // grew several-fold over its JSON copy's. Each keyed site is a short run of calls instead;
    // the plain meaning (no key pending) stays inline, as `tsv_css`'s copy relies on. The key
    // calls themselves ([`Self::t_key`], [`Self::t_key_stated`], [`Self::t_comments_key`]) are out
    // of line only in a debug build, where they check the open record: in a release build each is
    // a forward to [`Self::t_field`] or one test of the pending field, cheaper inline than a call.

    /// A key: field `field` of the open record is present, its value next.
    #[cfg(feature = "_tape_literals")]
    #[inline(never)]
    pub(crate) fn t_field(&mut self, field: Field) {
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        self.stated_value(None);
        if self.pending.is_some() {
            self.fail(SinkError::Unbalanced);
        }
        self.t_bit(field.bit);
        self.pending = Some((field.enc, field.aux));
    }

    /// A key of entry `entry` — field `field`, resolved at build time — its value next. In a
    /// debug build the open record must be `entry`'s, or the tape is refused
    /// ([`SinkError::Name`]): the check a site's naming of its entry leaves to run time, which a
    /// release build leaves to the tape gates.
    #[cfg(feature = "_tape_literals")]
    #[cfg_attr(debug_assertions, inline(never))]
    #[cfg_attr(not(debug_assertions), inline)]
    pub(crate) fn t_key(&mut self, entry: u16, field: Field) {
        #[cfg(debug_assertions)]
        if self.top_entry() != Some(entry) {
            self.fail(SinkError::Name);
        }
        #[cfg(not(debug_assertions))]
        let _ = entry;
        self.t_field(field);
    }

    // ── stated keys: a key whose value its data call writes in its own encoding ──────────
    //
    // A key whose field lays its value down as the data call after it does with no key declared — a
    // record it opens, a list it opens, a ref it writes, a keyword index — needs no pending field:
    // the site states it ([`Self::t_key_stated`], its presence bit resolved at build time by
    // `tape::stated_key`, which refuses any other encoding), and the data call takes its plain
    // path. A keyword key is the one exception `stated_key` refuses too: it is stated through
    // `tape::stated_keyword` alone (the writers' `keyword!` / `keyword_key!`), which ties the key
    // to its index's vocabulary (`tape::stated_vocab`), so a keyword key stated any other way
    // fails the build.
    // The open record is checked in a debug build, as for every key. The one value of those
    // encodings a plain call cannot write is a record field's `null`, which a nullable site
    // writes through [`Self::null_or_record`]. That the data call is the field's encoding — any
    // other takes its plain path, so a `token` or a `null` would write nothing, and a `string`
    // or a `u32` a ref or a number where a record belongs — is checked in debug builds
    // (`stated`), and the tape gates grade every tape against the JSON wire; a release build
    // leaves it to them, since the check is the per-value branch a stated key exists to drop.

    /// A stated key (`tape::stated_key`, or `tape::stated_keyword` for a keyword key): bit `bit`
    /// of the open record, its value the next data call's own; a field still pending refuses
    /// the tape. A debug build sets the bit on the record's frame, which must be `entry`'s (else
    /// the tape is refused, [`SinkError::Name`]).
    #[cfg(feature = "_tape_literals")]
    #[cfg_attr(debug_assertions, inline(never))]
    #[cfg_attr(not(debug_assertions), inline)]
    pub fn t_key_stated(&mut self, entry: u16, bit: u8) {
        #[cfg(debug_assertions)]
        self.stated_value(None);
        if self.pending.is_some() {
            self.fail(SinkError::Unbalanced);
        }
        #[cfg(debug_assertions)]
        match self.sink.frames.last_mut() {
            Some(f) if f.entry == entry => {
                if bit != NO_BIT {
                    f.mask |= 1 << bit;
                }
            }
            _ => self.fail(SinkError::Name),
        }
        #[cfg(not(debug_assertions))]
        let _ = (entry, bit);
    }

    /// The stated key just written is `field`, so the next data call must be its encoding's
    /// (`stated_value`), a keyword of its vocabulary — recorded in debug builds alone. A site
    /// calls it in every build, so a writer crate and this one may differ in debug assertions;
    /// in a release build of this crate it is empty.
    #[cfg(feature = "_tape_literals")]
    #[expect(
        clippy::inline_always,
        reason = "empty in a release build: no call may survive at a site"
    )]
    #[inline(always)]
    pub fn t_stated_debug(&mut self, field: Field) {
        #[cfg(debug_assertions)]
        {
            self.stated = Some((field.enc, field.aux));
        }
        #[cfg(not(debug_assertions))]
        let _ = field;
    }

    /// Debug builds: a data call of encoding `enc` (`None`: a call no stated key's value can
    /// be — a key, a close, a `token`, a `null`) consumes the stated key ahead of it, which
    /// must be that encoding's; returns the stated field's `aux` ([`super::NO_AUX`] with no key
    /// stated).
    #[cfg(all(feature = "_tape_literals", debug_assertions))]
    fn stated_value(&mut self, enc: Option<Enc>) -> u16 {
        match self.stated.take() {
            Some((stated, aux)) => {
                assert!(
                    Some(stated) == enc,
                    "a stated key's value is a data call of its field's encoding ({stated:?}, \
                     not {enc:?})"
                );
                aux
            }
            None => super::NO_AUX,
        }
    }

    /// A site whose record is one of a few entries chosen at run time found the open record is
    /// none of them: the tape is refused ([`SinkError::Name`]).
    #[cfg(feature = "_tape_literals")]
    #[cold]
    #[inline(never)]
    pub fn t_wrong_entry(&mut self) {
        self.fail(SinkError::Name);
    }

    /// [`Self::t_wrong_entry`] at a record's open (`tape::open_header!`'s `@in` form, its run-time
    /// entry `entry` none of the site's): the tape is refused, and a record of `entry` opens with
    /// no header ([`HEADER_NULL`]), so a debug build's close still finds its frame. Its header
    /// slot is returned.
    #[cfg(feature = "_tape_literals")]
    #[cold]
    #[inline(never)]
    pub fn t_wrong_entry_open(&mut self, entry: u16) -> u32 {
        self.fail(SinkError::Name);
        self.enter_record();
        self.count_item();
        let slot = self.sink.tape.len() as u32;
        self.push_frame_with(entry, HEADER_NULL);
        slot
    }

    /// The open record's `leadingComments` (`trailing`: `trailingComments`) key, its value next
    /// — the comment attach's, which closes every kind of node. Its presence bit is patched into
    /// the header at the close ([`Self::t_comments_patch`]); a debug build also sets it on the
    /// record's frame, reading it from the open record's entry in a table built at build time
    /// (the module's `COMMENT_BITS`), and refuses the tape for an entry with no such field.
    #[cfg(feature = "_tape_literals")]
    #[cfg_attr(debug_assertions, inline(never))]
    #[cfg_attr(not(debug_assertions), inline)]
    pub fn t_comments_key(&mut self, trailing: bool) {
        #[cfg(debug_assertions)]
        let bit = self
            .top_entry()
            .and_then(|entry| super::COMMENT_BITS.get(usize::from(entry)))
            .map_or(super::NO_COMMENTS, |bits| bits[usize::from(trailing)]);
        #[cfg(debug_assertions)]
        if bit == super::NO_COMMENTS {
            self.fail(SinkError::Name);
            return;
        }
        #[cfg(not(debug_assertions))]
        let bit = {
            let _ = trailing;
            NO_BIT
        };
        self.t_field(Field {
            key: "",
            enc: Enc::List,
            bit,
            aux: super::NO_AUX,
        });
    }

    /// The comment attach's patch, at the close of a record whose header was written at its
    /// open (slot `slot`, [`Self::t_open_header`]'s): its `leadingComments` (`trailing`:
    /// `trailingComments`) bit ORed into that header. Cold — a record carries comments rarely
    /// — so it decodes the header, sets the bit and encodes it again. A slot that holds no
    /// typed header, or an entry with no such field, refuses the tape.
    #[cfg(feature = "_tape_literals")]
    #[cold]
    #[inline(never)]
    pub fn t_comments_patch(&mut self, slot: u32, trailing: bool) {
        #[cfg(debug_assertions)]
        assert!(
            self.sink.frames.last().is_some_and(|f| f.slot == slot),
            "a comment patch's slot is the open record's header"
        );
        let header = self
            .sink
            .tape
            .get(slot as usize)
            .copied()
            .and_then(super::read_header);
        let Some(super::Header::Typed { entry, mask }) = header else {
            self.fail(SinkError::Unbalanced);
            return;
        };
        let bit = super::COMMENT_BITS[usize::from(entry)][usize::from(trailing)];
        if bit == super::NO_COMMENTS {
            self.fail(SinkError::Name);
            return;
        }
        self.sink.tape[slot as usize] = header_of(entry, mask | 1 << bit);
    }

    /// [`Self::t_keyword_id`] under a pending field.
    #[cfg(feature = "_tape_literals")]
    #[inline(never)]
    fn keyword_keyed(&mut self, vocab: u16, index: u32) {
        match self.pending.take() {
            Some((Enc::Keyword, v)) if v == vocab => self.sink.tape.push(index),
            _ => self.fail(SinkError::Keyword),
        }
    }

    /// An array in a tagged-value field (a Svelte attribute's text-and-tag sequence): the
    /// declared field must be a tagged value, whose array tag and count slot open here, the
    /// slot returned. Each item is a tagged value the writer leads with its own tag word
    /// ([`Self::t_tag`]), and the writer counts its items: [`Self::t_list_patch`] writes that
    /// count into the slot, which a debug build asserts is its frame's (a record or `null`
    /// record item counted as it opens).
    #[cfg(feature = "_tape_literals")]
    #[inline]
    pub fn t_value_list_reserve(&mut self) -> u32 {
        match self.pending.take() {
            Some((Enc::Value, _)) => self.t_tag(super::TAG_ARRAY),
            _ => self.fail(SinkError::Unbalanced),
        }
        let slot = self.sink.tape.len() as u32;
        self.push_frame(LIST);
        slot
    }

    /// One string of a `strings` field (a Svelte directive's modifiers), inside the list
    /// [`Self::t_list_reserve`] opened for that field: its ref. A debug build counts it on the
    /// list's frame, and refuses the tape for one anywhere else — another list, a record.
    #[cfg(feature = "_tape_literals")]
    #[inline]
    pub fn t_list_ref(&mut self, s: &[u8]) {
        #[cfg(debug_assertions)]
        if let Some(f) = self.sink.frames.last_mut()
            && f.entry == LIST
            && f.mask == STRINGS_LIST
        {
            f.count += 1;
        } else {
            self.fail(SinkError::Unbalanced);
        }
        self.t_ref(s);
    }

    /// A self-describing record opens (`docs/tape_format.md` §Records — an object no entry
    /// holds, `<svelte:options>`' `customElement` data): its header and its key-count slot,
    /// the slot returned (a debug build opens a frame of its own for it). The writer then
    /// writes each key through [`Self::t_object_key`] and its tagged value after it, and closes
    /// it with [`Self::t_object_patch`], handing in the keys it wrote, which a debug build
    /// asserts is the frame's count. Under a declared tagged-value field its object tag comes
    /// first. A debug build refuses the tape for an object left open, or one written as a value
    /// of an open self-describing record with no key ahead of it.
    #[cfg(feature = "_tape_literals")]
    #[inline]
    pub fn t_object_reserve(&mut self) -> u32 {
        #[cfg(debug_assertions)]
        if self.pending.is_none() && self.sink.frames.last().is_some_and(|f| f.entry == OBJECT) {
            self.fail(SinkError::Unbalanced);
        }
        self.enter_record();
        self.count_item();
        self.sink.tape.push(super::HEADER_ESCAPE);
        let slot = self.sink.tape.len() as u32;
        self.push_frame(OBJECT);
        slot
    }

    /// One key of the open self-describing record: its text's ref, and a tagged value pending —
    /// the writer's next data call (`string`, `bool`, a record opening) writes the value behind
    /// its tag, so each key holds exactly one value. A key still waiting for its value refuses
    /// the tape; a debug build counts the key on the record's frame, and refuses the tape with
    /// no such record on top.
    #[cfg(feature = "_tape_literals")]
    #[inline]
    pub fn t_object_key(&mut self, key: &[u8]) {
        #[cfg(debug_assertions)]
        self.stated_value(None);
        #[cfg(debug_assertions)]
        if self.pending.is_none()
            && let Some(f) = self.sink.frames.last_mut()
            && f.entry == OBJECT
        {
            f.count += 1;
        } else {
            self.fail(SinkError::Unbalanced);
        }
        #[cfg(not(debug_assertions))]
        if self.pending.is_some() {
            self.fail(SinkError::Unbalanced);
        }
        self.t_ref(key);
        self.pending = Some((Enc::Value, super::NO_AUX));
    }

    /// The open self-describing record closes, its key count `n` the writer's own, written
    /// into the slot [`Self::t_object_reserve`] returned; a key still waiting for its value
    /// refuses the tape. A debug build pops the record's frame and asserts it is that slot's
    /// and counted `n` keys (a frame that is no self-describing record's refuses the tape).
    #[cfg(feature = "_tape_literals")]
    #[inline]
    pub fn t_object_patch(&mut self, slot: u32, n: u32) {
        #[cfg(debug_assertions)]
        self.stated_value(None);
        if self.pending.is_some() {
            self.fail(SinkError::Unbalanced);
        }
        #[cfg(debug_assertions)]
        match self.sink.frames.pop() {
            Some(f) if f.entry == OBJECT => assert!(
                f.slot == slot && f.count == n,
                "a self-describing record's patched key count is not its own: slot {slot} \
                 (frame {}), count {n} (frame {})",
                f.slot,
                f.count,
            ),
            _ => {
                self.fail(SinkError::Unbalanced);
                return;
            }
        }
        self.sink.tape[slot as usize] = n;
    }

    /// A literal site's ops (`tape::literal_ops_at_open`, the one form a writer's site replays):
    /// a site whose ops are one key, or one folded run of keys and their
    /// values, calls that op's body ([`Self::t_key`], [`Self::t_words`]) directly; any other
    /// site calls the interpreter ([`Self::t_lit`]). The ops are the site's constant, so the
    /// test and the match fold away and each site is one call either way.
    #[cfg(feature = "_tape_literals")]
    #[expect(
        clippy::inline_always,
        reason = "a site's constant ops must fold the dispatch away: one call per site"
    )]
    #[inline(always)]
    pub fn t_lit_site(&mut self, ops: &[LitOp]) {
        if let [op] = ops {
            match *op {
                LitOp::Key { entry, field } => return self.t_key(entry, field),
                LitOp::Words {
                    entry,
                    n,
                    bits,
                    words,
                } => return self.t_words(entry, bits, n, words),
                _ => {}
            }
        }
        self.t_lit(ops);
    }

    /// A folded run of keys of entry `entry` and their constant values (`LitOp::Words`,
    /// `tape::literal_ops_at_open`): presence bits `bits` on the open record, then
    /// `words[..n]`. What the replay of each key and its value writes — the fold took each
    /// value's words from its field, as the keyed value call would under that pending field —
    /// with the replay's checks kept, build for build: in a debug build the open record must be
    /// `entry`'s ([`SinkError::Name`], as [`Self::t_key`] checks each key, the bits set on its
    /// frame), and in every build no field may be pending ([`SinkError::Unbalanced`], as
    /// [`Self::t_field`] checks), in that order, so the first error a tape reports is the
    /// replay's. A run leaves no field pending, as its last value would have.
    #[cfg(feature = "_tape_literals")]
    #[inline(never)]
    pub(crate) fn t_words(&mut self, entry: u16, bits: u32, n: u8, words: [u32; FOLD_WORDS]) {
        #[cfg(debug_assertions)]
        self.stated_value(None);
        #[cfg(debug_assertions)]
        match self.sink.frames.last_mut() {
            // an entry is below `OBJECT`, so this is `top_entry() == Some(entry)`
            Some(f) if f.entry == entry => f.mask |= bits,
            _ => self.fail(SinkError::Name),
        }
        #[cfg(not(debug_assertions))]
        let _ = (entry, bits);
        if self.pending.is_some() {
            self.fail(SinkError::Unbalanced);
            // the replay's next key would have overwritten it and its value consumed it
            self.pending = None;
        }
        self.sink.tape.extend_from_slice(&words[..usize::from(n)]);
    }

    /// A literal's ops (`tape::literal_ops_at_open`), in order. One shared interpreter, out of
    /// line: a site hands it its constant ops, so a tape copy's site is one call (inlined per
    /// site, the loop and its match were not folded away and every site carried them).
    #[cfg(feature = "_tape_literals")]
    #[inline(never)]
    pub fn t_lit(&mut self, ops: &[LitOp]) {
        for &op in ops {
            match op {
                LitOp::OpenHeader { entry, header } => {
                    self.t_open_header(entry, header);
                }
                LitOp::EmptyList => {
                    let slot = self.t_list_reserve();
                    self.t_list_patch(slot, 0);
                }
                LitOp::Close => self.t_close(),
                LitOp::Key { entry, field } => self.t_key(entry, field),
                LitOp::Keyword { vocab, index } => self.t_keyword_id(vocab, index),
                LitOp::True => self.bool(true),
                LitOp::False => self.bool(false),
                LitOp::Null => self.null(),
                LitOp::EmptyObject => self.t_empty_object(),
                LitOp::Str(text) => self.string(text),
                LitOp::Int(n) => self.u32(n),
                LitOp::Words {
                    entry,
                    n,
                    bits,
                    words,
                } => self.t_words(entry, bits, n, words),
            }
        }
    }

    /// A record opens: under a tagged-value field, its tag first.
    #[cfg(feature = "_tape_literals")]
    #[inline]
    fn enter_record(&mut self) {
        #[cfg(debug_assertions)]
        self.stated_value(Some(Enc::Record));
        if self.pending.is_some() {
            self.enter_record_keyed();
        }
    }

    /// [`Self::enter_record`] under a pending field.
    #[cfg(feature = "_tape_literals")]
    #[inline(never)]
    fn enter_record_keyed(&mut self) {
        match self.pending.take() {
            None | Some((Enc::Record | Enc::List, _)) => {}
            Some((Enc::Value, _)) => self.sink.tape.push(TAG_OBJECT),
            Some(_) => self.fail(SinkError::Unbalanced),
        }
    }

    /// A boolean value.
    #[cfg(feature = "_tape_literals")]
    #[inline(never)]
    pub fn bool(&mut self, b: bool) {
        #[cfg(debug_assertions)]
        self.stated_value(None);
        match self.pending.take() {
            Some((Enc::Boolean, _)) => self.t_bool(b),
            Some((Enc::Value, _)) => self.t_tag(if b { TAG_TRUE } else { TAG_FALSE }),
            _ => self.fail(SinkError::Unbalanced),
        }
    }

    /// A `null`: nothing for a writer that declared no key (the site states which `null`).
    #[cfg(feature = "_tape_literals")]
    #[inline]
    pub fn null(&mut self) {
        #[cfg(debug_assertions)]
        self.stated_value(None);
        if self.pending.is_some() {
            self.null_keyed();
        }
    }

    /// [`Self::null`] under a pending field.
    #[cfg(feature = "_tape_literals")]
    #[inline(never)]
    fn null_keyed(&mut self) {
        match self.pending {
            None | Some((Enc::Null, _)) => self.pending = None,
            Some((Enc::Record, _)) => self.t_null_record(),
            Some((Enc::RefNullable, _)) => self.t_null_ref(),
            Some((Enc::Value, _)) => {
                self.pending = None;
                self.t_tag(TAG_NULL);
            }
            Some(_) => self.fail(SinkError::Unbalanced),
        }
    }

    /// A nullable record field's `null`: as its declared field lays it down (`null`), or —
    /// after a stated key ([`Self::t_key_stated`]), which leaves no field pending — the `null`
    /// record.
    #[cfg(feature = "_tape_literals")]
    #[inline]
    pub fn null_or_record(&mut self) {
        if self.pending.is_some() {
            self.null_keyed();
        } else {
            #[cfg(debug_assertions)]
            assert!(
                self.stated.is_some_and(|(enc, _)| enc == Enc::Record),
                "a `null` with no key pending follows a stated record key"
            );
            self.t_null_record();
        }
    }

    /// A string value: a ref, or as its field lays it down.
    #[cfg(feature = "_tape_literals")]
    #[inline]
    pub fn string(&mut self, s: &str) {
        if self.pending.is_some() {
            self.string_keyed(s);
        } else {
            self.t_ref(s.as_bytes());
        }
    }

    /// [`Self::string`] under a pending field.
    #[cfg(feature = "_tape_literals")]
    #[inline(never)]
    fn string_keyed(&mut self, s: &str) {
        match self.pending.take() {
            None | Some((Enc::Ref | Enc::RefNullable, _)) => self.t_ref(s.as_bytes()),
            Some((Enc::Own, _)) => {}
            // a keyword's word: the site writes its build-time index instead (`t_keyword_id`)
            Some((Enc::Keyword, _)) => self.fail(SinkError::Keyword),
            Some((Enc::Value, _)) => {
                self.t_tag(TAG_STRING);
                self.t_ref(s.as_bytes());
            }
            Some(_) => self.fail(SinkError::Unbalanced),
        }
    }

    /// An escape-free token: nothing for a writer that declared no key (the site states its
    /// meaning), else the string its field holds.
    #[cfg(feature = "_tape_literals")]
    #[inline]
    pub fn token(&mut self, s: &str) {
        #[cfg(debug_assertions)]
        self.stated_value(None);
        if self.pending.is_some() {
            self.string_keyed(s);
        }
    }

    /// An unsigned integer: a number for a writer that declared no key, else as its field lays
    /// it down.
    #[cfg(feature = "_tape_literals")]
    #[inline]
    pub fn u32(&mut self, n: u32) {
        #[cfg(debug_assertions)]
        self.stated_value(None);
        if self.pending.is_some() {
            self.u32_keyed(n);
        } else {
            self.t_number(f64::from(n));
        }
    }

    /// [`Self::u32`] under a pending field.
    #[cfg(feature = "_tape_literals")]
    #[inline(never)]
    fn u32_keyed(&mut self, n: u32) {
        if let Some((Enc::Offset, _)) = self.pending {
            self.pending = None;
            self.sink.tape.push(n);
        } else {
            self.number(f64::from(n));
        }
    }

    /// A number value.
    #[cfg(feature = "_tape_literals")]
    #[inline(never)]
    pub fn number(&mut self, n: f64) {
        match self.pending.take() {
            None | Some((Enc::Number, _)) => self.t_number(n),
            Some((Enc::Value, _)) => {
                self.t_tag(TAG_NUMBER);
                self.t_number(n);
            }
            Some(_) => self.fail(SinkError::Unbalanced),
        }
    }

    /// A record opens (no field can be pending in a world without the keyed forms).
    #[cfg(not(feature = "_tape_literals"))]
    #[inline]
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "the keyed world's twin writes through it"
    )]
    fn enter_record(&mut self) {}

    /// A `null`: nothing (the site states which `null`).
    #[cfg(not(feature = "_tape_literals"))]
    #[inline]
    pub fn null(&mut self) {}

    /// A string value: a ref.
    #[cfg(not(feature = "_tape_literals"))]
    #[inline]
    pub fn string(&mut self, s: &str) {
        self.t_ref(s.as_bytes());
    }

    /// An escape-free token: nothing (the site states its meaning).
    #[cfg(not(feature = "_tape_literals"))]
    #[inline]
    pub fn token(&mut self, _: &str) {}

    /// A `number` field.
    #[cfg(not(feature = "_tape_literals"))]
    #[inline]
    pub fn u32(&mut self, n: u32) {
        self.t_number(f64::from(n));
    }

    /// A node's closing burst: its two emitted offsets.
    #[inline]
    pub fn start_end_tail<const L: usize, const C: usize>(
        &mut self,
        _: &[u8; L],
        start: u32,
        end: u32,
        _: &[u8; C],
    ) {
        self.push2(start, end);
    }

    /// A node's opening burst: its two emitted offsets.
    #[inline]
    pub fn start_end_head<const L: usize, const C: usize>(
        &mut self,
        _: &[u8; L],
        start: u32,
        end: u32,
        _: &[u8; C],
    ) {
        self.push2(start, end);
    }

    /// The tape makes no span words, so a writer's shared-words arms are the JSON copy's
    /// alone and its explicit-offset arms the tape's path.
    #[inline]
    pub fn span_words(_: u32, _: u32) -> Option<SpanWords> {
        None
    }

    /// Unreached: the tape makes no span words.
    #[inline]
    pub fn start_end_head_words<const L: usize, const C: usize>(
        &mut self,
        _: &[u8; L],
        _: SpanWords,
        _: &[u8; C],
    ) {
        self.fail(SinkError::Unbalanced);
    }

    /// Unreached: the tape makes no span words.
    #[inline]
    pub fn start_end_tail_words<const L: usize, const C: usize>(
        &mut self,
        _: &[u8; L],
        _: SpanWords,
        _: &[u8; C],
    ) {
        self.fail(SinkError::Unbalanced);
    }

    /// A `start`/`end` pair from byte offsets: its two emitted offsets.
    #[inline]
    pub fn span_start_end(&mut self, positions: WirePositions<'_>, start: u32, end: u32) {
        self.push2(positions.pos(start), positions.pos(end));
    }

    /// A `start`/`end` pair from byte offsets, behind its key: its two emitted offsets.
    #[inline]
    pub fn span_start_end_field(&mut self, positions: WirePositions<'_>, start: u32, end: u32) {
        self.push2(positions.pos(start), positions.pos(end));
    }
}

impl WireSink for TapeWriter<'_> {
    #[inline]
    fn raw(&mut self, _: &str) {}
    #[inline]
    fn raw_fixed<const N: usize>(&mut self, _: &[u8; N]) {}
    #[inline]
    fn token(&mut self, s: &str) {
        TapeWriter::token(self, s);
    }
    #[inline]
    fn null(&mut self) {
        TapeWriter::null(self);
    }
    #[inline]
    fn string(&mut self, s: &str) {
        TapeWriter::string(self, s);
    }
    #[inline]
    fn u32(&mut self, n: u32) {
        TapeWriter::u32(self, n);
    }
    #[inline]
    fn start_end_tail<const L: usize, const C: usize>(
        &mut self,
        lead: &[u8; L],
        start: u32,
        end: u32,
        close: &[u8; C],
    ) {
        TapeWriter::start_end_tail(self, lead, start, end, close);
    }
    #[inline]
    fn start_end_head<const L: usize, const C: usize>(
        &mut self,
        lead: &[u8; L],
        start: u32,
        end: u32,
        close: &[u8; C],
    ) {
        TapeWriter::start_end_head(self, lead, start, end, close);
    }
    #[inline]
    fn span_words(start: u32, end: u32) -> Option<SpanWords> {
        TapeWriter::span_words(start, end)
    }
    #[inline]
    fn start_end_head_words<const L: usize, const C: usize>(
        &mut self,
        lead: &[u8; L],
        words: SpanWords,
        close: &[u8; C],
    ) {
        TapeWriter::start_end_head_words(self, lead, words, close);
    }
    #[inline]
    fn start_end_tail_words<const L: usize, const C: usize>(
        &mut self,
        lead: &[u8; L],
        words: SpanWords,
        close: &[u8; C],
    ) {
        TapeWriter::start_end_tail_words(self, lead, words, close);
    }
    #[inline]
    fn span_start_end(&mut self, positions: WirePositions<'_>, start: u32, end: u32) {
        TapeWriter::span_start_end(self, positions, start, end);
    }
    #[inline]
    fn span_start_end_field(&mut self, positions: WirePositions<'_>, start: u32, end: u32) {
        TapeWriter::span_start_end_field(self, positions, start, end);
    }

    #[inline]
    fn t_open_header(&mut self, entry: u16, header: u32) -> u32 {
        TapeWriter::t_open_header(self, entry, header)
    }
    #[inline]
    fn t_close(&mut self) {
        TapeWriter::t_close(self);
    }
    #[cfg(feature = "_tape_literals")]
    #[inline]
    fn t_comments_key(&mut self, trailing: bool) {
        TapeWriter::t_comments_key(self, trailing);
    }
    #[cfg(feature = "_tape_literals")]
    #[inline]
    fn t_comments_patch(&mut self, slot: u32, trailing: bool) {
        TapeWriter::t_comments_patch(self, slot, trailing);
    }
    #[inline]
    fn t_list_reserve(&mut self) -> u32 {
        TapeWriter::t_list_reserve(self)
    }
    #[inline]
    fn t_list_patch(&mut self, slot: u32, n: u32) {
        TapeWriter::t_list_patch(self, slot, n);
    }
    #[inline]
    fn t_null_record(&mut self) {
        TapeWriter::t_null_record(self);
    }
    #[inline]
    fn t_empty_object(&mut self) {
        TapeWriter::t_empty_object(self);
    }
    #[inline]
    fn t_null_ref(&mut self) {
        TapeWriter::t_null_ref(self);
    }
    #[inline]
    fn t_bool(&mut self, b: bool) {
        TapeWriter::t_bool(self, b);
    }
    #[inline]
    fn t_number(&mut self, n: f64) {
        TapeWriter::t_number(self, n);
    }
    #[inline]
    fn t_tag(&mut self, tag: u32) {
        TapeWriter::t_tag(self, tag);
    }
    #[inline]
    fn t_keyword_id(&mut self, vocab: u16, index: u32) {
        TapeWriter::t_keyword_id(self, vocab, index);
    }
    #[inline]
    fn t_ref(&mut self, s: &[u8]) {
        TapeWriter::t_ref(self, s);
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "_tape_literals")]
    use super::super::field_of;
    use super::super::{
        Header, NO_BIT, TAG_NUMBER, entry_id, field_aux, field_bit, keyword_id, read_header,
    };
    use super::*;
    use crate::{LineRule, Wire, WireCoordinates, WireTables};

    const COORDS: WireCoordinates = WireCoordinates::new(LineRule::Lf, LeadingBom::Elided);

    fn words(bytes: &[u8]) -> Vec<u32> {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    /// One `css:Combinator` record in a one-item list, its name a keyword, under a header the
    /// tables describe; a borrowed string is a source slice in UTF-16 units past an elided BOM,
    /// an owned one a pool entry.
    #[test]
    fn writes_records_lists_refs_and_keywords() {
        let source = "\u{FEFF}é > b";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        let mut sink = TapeSink::new();
        let combinator = entry_id("css:Combinator");
        let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
        let list = w.t_list_reserve();
        w.t_open_with(combinator, 0);
        let vocab = field_aux(combinator, "name");
        w.t_keyword_id(vocab, keyword_id(vocab, ">"));
        w.span_start_end_field(tables.positions(), 6, 7);
        w.t_close();
        w.t_list_patch(list, 1);
        w.t_ref(&source.as_bytes()[3..5]); // `é`, borrowed
        w.t_ref(b"pooled");
        w.t_ref(&source.as_bytes()[..3]); // the elided BOM itself: never a source slice
        w.t_tag(TAG_NUMBER);
        w.u32(7);
        let tape = sink.finish_bytes().expect("finishes");
        let w = words(&tape);
        assert_eq!(w[0], MAGIC);
        assert_eq!(w[3], 14, "body words");
        assert_eq!(w[4], 9, "pool bytes");
        assert_eq!(w[6], 7, "pool units");
        assert_eq!(w[7], 5, "tape text units: the BOM elided");
        let body = &w[HEADER_WORDS..];
        assert_eq!(body[0], 1, "one list item");
        assert_eq!(
            read_header(body[1]),
            Some(Header::Typed {
                entry: combinator,
                mask: 0
            })
        );
        assert_eq!(body[2], 1, "`>` is the vocabulary's second word");
        assert_eq!(&body[3..5], &[2, 3], "`>` is source units [2, 3)");
        assert_eq!(&body[5..7], &[0, 1], "`é` is source units [0, 1)");
        assert_eq!(&body[7..9], &[u32::MAX, 6], "the first pool entry");
        assert_eq!(&body[9..11], &[(1u32 + 6).wrapping_neg(), 7]);
        assert_eq!(body[11], TAG_NUMBER);
        assert_eq!(
            &body[12..14],
            &[0, 7.0f64.to_bits().wrapping_shr(32) as u32]
        );
    }

    /// `finish_words` is `finish_bytes` as words, and asking either again gives the same tape.
    #[test]
    fn finish_words_is_finish_bytes_and_repeatable() {
        let source = "a b";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        let mut sink = TapeSink::new();
        let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
        w.t_ref(&source.as_bytes()[..1]);
        w.t_ref(b"pooled text");
        let bytes = sink.finish_bytes().expect("finishes");
        let (words_1, len) = sink
            .finish_words()
            .map(|(w, l)| (w.to_vec(), l))
            .expect("finishes");
        assert_eq!(len, bytes.len());
        let as_bytes: Vec<u8> = words_1.iter().flat_map(|w| w.to_ne_bytes()).collect();
        assert_eq!(&as_bytes[..len], &bytes[..]);
        let again = sink.finish_bytes().expect("finishes again");
        assert_eq!(again, bytes, "finish_bytes after finish_words");
        let (words_2, len_2) = sink
            .finish_words()
            .map(|(w, l)| (w.to_vec(), l))
            .expect("finishes again");
        assert_eq!((words_2, len_2), (words_1, len), "finish_words twice");
        // a new document drops the laid-out words
        let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
        w.t_ref(b"other text");
        let next = sink.finish_bytes().expect("finishes the next document");
        let mut fresh = TapeSink::new();
        let mut w = fresh.writer(source, tables.positions(), LeadingBom::Elided);
        w.t_ref(b"other text");
        assert_eq!(
            next,
            fresh.finish_bytes().expect("finishes"),
            "a document after finish_words"
        );
    }

    /// A present optional field's bit, stated at the open, is in the header's mask — the header
    /// the tape carries (a debug build checks it is the one the field sets at the close).
    #[test]
    fn a_present_bit_moves_the_header() {
        let source = "a";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        let comment = entry_id("css:CSSComment");
        let bit = field_bit(comment, "position");
        assert_ne!(bit, NO_BIT);
        let mut sink = TapeSink::new();
        let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
        w.t_open_with(comment, 1 << bit);
        w.t_bit(bit);
        w.t_close();
        let tape = sink.finish_bytes().expect("finishes");
        assert_eq!(
            read_header(words(&tape)[HEADER_WORDS]),
            Some(Header::Typed {
                entry: comment,
                mask: 1 << bit
            })
        );
    }

    /// A header written at the open is the tape's: a mask decided at the open and the same
    /// mask's build-time header write the same tape, the header that mask's.
    #[test]
    fn a_header_written_at_the_open_is_the_tapes() {
        let source = "a";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        let id = entry_id("Identifier");
        let optional = field_bit(id, "optional");
        let tape_of = |open: &dyn Fn(&mut TapeWriter<'_>) -> u32| {
            let mut sink = TapeSink::new();
            let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
            open(&mut w);
            w.t_bit(optional);
            w.t_close();
            sink.finish_bytes().expect("finishes")
        };
        let at_run_time = tape_of(&|w| w.t_open_with(id, 1 << optional));
        const HEADER: u32 = header_of(
            entry_id("Identifier"),
            1 << field_bit(entry_id("Identifier"), "optional"),
        );
        assert_eq!(tape_of(&|w| w.t_open_header(id, HEADER)), at_run_time);
        assert_eq!(
            read_header(words(&at_run_time)[HEADER_WORDS]),
            Some(Header::Typed {
                entry: id,
                mask: 1 << optional
            })
        );
    }

    /// A comment field the attach sets at the close, patched into the header written at the
    /// open (`t_comments_patch`), completes it; its list counted by the writer
    /// (`t_list_reserve` / `t_list_patch`).
    #[cfg(feature = "_tape_literals")]
    #[test]
    fn a_comment_field_completes_an_open_header() {
        let source = "a";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        let id = entry_id("Identifier");
        let trailing = field_bit(id, "trailingComments");
        let mut sink = TapeSink::new();
        let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
        let slot = w.t_open_with(id, 0);
        w.t_comments_key(true);
        w.t_comments_patch(slot, true);
        let list = w.t_list_reserve();
        w.t_list_patch(list, 0);
        w.t_close();
        let tape = sink.finish_bytes().expect("finishes");
        assert_eq!(
            read_header(words(&tape)[HEADER_WORDS]),
            Some(Header::Typed {
                entry: id,
                mask: 1 << trailing
            })
        );
    }

    /// A header written at the open that the fields' bits contradict trips the verifier at the
    /// close, in a debug build.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "is not the one its fields set")]
    fn a_wrong_open_mask_trips_the_verifier() {
        let source = "a";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        let id = entry_id("Identifier");
        let mut sink = TapeSink::new();
        let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
        // the open states no `optional`, the field is written anyway
        w.t_open_with(id, 0);
        w.t_bit(field_bit(id, "optional"));
        w.t_close();
    }

    /// A comment field set at the close with no patch of the header written at the open trips
    /// the verifier at the close, in a debug build.
    #[cfg(all(feature = "_tape_literals", debug_assertions))]
    #[test]
    #[should_panic(expected = "is not the one its fields set")]
    fn an_unpatched_comment_field_trips_the_verifier() {
        let source = "a";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        let id = entry_id("Identifier");
        let mut sink = TapeSink::new();
        let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
        w.t_open_with(id, 0);
        w.t_comments_key(true);
        let list = w.t_list_reserve();
        w.t_list_patch(list, 0);
        w.t_close();
    }

    /// A list whose writer's count is not its own trips the list's frame, in a debug build.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "patched count is not its own")]
    fn a_wrong_list_count_trips_the_frame() {
        let source = "a";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        let mut sink = TapeSink::new();
        let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
        let id = entry_id("ThisExpression");
        let list = w.t_list_reserve();
        w.t_open_with(id, 0);
        w.t_close();
        w.t_list_patch(list, 2);
    }

    /// A self-describing record's key count and a `strings` list's item count are the writer's
    /// counts, written where the record and the list closed.
    #[cfg(feature = "_tape_literals")]
    #[test]
    fn object_keys_and_strings_are_counted() {
        let source = "a";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        let mut sink = TapeSink::new();
        let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
        let outer = w.t_object_reserve();
        w.t_object_key(b"k");
        w.bool(true);
        w.t_object_key(b"l");
        let inner = w.t_object_reserve();
        w.t_object_patch(inner, 0);
        w.t_object_patch(outer, 2);
        let on = entry_id("OnDirective");
        w.t_open_with(on, 0);
        w.t_key(on, field_of(on, "modifiers"));
        let list = w.t_list_reserve();
        w.t_list_ref(b"m");
        w.t_list_ref(b"n");
        w.t_list_patch(list, 2);
        w.t_close();
        let tape = sink.finish_bytes().expect("finishes");
        let body = &words(&tape)[HEADER_WORDS..];
        // escape header, count, key `k` (two words), its tag, key `l`, its tag, nested record
        assert_eq!(body[0], super::super::HEADER_ESCAPE);
        assert_eq!(body[1], 2, "two keys written");
        assert_eq!(body[4], TAG_TRUE, "`k`'s value behind its tag");
        assert_eq!(body[7], TAG_OBJECT, "`l`'s value behind its tag");
        assert_eq!(body[8], super::super::HEADER_ESCAPE, "the nested record");
        assert_eq!(body[9], 0, "no keys written");
        // the directive's header, then its modifiers' count
        assert_eq!(body[11], 2, "two modifiers written");
    }

    /// One writer-bug case: its name, the calls that make it, the error it must record.
    type Case = (&'static str, fn(&mut TapeWriter<'_>), SinkError);

    /// A record of `entry` opened with its all-required header.
    #[cfg(feature = "_tape_literals")]
    fn open(w: &mut TapeWriter<'_>, entry: &str) -> u32 {
        w.t_open_with(entry_id(entry), 0)
    }

    /// Every writer bug the sink sees refuses the tape: the ones a release build sees, in every
    /// build, and the ones only a debug build's frames see, in a debug build.
    #[test]
    fn writer_bugs_refuse_the_tape() {
        let source = "a";
        let tables = WireTables::new(source, COORDS, Wire::Span);
        #[cfg_attr(
            not(any(feature = "_tape_literals", debug_assertions)),
            expect(unused_mut, reason = "the keyed and debug cases extend it")
        )]
        let mut cases: Vec<Case> = Vec::new();
        // every build: what the pending field and the header alone show
        #[cfg(feature = "_tape_literals")]
        cases.extend::<[Case; 8]>([
            (
                "a keyword written as its word",
                |w| {
                    let combinator = entry_id("css:Combinator");
                    open(w, "css:Combinator");
                    w.t_key(combinator, field_of(combinator, "name"));
                    w.string(">");
                    w.t_close();
                },
                SinkError::Keyword,
            ),
            (
                "a keyword index of another vocabulary",
                |w| {
                    let combinator = entry_id("css:Combinator");
                    open(w, "css:Combinator");
                    w.t_key(combinator, field_of(combinator, "name"));
                    w.t_keyword_id(field_aux(combinator, "name") + 1, 0);
                    w.t_close();
                },
                SinkError::Keyword,
            ),
            (
                "a record closed with a key's value unwritten",
                |w| {
                    let combinator = entry_id("css:Combinator");
                    open(w, "css:Combinator");
                    w.t_key(combinator, field_of(combinator, "name"));
                    w.t_close();
                },
                SinkError::Unbalanced,
            ),
            (
                "comments patched into an entry without them",
                |w| {
                    let slot = open(w, "css:Combinator");
                    w.t_comments_patch(slot, true);
                    w.t_close();
                },
                SinkError::Name,
            ),
            (
                "an object key with no value before the next key",
                |w| {
                    let slot = w.t_object_reserve();
                    w.t_object_key(b"k");
                    w.t_object_key(b"l");
                    w.bool(true);
                    // the refused key is not counted
                    w.t_object_patch(slot, 1);
                },
                SinkError::Unbalanced,
            ),
            (
                "an object key with no value at the close",
                |w| {
                    let slot = w.t_object_reserve();
                    w.t_object_key(b"k");
                    w.t_object_patch(slot, 1);
                },
                SinkError::Unbalanced,
            ),
            (
                "an object boolean with no key",
                |w| {
                    let slot = w.t_object_reserve();
                    w.bool(true);
                    w.t_object_patch(slot, 0);
                },
                SinkError::Unbalanced,
            ),
            (
                "a wrong entry at a record's open",
                |w| {
                    w.t_wrong_entry_open(entry_id("css:Combinator"));
                    w.t_close();
                },
                SinkError::Name,
            ),
        ]);
        // debug builds: what the frames show
        #[cfg(debug_assertions)]
        cases.extend::<[Case; 5]>([
            (
                "a bit with none open",
                |w| w.t_bit(0),
                SinkError::Unbalanced,
            ),
            (
                "a bit on a list",
                |w| {
                    let list = w.t_list_reserve();
                    w.t_bit(0);
                    w.t_list_patch(list, 0);
                },
                SinkError::Unbalanced,
            ),
            (
                "open at the finish",
                |w| {
                    w.t_list_reserve();
                },
                SinkError::Unbalanced,
            ),
            (
                "close with none open",
                |w| w.t_close(),
                SinkError::Unbalanced,
            ),
            (
                "a list closed as a record",
                |w| {
                    w.t_list_reserve();
                    w.t_close();
                },
                SinkError::Unbalanced,
            ),
        ]);
        #[cfg(all(feature = "_tape_literals", debug_assertions))]
        cases.extend::<[Case; 10]>([
            (
                "a key of another entry than the open record's",
                |w| {
                    open(w, "css:Combinator");
                    w.t_key(
                        entry_id("css:Rule"),
                        field_of(entry_id("css:Rule"), "prelude"),
                    );
                    open(w, "css:SelectorList");
                    w.t_close();
                    w.t_close();
                },
                SinkError::Name,
            ),
            (
                "a key asked of a list",
                |w| {
                    let list = w.t_list_reserve();
                    w.t_comments_key(false);
                    w.t_list_patch(list, 0);
                },
                SinkError::Name,
            ),
            (
                "comments on an entry without them",
                |w| {
                    open(w, "css:Combinator");
                    w.t_comments_key(true);
                    w.t_close();
                },
                SinkError::Name,
            ),
            (
                "a self-describing record left open",
                |w| {
                    w.t_object_reserve();
                },
                SinkError::Unbalanced,
            ),
            (
                "an object's self-describing record value with no key",
                |w| {
                    let outer = w.t_object_reserve();
                    let inner = w.t_object_reserve();
                    w.t_object_patch(inner, 0);
                    w.t_object_patch(outer, 0);
                },
                SinkError::Unbalanced,
            ),
            (
                "an object key with no self-describing record open",
                |w| {
                    let list = w.t_list_reserve();
                    w.t_object_key(b"k");
                    w.t_list_patch(list, 0);
                },
                SinkError::Unbalanced,
            ),
            (
                "a self-describing record closed as a record",
                |w| {
                    w.t_object_reserve();
                    w.t_close();
                },
                SinkError::Unbalanced,
            ),
            (
                "a record closed as a self-describing one",
                |w| {
                    let slot = open(w, "css:Combinator");
                    w.t_object_patch(slot, 0);
                },
                SinkError::Unbalanced,
            ),
            (
                "a strings ref in a list of records",
                |w| {
                    let list = w.t_list_reserve();
                    w.t_list_ref(b"m");
                    w.t_list_patch(list, 0);
                },
                SinkError::Unbalanced,
            ),
            (
                "a record in a strings list",
                |w| {
                    let on = entry_id("OnDirective");
                    open(w, "OnDirective");
                    w.t_key(on, field_of(on, "modifiers"));
                    let list = w.t_list_reserve();
                    w.t_null_record();
                    w.t_list_patch(list, 1);
                    w.t_close();
                },
                SinkError::Unbalanced,
            ),
        ]);
        let mut sink = TapeSink::new();
        for (name, case, expected) in cases {
            let mut w = sink.writer(source, tables.positions(), LeadingBom::Elided);
            case(&mut w);
            assert_eq!(sink.finish_bytes(), Err(expected), "{name}");
            assert_eq!(sink.finish_words().map(|_| ()), Err(expected), "{name}");
        }
        // a fresh document clears the error
        let _ = sink.writer(source, tables.positions(), LeadingBom::Elided);
        assert!(sink.finish_bytes().is_ok());
    }
}
