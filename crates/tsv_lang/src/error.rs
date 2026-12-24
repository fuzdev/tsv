// Error types for parsing

use std::fmt;
use std::fmt::Write as _;
use std::ops::Range;

use crate::depth::DepthLimit;
use crate::location::{WireCoordinates, WirePoint};
use crate::span::Span;

/// How many characters of the error's line the excerpt keeps before the caret, and after
/// the caret's own character.
/// Wide enough that a formatted line (100 columns plus indent) is never cut.
const EXCERPT_CONTEXT: usize = 120;

/// What marks a cut end of the excerpt.
const EXCERPT_CUT: char = '…';

/// Where a located error sits: its point in the document's wire coordinates and the
/// source line excerpted under the message.
///
/// The two answer different questions and are bounded differently on purpose. The
/// **point** is the position a caller can act on — the `start` / `line` / `column` the
/// wire would give a node there, under the document's own line rule and BOM reading
/// ([`WireCoordinates::point`]) — and the message's `line:col` header prints it. The
/// **excerpt** is for a terminal: it is bounded by every ECMAScript terminator whatever
/// the language, since a raw `<CR>`, `<LS>` or `<PS>` printed mid-line overwrites or
/// garbles the text the caret points into, so on a Svelte or CSS line holding one the
/// excerpt is the stretch after it while the header still counts the whole `\n` line. Nor
/// does it echo a leading byte-order mark, in any language — the header alone says how the
/// language's wire counts one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ErrorContext {
    /// The excerpted source line (no terminator), cut to a window around the caret when
    /// longer ([`EXCERPT_CONTEXT`]). A `Box<str>` rather than a `String`, and
    /// the caret column a `u32`, to keep the context — and so the payload every located
    /// [`Repr`] variant carries — at the size the `const` assert below pins.
    source_line: Box<str>,
    /// Characters from the excerpt's start to the error — what the caret is padded past.
    caret_column: u32,
    /// The error's position in the document's wire coordinates.
    point: WirePoint,
    /// The coordinates `point` was taken in, kept so the context can be re-taken over
    /// another text ([`Error::unfold`]).
    coordinates: WireCoordinates,
}

impl ErrorContext {
    /// The context of byte offset `position` in `source`, under `coordinates`.
    ///
    /// Total, like [`WireCoordinates::point`]: a position past the end is clamped to it and
    /// one inside a multibyte character — a lexer/parser error position on malformed
    /// multibyte input — is floored to that character's start, so every slice below is on
    /// a boundary. An empty source is one empty line.
    pub(crate) fn from_source(source: &str, position: usize, coordinates: WireCoordinates) -> Self {
        let mut position = position.min(source.len());
        while !source.is_char_boundary(position) {
            position -= 1;
        }

        // The excerpt's bounds, over the ECMAScript terminator class (`\n`, `\r`, `\r\n`,
        // `<LS>`, `<PS>`) rather than `\n` alone — one question, stated once, in `printing`
        // beside the class itself.
        let (mut line_start, line_end, _) = crate::printing::line_bounds_at(source, position);
        // A leading byte-order mark is never echoed, in any language: the excerpt is display
        // text, whatever the header's column makes of the mark. It is no terminator, so line
        // 1 always reaches past it.
        if line_start == 0 && source.starts_with('\u{FEFF}') {
            line_start = '\u{FEFF}'.len_utf8();
        }

        // Clamped to the line's own end, which `position` can exceed only by sitting inside
        // the terminator sequence that ends it, and to its start, which it falls short of
        // only at the dropped mark (floored to byte 0) — the caret then sits under the
        // excerpt's first character.
        let caret_end = position.min(line_end).max(line_start);

        // A line longer than the window — minified code, a generated bundle — is cut to
        // `EXCERPT_CONTEXT` characters either side of the caret's own character, each cut end marked with a
        // `…`, so an error on a megabyte line is not a megabyte (twice over: the caret line
        // pads one column per character ahead of it). The header still prints the true
        // point; only the excerpt is windowed.
        let (excerpt_start, cut_before) = match source[line_start..caret_end]
            .char_indices()
            .rev()
            .nth(EXCERPT_CONTEXT)
        {
            Some((i, c)) => (line_start + i + c.len_utf8(), true),
            None => (line_start, false),
        };
        let (excerpt_end, cut_after) = match source[caret_end..line_end]
            .char_indices()
            .nth(EXCERPT_CONTEXT + 1)
        {
            Some((i, _)) => (caret_end + i, true),
            None => (line_end, false),
        };
        let caret_column =
            source[excerpt_start..caret_end].chars().count() + usize::from(cut_before);
        // Saturating, though the window bounds it far below the `u32` cap.
        let caret_column = u32::try_from(caret_column).unwrap_or(u32::MAX);
        let mut excerpt = String::with_capacity(excerpt_end - excerpt_start + 6);
        if cut_before {
            excerpt.push(EXCERPT_CUT);
        }
        excerpt.push_str(&source[excerpt_start..excerpt_end]);
        if cut_after {
            excerpt.push(EXCERPT_CUT);
        }

        ErrorContext {
            source_line: excerpt.into(),
            caret_column,
            point: coordinates.point(source, position),
            coordinates,
        }
    }

    /// The **frame** under a located error's message: the `{line}:{col}` header and the
    /// excerpted line, then the caret line beneath — two lines, joined by one `\n`, no
    /// terminator after. The full text a located error renders is its message, a `\n`, and
    /// this ([`ErrorContext::format_with_caret`]); a binding reports the two apart
    /// ([`ErrorReport`]).
    fn frame(&self) -> String {
        // The pad reproduces what the excerpt PRINTS ahead of the error, not how many
        // characters it holds. Two independent reasons a character count is wrong: a CJK
        // character occupies two columns, and a tab occupies however many the *terminal*
        // says — its stops are absolute, so no fixed width can stand in for one. So a tab
        // is echoed AS a tab (both lines then reach the same stop, whatever it is) and
        // everything else is padded by its display width.
        // Widened before the `+ 1`: a column can be `u32::MAX` (the cap admits a source of
        // exactly `u32::MAX` bytes, so an EOF error on its one line sits there), and a
        // `u32` add would overflow. The line prints as taken, saturated by the point walk.
        let header = format!("{}:{}", self.point.line, u64::from(self.point.column) + 1);
        // Everything printed ahead of the excerpt: the whole `{line}:{col}` header plus its
        // one separating space. Measuring only `{line}:` left the caret short by the
        // column's own digits at every position past column 9.
        let mut indent = " ".repeat(header.chars().count() + 1);
        let prefix: String = self
            .source_line
            .chars()
            .take(self.caret_column as usize)
            .collect();
        for (i, segment) in prefix.split('\t').enumerate() {
            if i > 0 {
                indent.push('\t');
            }
            // Tab-free by construction, so the tab width passed here is unreachable.
            for _ in 0..crate::printing::visual_width(segment, crate::config::TAB_WIDTH) {
                indent.push(' ');
            }
        }
        format!("{header} {}\n{indent}^ here", self.source_line)
    }

    /// `message`, then a `\n`, then the [frame](ErrorContext::frame): the rendered form of a
    /// located error.
    fn format_with_caret(&self, message: &str) -> String {
        format!("{message}\n{}", self.frame())
    }
}

/// Format error message with context (caret pointer) or position fallback
fn format_error(base_msg: &str, position: usize, context: Option<&ErrorContext>) -> String {
    if let Some(ctx) = context {
        ctx.format_with_caret(base_msg)
    } else {
        format!("{base_msg} at position {position}")
    }
}

/// The error payload, behind the `Box` in [`Error`]. Private: `Error` is
/// construction-only outside this module — nothing matches a variant or reads a field —
/// so the constructor functions below are the whole API, and keeping the enum private
/// makes them the only way in (which is what keeps `context` uniformly `None` at
/// construction, filled later by [`Error::with_context`]).
#[derive(Clone)]
enum Repr {
    UnexpectedToken {
        expected: String,
        found: String,
        position: usize,
        context: Option<ErrorContext>,
    },
    UnexpectedEof {
        position: usize,
        context: Option<ErrorContext>,
    },
    InvalidSyntax {
        message: String,
        position: usize,
        context: Option<ErrorContext>,
    },
    InvalidExpression {
        found: String,
        position: usize,
        context: Option<ErrorContext>,
    },
    // Constructed only by `Error::too_deep`: a located syntax error like the four
    // above, kept apart so a caller can tell a resource limit from malformed source
    // (`Error::kind`).
    TooDeep {
        limit: DepthLimit,
        position: usize,
        context: Option<ErrorContext>,
    },
    // Constructed only by `ensure_source_fits`, which every public parse entry point
    // calls before touching the source — that guard is what makes `Token`/`Span`'s
    // `u32` offsets sound (see `tsv_ts/src/lexer/token.rs`).
    SourceTooLarge {
        size: usize,
        max: usize,
    },
    // Constructed only by `Error::refusal`. Not a located error, though it has a
    // span: see that constructor. `span` is the refused bytes in the source the refusal
    // was built over ([`Error::span`]); `start` / `end` the same two ends in its wire
    // coordinates ([`Error::to_report`]).
    Refused {
        message: Box<str>,
        frame: Box<str>,
        span: Range<usize>,
        start: WirePoint,
        end: WirePoint,
    },
}

impl Repr {
    /// What went wrong, without where: the full text's first part, ahead of the frame a
    /// located error renders under it — always ONE line. Every message every surface prints or
    /// returns is built here, and several quote source text (a token, a Svelte attribute's
    /// raw text), so a line terminator in it is spelled out ([`escape_line_terminators`]).
    fn message(&self) -> String {
        escape_line_terminators(self.raw_message())
    }

    /// [`Repr::message`] before its line terminators are spelled out.
    fn raw_message(&self) -> String {
        match self {
            Repr::UnexpectedToken {
                expected, found, ..
            } => format!("Expected {expected}, found {found}"),
            Repr::UnexpectedEof { .. } => "Unexpected end of input".to_owned(),
            Repr::InvalidSyntax { message, .. } => message.clone(),
            Repr::InvalidExpression { found, .. } => {
                format!("Expected expression, found {found}")
            }
            Repr::TooDeep { limit, .. } => match limit {
                DepthLimit::Nesting => format!(
                    "Nesting exceeds tsv's depth limit of {} wire levels",
                    limit.value()
                ),
                // no number: the limit counts weighted units, not links, with the nesting
                // on the chain's path charged on top, so no count of links names it
                DepthLimit::Spine => "Chain of operators, member accesses, calls, assertions or \
                                      type suffixes exceeds tsv's length limit"
                    .to_string(),
            },
            Repr::SourceTooLarge { size, max } => {
                format!("Source too large: {size} bytes (maximum: {max} bytes / 4 GiB)")
            }
            Repr::Refused { message, .. } => message.to_string(),
        }
    }
}

/// One line by default, the full text under the alternate flag (`{:#}`) — see
/// [`Error`]'s `Display`.
impl fmt::Display for Repr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = self.message();
        if f.alternate() {
            // The message, then — for a located error with its context filled, and for a
            // refusal — a `\n` and the frame; a located error no context has been filled for
            // falls back to `at position N`.
            if let Repr::Refused { frame, .. } = self {
                return write!(f, "{message}\n{frame}");
            }
            return match self.located() {
                Some((position, context)) => {
                    f.write_str(&format_error(&message, *position, context.as_ref()))
                }
                None => f.write_str(&message),
            };
        }
        // The point the frame's header prints, as `line:col`; a byte offset where no context
        // has been filled; nothing for the size cap, which has no position.
        let point = match self {
            Repr::Refused { start, .. } => Some(*start),
            _ => match self.located() {
                Some((_, Some(context))) => Some(context.point),
                Some((position, None)) => return write!(f, "{message} (at byte {position})"),
                None => None,
            },
        };
        match point {
            Some(point) => write!(
                f,
                "{message} ({}:{})",
                point.line,
                u64::from(point.column) + 1
            ),
            None => f.write_str(&message),
        }
    }
}

impl ErrorReport {
    /// A refusal's report — what [`Error::refusal`] reports for the same arguments, and
    /// the parts it renders from: `message` as the report's message (its line terminators spelled
    /// out), the frame of `start` in `source` under `coordinates`, and the span
    /// `start..end`.
    fn refusal(
        message: &str,
        source: &str,
        start: usize,
        end: usize,
        coordinates: WireCoordinates,
    ) -> Self {
        let context = ErrorContext::from_source(source, start, coordinates);
        ErrorReport {
            message: escape_line_terminators(message.to_owned()),
            frame: context.frame(),
            start: context.point,
            end: coordinates.point(source, end.max(start)),
            kind: ErrorKind::Refusal,
        }
    }
}

/// `message` with every line terminator — LF, CR, U+2028, U+2029, the characters that end a
/// line in a terminal or in ECMAScript — spelled `<U+XXXX>` (the `U+` notation the codepoint
/// errors already use), so a message quoting source text stays one line and no raw CR
/// overwrites a terminal line. The frame needs none of this: its excerpt is bounded by the
/// same terminators ([`ErrorContext::from_source`]).
fn escape_line_terminators(message: String) -> String {
    const TERMINATORS: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];
    if !message.contains(TERMINATORS) {
        return message;
    }
    let mut escaped = String::with_capacity(message.len() + 8);
    for c in message.chars() {
        if TERMINATORS.contains(&c) {
            // infallible: writing to a `String` never fails
            let _ = write!(escaped, "<U+{:04X}>", u32::from(c));
        } else {
            escaped.push(c);
        }
    }
    escaped
}

/// A pointed error as tsv's bindings (its npm packages) report it: the message and the frame
/// apart, and the span in the document's wire coordinates ([`Error::to_report`]). The error's
/// full text (its `{:#}` form) is exactly `message`, a `\n`, then `frame`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ErrorReport {
    /// What went wrong, on one line — the full text's first part, and the same text
    /// [`Error::message`] returns.
    pub message: String,
    /// The `{line}:{col}` header with the excerpted line, a `\n`, then the caret line —
    /// what the full text prints after the message and a `\n`. The excerpt is display text,
    /// cut at any line terminator (a lone `\r`, U+2028 or U+2029 included), so under a
    /// language whose lines end at `\n` alone it can begin mid-line; positions are read from
    /// [`start`](Self::start) / [`end`](Self::end), never off the frame.
    pub frame: String,
    /// Where the error starts: the point the header prints.
    pub start: WirePoint,
    /// Where it ends — `start` itself for a syntax error, which knows a point and no span;
    /// a refusal's own end.
    pub end: WirePoint,
    /// What kind of failure this is: [`ErrorKind::Refusal`] for a refusal of a source
    /// that parses, otherwise the located error's own kind ([`ErrorKind::Syntax`] or
    /// [`ErrorKind::TooDeep`]) — never [`ErrorKind::TooLarge`], which has no point to
    /// report.
    pub kind: ErrorKind,
}

// 8 bytes, because the payload lives behind the `Box`. The size is the point: a
// `Result<T, E>` is sized by `max(T, E)`, so an inline `Repr` (96 bytes) makes every fallible
// function whose success payload is smaller than that return 96 bytes through memory on its
// hot `Ok` path — and the parsers are full of `Result<(), _>`, `Result<bool, _>`,
// `Result<usize, _>`. Boxing the payload once, here, shrinks the `Result` at every one of
// those call sites in all three language crates without a single signature mentioning a
// `Box`. The larger effect is on code size rather than the data path: the error half of each
// `Result` shrinks at every site, including the many whose `Result` size never changed
// because a fat AST node (`Statement`, `Expression`) already dominated it, so the hot parse
// loops pack into less instruction cache. Never box it again at a call site
// (`Result<T, Box<Error>>`): that adds an indirection and saves nothing.
/// Why a parse or format produced no output — a syntax error, a depth limit, a refusal of
/// a source that parses, or a source over the size cap ([`ErrorKind`]): what went wrong
/// ([`Error::kind`], [`Error::message`]), where ([`Error::span`], UTF-8 byte offsets), and
/// the pointed report tsv's bindings (its npm packages) render ([`Error::to_report`]). One
/// pointer wide, so a `Result` carrying it costs a successful call almost nothing.
///
/// ```
/// # use tsv_lang::{Error, ErrorKind, LeadingBom, LineRule, Span, WireCoordinates};
/// # let source = "let x = (";
/// # let err = Error::unexpected_eof(source.len())
/// #     .with_context(source, WireCoordinates::new(LineRule::Ecmascript, LeadingBom::Counted));
/// // `err`: a syntax error, `Unexpected end of input`, located at the end (byte 9) of the
/// // one-line source `let x = (`
/// assert_eq!(err.kind(), ErrorKind::Syntax);
/// assert_eq!(err.message(), "Unexpected end of input");
/// assert_eq!(err.span(), Some(Span { start: 9, end: 9 })); // UTF-8 bytes of the caller's text
/// assert_eq!(err.to_string(), "Unexpected end of input (1:10)");
/// assert_eq!(format!("{err:#}"), "Unexpected end of input\n1:10 let x = (\n              ^ here");
/// assert_eq!(
///     format!("{err:?}"),
///     r#"Error { kind: Syntax, message: "Unexpected end of input", span: Some(Span { start: 9, end: 9 }) }"#
/// );
/// // what a binding returns: the message and the frame apart, the points in UTF-16 units
/// let report = err.to_report().expect("a located error reports");
/// assert_eq!(report.message, "Unexpected end of input");
/// assert_eq!((report.start.offset, report.start.line, report.start.column), (9, 1, 9));
/// ```
///
/// # Equality
///
/// Two errors are equal when they are observably the same error: the same
/// [`Error::kind`] and [`Error::span`], the same located point, and the same full text
/// (the `{:#}` form, which carries the message and the frame). Nothing else is compared —
/// no internal classification an error carries beside its message.
///
/// # Display
///
/// `{}` is **one line**: the message ([`Error::message`]), then the error's `line:col`
/// (1-based line, 1-based UTF-16 column, the point its frame's header prints) in
/// parentheses — `Unexpected end of input (3:7)`. A source over the size cap, which has no
/// position, is the message alone. The alternate form `{:#}` is the full text: the message, a `\n`,
/// the `line:col` header with the excerpted line, a `\n`, and the caret line — what the
/// `tsv` CLI prints (and `message + "\n" + frame` of [`Error::to_report`]).
///
/// # Debug
///
/// `{:?}` prints the public view — the [`Error::kind`], [`Error::message`] and
/// [`Error::span`] — as an `Error { kind, message, span }` struct, which is what an
/// `.unwrap()` on a failed parse shows.
#[derive(Clone)]
#[repr(transparent)]
pub struct Error(Box<Payload>);

impl PartialEq for Error {
    fn eq(&self, other: &Self) -> bool {
        // the cheap observable facts first; the full text (message + frame) last
        self.kind() == other.kind()
            && self.span() == other.span()
            && self.wire_point() == other.wire_point()
            && format!("{self:#}") == format!("{other:#}")
    }
}

impl Eq for Error {}

/// What an [`Error`] boxes: the error, and the one fact about it its message does
/// not carry.
#[derive(Clone)]
struct Payload {
    kind: Repr,
    /// The error is a **goal gate**: it fired on a construct one parse goal reads and the
    /// other refuses (`import` / `export` / `import.meta`, a top-level `for await`, or the
    /// operand of a top-level `await`, at `Script`), so the rejection says which grammar the
    /// source was written
    /// against rather than that it is broken. Beside the kind rather than on one variant,
    /// because the refusal it marks can take any kind's shape — the `await` operand's is
    /// whatever error the name reading hit there. Read by the format fallback's
    /// attribution ([`Error::is_goal_gated`]).
    goal_gated: bool,
}

// The whole point of the newtype — guard it. `Box` is non-null, so the niche also carries
// `Result<(), Error>` down to a bare pointer. `#[repr(transparent)]` makes both a layout
// guarantee rather than rustc's choice, which is why these two hold in every build.
const _: () = assert!(size_of::<Error>() == size_of::<*const ()>());
const _: () = assert!(size_of::<Result<()>>() == size_of::<*const ()>());
// The payload size the rationale above (and `with_context`'s move) is stated in, on a
// 64-bit target: an inline error would cost every small `Result` this many bytes. An exact
// rustc layout, so it is pinned in the test build only.
#[cfg(all(test, target_pointer_width = "64"))]
const _: () = assert!(size_of::<Repr>() == 96);

impl fmt::Display for Error {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0.kind, f)
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind())
            .field("message", &self.message())
            .field("span", &self.span())
            .finish()
    }
}

/// What kind of failure an [`Error`] is ([`Error::kind`]).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// The source is malformed at a point: [`Error::span`] is that point, as an empty
    /// range.
    Syntax,
    /// The source parses, but an operation cannot handle what it holds — a format that
    /// cannot print it without changing what it means, or — as the type
    /// strip's `tsv_ts::StripError::kind` reports — a construct type blanking cannot erase.
    /// [`Error::span`] is the refused bytes.
    Refusal,
    /// The source passed one of the parsers' depth limits — a resource bound rather than a
    /// grammar verdict. Located like a syntax error: [`Error::span`] is the point the limit
    /// tripped at. The CLI prints it as a parse error; the npm packages return it as its own
    /// `kind: 'too_deep'`.
    TooDeep,
    /// The source is longer than the `u32` offsets can index (over 4 GiB − 1 bytes). No
    /// position: [`Error::span`] is `None`.
    TooLarge,
}

// The surfaces' names for a kind, answered here because only this crate can match
// `ErrorKind` with no wildcard arm: a consumer's match must carry one (`#[non_exhaustive]`),
// and a kind added later would fall to it silently. Hidden, so the spellings stay the
// surfaces' to move.
impl ErrorKind {
    /// The `kind` tsv's JS bindings name a returned failure by — `'parse'` for a syntax
    /// error, `'refused'` for a refusal, `'too_deep'` for a depth limit — or `None` for
    /// [`ErrorKind::TooLarge`], which no binding returns: it has no point to report, so it
    /// is thrown.
    #[doc(hidden)]
    #[must_use]
    pub const fn binding_kind(self) -> Option<&'static str> {
        match self {
            ErrorKind::Syntax => Some("parse"),
            ErrorKind::Refusal => Some("refused"),
            ErrorKind::TooDeep => Some("too_deep"),
            ErrorKind::TooLarge => None,
        }
    }

    /// Whether the error is a parse error — malformed source at a point, or a depth limit
    /// tripped at one ([`ErrorKind::Syntax`], [`ErrorKind::TooDeep`]) — rather than a refusal
    /// of a source that parses or the size cap. The CLI prefixes a parse error `Parse error:`.
    #[doc(hidden)]
    #[must_use]
    pub const fn is_parse_error(self) -> bool {
        match self {
            ErrorKind::Syntax | ErrorKind::TooDeep => true,
            ErrorKind::Refusal | ErrorKind::TooLarge => false,
        }
    }
}

impl std::error::Error for Error {}

// An error crosses threads, outlives the call that made it (a worker pool's results, a
// boxed `dyn Error`) and is held across a caught panic (`catch_unwind` around a call); pin
// that so a field added later cannot take it away unnoticed.
const _: () = {
    const fn assert_auto_traits<
        T: Send + Sync + std::panic::UnwindSafe + std::panic::RefUnwindSafe + 'static,
    >() {
    }
    assert_auto_traits::<Error>();
    assert_auto_traits::<ErrorReport>();
};

/// `std::result::Result` with [`Error`] as the default error type, so a glob import
/// leaves the two-parameter form usable.
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// Construct a lexer error. `#[cold]` / `#[inline(never)]` outlines the construction so it
    /// never bloats the inlined token-scan fast path. Shared by all three language lexers
    /// (`tsv_ts`, `tsv_css`, `tsv_svelte`).
    #[doc(hidden)]
    #[cold]
    #[inline(never)]
    pub fn lex(message: impl Into<String>, position: usize) -> Error {
        Error::invalid_syntax(message.into(), position)
    }

    #[inline]
    fn new(kind: Repr) -> Self {
        Error(Box::new(Payload {
            kind,
            goal_gated: false,
        }))
    }

    /// A general parse error at `position`.
    #[doc(hidden)]
    pub fn invalid_syntax(message: String, position: usize) -> Self {
        Error::new(Repr::InvalidSyntax {
            message,
            position,
            context: None,
        })
    }

    /// A general parse error at `position` that is a **goal gate** — a construct one
    /// parse goal admits and the other refuses, so the error is evidence about the
    /// source's grammar rather than about a mistake in it. See
    /// [`Error::is_goal_gated`].
    #[doc(hidden)]
    pub fn goal_gate(message: String, position: usize) -> Self {
        Error::invalid_syntax(message, position).into_goal_gate()
    }

    /// This error, marked a goal gate — for a refusal no construct-specific constructor
    /// builds: whatever error a name reading of `await` hit at the operand a module would
    /// have read (`tsv_ts`'s `Parser::parse`). Message and position are untouched.
    #[doc(hidden)]
    #[must_use]
    pub fn into_goal_gate(mut self) -> Self {
        self.0.goal_gated = true;
        self
    }

    /// Whether this error is a goal gate ([`Error::goal_gate`]).
    ///
    /// The format fallback holds two errors for one source when both goals reject it,
    /// and a *script* attempt that died on a goal gate has proved the source a module —
    /// it holds an `import` / `export` / `import.meta`, or a top-level `await` with an
    /// operand — whatever position either error reached, so the module attempt's error is
    /// the source's own.
    #[doc(hidden)]
    pub fn is_goal_gated(&self) -> bool {
        self.0.goal_gated
    }

    /// Found `found` where `expected` was required.
    #[doc(hidden)]
    pub fn unexpected_token(expected: String, found: String, position: usize) -> Self {
        Error::new(Repr::UnexpectedToken {
            expected,
            found,
            position,
            context: None,
        })
    }

    /// Input ended while more was required.
    #[doc(hidden)]
    pub fn unexpected_eof(position: usize) -> Self {
        Error::new(Repr::UnexpectedEof {
            position,
            context: None,
        })
    }

    /// Found `found` where an expression was required.
    #[doc(hidden)]
    pub fn invalid_expression(found: String, position: usize) -> Self {
        Error::new(Repr::InvalidExpression {
            found,
            position,
            context: None,
        })
    }

    /// The byte offset the error is reported at, in the coordinates the error was
    /// built in (host coordinates for a parser error; see [`Error::shift_position`]
    /// for the lexer case). `None` for the kinds that are not syntax errors, a source over
    /// the `u32` cap and an [`Error::refusal`]. A caller holding two errors for one source
    /// reads this to say which got further — the format fallback's module-vs-script choice.
    #[doc(hidden)]
    pub fn position(&self) -> Option<usize> {
        self.0.kind.located().map(|(position, _)| *position)
    }

    /// What kind of failure this is: a syntax error, a refusal of a source that parses, a
    /// depth limit, or a source over the size cap ([`ErrorKind`]).
    ///
    /// The surfaces split on it: the CLI prints `Parse error:` for [`ErrorKind::Syntax`]
    /// and [`ErrorKind::TooDeep`] (both located, so both carry a frame) and `Error:` for the
    /// rest, and a binding reads the refusal line from [`ErrorReport::kind`]. A
    /// whole-document parse entry point fills every located error's context, so every
    /// error it returns but [`ErrorKind::TooLarge`] has an [`Error::to_report`].
    #[inline]
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        match &self.0.kind {
            Repr::UnexpectedToken { .. }
            | Repr::UnexpectedEof { .. }
            | Repr::InvalidSyntax { .. }
            | Repr::InvalidExpression { .. } => ErrorKind::Syntax,
            Repr::TooDeep { .. } => ErrorKind::TooDeep,
            Repr::SourceTooLarge { .. } => ErrorKind::TooLarge,
            Repr::Refused { .. } => ErrorKind::Refusal,
        }
    }

    /// What went wrong, on one line and without where (`Unexpected end of input`) — the
    /// text both `{}` and `{:#}` open with, ahead of the point or the frame. Every error
    /// has one, a source over the size cap ([`ErrorKind::TooLarge`]) included, and it
    /// equals [`Error::to_report`]'s `message` whenever that is `Some`. A line terminator it
    /// quotes from the source (LF, CR, U+2028, U+2029) is spelled `<U+000A>` and so on, so
    /// it never breaks the line.
    ///
    /// Composed on each call, an allocated `String`, rather than stored: the parsers build
    /// and discard errors while they speculate, so the text costs nothing until someone asks
    /// for it.
    #[must_use]
    pub fn message(&self) -> String {
        self.0.kind.message()
    }

    /// The error's byte range in the source the caller handed over — UTF-8 byte offsets,
    /// not the UTF-16 wire coordinates [`Error::to_report`] gives. A syntax error and a depth
    /// limit know a point, so their range is empty (`p..p`); a refusal's is the bytes it
    /// refuses; a source over the size cap has none (`None`).
    ///
    /// The offsets index the text the caller passed: a format entry point's error is
    /// mapped back through its line-terminator fold, so it points into the unfolded bytes,
    /// and an error inside an embedded `<script>` / `<style>` or template expression is
    /// absolute in the host document. A leading byte-order mark is counted, whatever a
    /// language's wire does with it — these are bytes.
    #[must_use]
    pub fn span(&self) -> Option<Span> {
        // every parse entry point runs `Error::ensure_source_fits` before an error over its
        // source can exist, so `u32` holds each offset
        if let Repr::Refused { span, .. } = &self.0.kind {
            return Some(Span {
                start: byte_offset(span.start),
                end: byte_offset(span.end),
            });
        }
        self.0.kind.located().map(|(position, _)| Span {
            start: byte_offset(*position),
            end: byte_offset(*position),
        })
    }

    /// The [`Error::too_deep`] payload, built here where the kind is visible.
    pub(crate) fn depth_limit(limit: DepthLimit, position: usize) -> Self {
        Error::new(Repr::TooDeep {
            limit,
            position,
            context: None,
        })
    }

    /// Source exceeds the 4 GiB − 1 cap the `u32` span offsets assume.
    fn source_too_large(size: usize, max: usize) -> Self {
        Error::new(Repr::SourceTooLarge { size, max })
    }

    /// A **refusal**: `source` parses, but an operation cannot handle what it holds — a
    /// format that cannot print it without changing what it means (a Svelte in-tag `//`
    /// comment holding a lone `<CR>`, which the format path's line-terminator fold would end
    /// early), or a type strip that cannot erase a construct (`tsv_ts::StripError`). It
    /// covers the bytes `start..end`.
    ///
    /// The full text is rendered here, with the `line:col` header and excerpt of `start` in
    /// `source` under `coordinates` that a located error prints, so it reads like every other
    /// error, and the span is kept ([`Error::to_report`]). But it is **not a syntax error** —
    /// no [`Error::position`], no `Error::wire_point`, [`Error::kind`]
    /// [`ErrorKind::Refusal`]: the source is not malformed (`parse` accepts it),
    /// so every surface reports it apart from a parse failure — the CLI's `Error:` prefix, the
    /// npm facade's `kind: 'refused'`.
    ///
    /// `source` must be the caller's own text: neither `Error::shift_position` nor the
    /// line-terminator fold's mapping moves a refusal.
    #[doc(hidden)]
    #[cold]
    #[inline(never)]
    pub fn refusal(
        message: &str,
        source: &str,
        start: usize,
        end: usize,
        coordinates: WireCoordinates,
    ) -> Self {
        let report = ErrorReport::refusal(message, source, start, end, coordinates);
        Error::new(Repr::Refused {
            message: report.message.into(),
            frame: report.frame.into(),
            // the same ends the report's points are taken at: `end` never short of `start`
            span: start..end.max(start),
            start: report.start,
            end: report.end,
        })
    }

    /// The error as tsv's bindings (its npm packages) report it — message, frame and span —
    /// for every error with a point: a syntax error or a depth limit (its span the point
    /// alone: `end == start`) and a refusal (its own span, `kind` [`ErrorKind::Refusal`]).
    /// `None` for a source over the size cap ([`ErrorKind::TooLarge`]), which has no point.
    /// Every error a public parse, format or strip entry point returns is otherwise `Some`;
    /// only an error from tsv's own embedded plumbing, before its host has located it, has no
    /// frame yet.
    ///
    /// The points are the canonical parser's coordinates, not an editor's: a TypeScript
    /// document counts a leading BOM and ends a line at every ECMAScript terminator (a lone `\r`,
    /// U+2028 and U+2029 included), where a Svelte or CSS document elides the BOM and ends a
    /// line at `\n` alone. An editor position comes from
    /// [`Error::span`] — UTF-8 bytes of the caller's own text — mapped through the editor's
    /// text model.
    ///
    /// Each call renders the report anew (two allocated `String`s); keep the result rather
    /// than calling it per field.
    #[must_use]
    pub fn to_report(&self) -> Option<ErrorReport> {
        if let Repr::Refused {
            frame, start, end, ..
        } = &self.0.kind
        {
            return Some(ErrorReport {
                message: self.0.kind.message(),
                frame: frame.to_string(),
                start: *start,
                end: *end,
                kind: ErrorKind::Refusal,
            });
        }
        let (_, context) = self.0.kind.located()?;
        let context = context.as_ref()?;
        Some(ErrorReport {
            message: self.0.kind.message(),
            frame: context.frame(),
            start: context.point,
            end: context.point,
            kind: self.kind(),
        })
    }

    /// Reject a source longer than the `u32` span offsets can index (> 4 GiB − 1).
    /// Every public parse entry point calls this before touching the source; the
    /// lexers and `Span`/`Token` assume the cap holds rather than re-checking.
    #[doc(hidden)]
    pub fn ensure_source_fits(source: &str) -> Result<()> {
        // `try_from` rather than `len > u32::MAX as usize`: on a 32-bit target (wasm32)
        // `usize` is `u32`, the comparison is vacuous, and clippy rejects it as such.
        if u32::try_from(source.len()).is_err() {
            return Err(Error::source_too_large(source.len(), u32::MAX as usize));
        }
        Ok(())
    }

    /// Lift a position out of a lexer's own coordinates into the document's.
    ///
    /// An `Error::lex` position indexes the lexer's `source`, which for the TypeScript and
    /// CSS lexers is routinely a **slice** of the document the error is finally rendered
    /// against: a Svelte `<script>` / `<style>` island or template expression, the CSS
    /// declaration-value scan (`source[from..]`). [`Error::with_context`] is handed the
    /// whole document, so a slice-local position points at the wrong construct — an error
    /// on line 4 of a component rendered against line 1, out in the markup.
    ///
    /// A position is lifted **once per coordinate frame it is lifted across** — the
    /// escape decoder's digit-relative position to its backslash, the backslash to the
    /// literal's content, the content to the lexer's source, the lexer's source to the
    /// document (the lexer's `base_offset`) — each lift applied by the code that owns that
    /// frame, and never again by a wrapper delegating to it. A frame lifted twice runs the
    /// position past the end of the source, where the context clamps it to the end of the
    /// document, so the caret lands there instead of on the construct.
    ///
    /// The parser side needs none of this: its positions are already host coordinates (the
    /// TypeScript and CSS parsers' `current_pos` adds the same `base_offset`; the Svelte
    /// parser's tokens are document offsets). Nor does the Svelte lexer: it always scans
    /// the whole document, resuming at a document offset after a jumped scan, so its
    /// positions are document offsets by construction.
    #[doc(hidden)]
    #[cold]
    #[inline(never)]
    pub fn shift_position(mut self, base_offset: usize) -> Self {
        // A positionless error has nothing to shift.
        if let Some((position, context)) = self.0.kind.located_mut() {
            debug_assert!(
                context.is_none(),
                "shift_position after with_context leaves the context at the unshifted point"
            );
            *position += base_offset;
        }
        self
    }

    /// Fill in where the error sits in `source` — the document every position of this
    /// error indexes — under the document's `coordinates`: the point its message header
    /// prints and `Error::wire_point` reports, and the line excerpted under it. Each
    /// language crate's public parse entry points call this with that language's
    /// coordinates (`tsv_ts::WIRE_COORDINATES` and its siblings). The embedded entry points
    /// `tsv_svelte` uses for `<script>` / `<style>` bodies do not: their source is a slice of
    /// a host document, so their errors leave context-free and the host
    /// (`tsv_svelte::__private::parse`) fills them over the whole document.
    ///
    /// ```ignore
    /// parser::parse(source).map_err(|e| e.with_context(source, WIRE_COORDINATES))
    /// ```
    #[doc(hidden)]
    #[must_use]
    pub fn with_context(mut self, source: &str, coordinates: WireCoordinates) -> Self {
        // Filling in place rather than rebuilding the variant: the payload is already
        // boxed, so this is a write through the pointer instead of a 96-byte move.
        // A positionless error has no line to excerpt.
        if let Some((position, slot)) = self.0.kind.located_mut() {
            // One fill per error: a second would overwrite the first with whatever text it
            // was handed. Re-taking a context deliberately is `unfold`'s job, not this one's.
            debug_assert!(
                slot.is_none(),
                "with_context on an error that already has one"
            );
            *slot = Some(ErrorContext::from_source(source, *position, coordinates));
        }
        self
    }

    /// Where the error sits, in the wire coordinates of the document it was parsed from:
    /// the offset a wire node starting there would carry, and the `loc` point
    /// (`line` 1-based, `column` 0-based UTF-16 units) the document's line rule gives it —
    /// the numbers its message header prints, as `line:column+1`.
    ///
    /// `None` for a source over the `u32` cap ([`ErrorKind::TooLarge`]) and for a refusal,
    /// whose span is [`Error::to_report`]'s (and, as for [`Error::to_report`], for an error from
    /// tsv's embedded plumbing its host has not located yet, which no public entry point
    /// returns). Hidden: [`Error::to_report`]'s `start` is the public spelling, and it
    /// answers a refusal too.
    #[doc(hidden)]
    #[must_use]
    pub fn wire_point(&self) -> Option<WirePoint> {
        self.0
            .kind
            .located()
            .and_then(|(_, context)| context.as_ref())
            .map(|context| context.point)
    }

    /// Lift an error raised by a parse of the CR-folded text
    /// ([`crate::printing::normalize_carriage_returns`]) back onto `original`, the text the
    /// caller handed over: the position moves to the original byte it was folded from
    /// ([`crate::printing::unfold_position`]), and the context is re-taken there, in the
    /// coordinates it was first taken in. Reached only through
    /// [`crate::printing::FoldedSource::parse_with`], which holds both texts.
    pub(crate) fn unfold(mut self, original: &str) -> Self {
        if let Some((position, slot)) = self.0.kind.located_mut() {
            *position = crate::printing::unfold_position(original, *position);
            if let Some(context) = slot {
                *context = ErrorContext::from_source(original, *position, context.coordinates);
            }
        }
        self
    }
}

impl Repr {
    /// The position and context slots of a located error, `None` for the kinds that are not
    /// syntax errors (`SourceTooLarge`; `Refused`, whose point is fixed at construction).
    /// Which variants carry a position is stated here and in [`Repr::located_mut`]
    /// — one match cannot lend both a shared and an exclusive borrow — so `position`,
    /// `shift_position` and `with_context` restate no variant list of their own, and a new
    /// variant is classified in these two.
    fn located(&self) -> Option<(&usize, &Option<ErrorContext>)> {
        match self {
            Repr::UnexpectedToken {
                position, context, ..
            }
            | Repr::UnexpectedEof { position, context }
            | Repr::InvalidSyntax {
                position, context, ..
            }
            | Repr::InvalidExpression {
                position, context, ..
            }
            | Repr::TooDeep {
                position, context, ..
            } => Some((position, context)),
            Repr::SourceTooLarge { .. } | Repr::Refused { .. } => None,
        }
    }

    /// [`Repr::located`], mutably — the same variant list, kept in step.
    fn located_mut(&mut self) -> Option<(&mut usize, &mut Option<ErrorContext>)> {
        match self {
            Repr::UnexpectedToken {
                position, context, ..
            }
            | Repr::UnexpectedEof { position, context }
            | Repr::InvalidSyntax {
                position, context, ..
            }
            | Repr::InvalidExpression {
                position, context, ..
            }
            | Repr::TooDeep {
                position, context, ..
            } => Some((position, context)),
            Repr::SourceTooLarge { .. } | Repr::Refused { .. } => None,
        }
    }
}

/// Every offset an `Error` holds is within a source `Error::ensure_source_fits` admitted.
fn byte_offset(p: usize) -> u32 {
    debug_assert!(u32::try_from(p).is_ok(), "offset {p} past the size cap");
    u32::try_from(p).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::location::{LeadingBom, LineRule};

    /// A TypeScript document's coordinates: ECMAScript lines, a BOM counted.
    const ECMA: WireCoordinates = WireCoordinates::new(LineRule::Ecmascript, LeadingBom::Counted);
    /// A Svelte or CSS document's coordinates: `\n` lines, a BOM elided.
    const LF: WireCoordinates = WireCoordinates::new(LineRule::Lf, LeadingBom::Elided);

    fn point(offset: u32, line: u32, column: u32) -> WirePoint {
        WirePoint {
            offset,
            line,
            column,
        }
    }

    /// Each kind's surface names, and `is_parse_error` agreeing with the errors of that kind:
    /// a located kind's error has a position, the others' none.
    #[test]
    fn error_kind_surface_names() {
        let errors = [
            Error::invalid_syntax("bad".to_owned(), 0),
            Error::depth_limit(DepthLimit::Nesting, 0),
            Error::refusal("no", "ab", 0, 1, ECMA),
            Error::source_too_large(5, 4),
        ];
        let names: Vec<_> = errors
            .iter()
            .map(|e| (e.kind(), e.kind().binding_kind(), e.kind().is_parse_error()))
            .collect();
        assert_eq!(
            names,
            [
                (ErrorKind::Syntax, Some("parse"), true),
                (ErrorKind::TooDeep, Some("too_deep"), true),
                (ErrorKind::Refusal, Some("refused"), false),
                (ErrorKind::TooLarge, None, false),
            ]
        );
        for e in &errors {
            assert_eq!(e.kind().is_parse_error(), e.position().is_some(), "{e:#}");
        }
    }

    /// The `line:col` header of a rendered caret-form message.
    fn header(rendered: &str) -> &str {
        let located = rendered.lines().nth(1).expect("a located line");
        located.split_once(' ').map_or(located, |(head, _)| head)
    }

    /// A column at the `u32` cap prints its 1-based form without overflowing: the cap
    /// admits a source of exactly `u32::MAX` bytes, so an EOF error on its single line
    /// sits at column `u32::MAX`.
    #[test]
    fn test_header_column_at_the_u32_cap() {
        let ctx = ErrorContext {
            source_line: "x".into(),
            caret_column: 1,
            point: point(u32::MAX, 1, u32::MAX),
            coordinates: ECMA,
        };
        let rendered = ctx.format_with_caret("Unexpected end of input");
        assert_eq!(header(&rendered), "1:4294967296", "{rendered:?}");
    }

    /// The goal-gate mark rides the payload through the two rewrites a located error
    /// takes on its way out of an embedded parse — the offset shift and the context
    /// fill — and every other constructor leaves it unset.
    #[test]
    fn test_goal_gate_mark_survives_shift_and_context() {
        let e = Error::goal_gate("'export' is only allowed in a module".to_string(), 0)
            .shift_position(3)
            .with_context("x; export {};", ECMA);
        assert!(e.is_goal_gated());
        assert_eq!(e.position(), Some(3));
        assert!(!Error::invalid_syntax("x".to_string(), 0).is_goal_gated());
        assert!(!Error::unexpected_eof(0).is_goal_gated());
    }

    /// `into_goal_gate` marks an error of any kind — the refusal a name `await` hits at
    /// its operand is whatever the name reading raised there — and changes nothing the
    /// error renders or reports.
    #[test]
    fn test_into_goal_gate_keeps_the_kind_and_its_message() {
        let plain = Error::unexpected_token("';'".to_string(), "identifier".to_string(), 6)
            .with_context("await x;", ECMA);
        let gated = plain.clone().into_goal_gate();
        assert!(!plain.is_goal_gated());
        assert!(gated.is_goal_gated());
        assert_eq!(gated.to_string(), plain.to_string());
        assert_eq!(gated.position(), Some(6));
        assert_eq!(gated.wire_point(), plain.wire_point());
    }

    /// `{:#}` forwards to the boxed kind, so the rendered message must be exactly what the
    /// payload's arms produce — both the bare `at position N` fallback and the caret form
    /// `with_context` fills in. The error-message fixtures and `input_invalid_*` gate this
    /// at the product level (the CLI prints `{:#}`); this pins it beside the forwarding impl.
    #[test]
    fn test_alternate_display_renders_the_frame() {
        let source = "let x =\ny";

        let e = Error::invalid_syntax("bad token".to_string(), 4);
        assert_eq!(format!("{e:#}"), "bad token at position 4");
        assert_eq!(
            format!("{:#}", e.with_context(source, ECMA)),
            "bad token\n1:5 let x =\n        ^ here"
        );

        let e = Error::unexpected_token("';'".to_string(), "'y'".to_string(), 8);
        assert_eq!(format!("{e:#}"), "Expected ';', found 'y' at position 8");
        assert_eq!(
            format!("{:#}", e.with_context(source, ECMA)),
            "Expected ';', found 'y'\n2:1 y\n    ^ here"
        );

        assert_eq!(
            format!("{:#}", Error::unexpected_eof(9)),
            "Unexpected end of input at position 9"
        );
        assert_eq!(
            format!("{:#}", Error::invalid_expression("'='".to_string(), 6)),
            "Expected expression, found '=' at position 6"
        );
        assert_eq!(
            format!("{:#}", Error::source_too_large(5, 4)),
            "Source too large: 5 bytes (maximum: 4 bytes / 4 GiB)"
        );

        // `with_context` on the context-free variant is a no-op, not a panic, and it has
        // no point to report.
        let too_large = Error::source_too_large(5, 4).with_context(source, ECMA);
        assert_eq!(
            format!("{too_large:#}"),
            "Source too large: 5 bytes (maximum: 4 bytes / 4 GiB)"
        );
        assert_eq!(too_large.wire_point(), None);
        // Nor does a located error no context has been filled for.
        assert_eq!(Error::unexpected_eof(9).wire_point(), None);

        // `Debug` prints the public view — no private payload, no `Error(..)` wrapper.
        assert_eq!(
            format!("{:?}", Error::unexpected_eof(9)),
            "Error { kind: Syntax, message: \"Unexpected end of input\", span: Some(Span { start: 9, end: 9 }) }"
        );
        assert_eq!(
            format!("{too_large:?}"),
            "Error { kind: TooLarge, message: \"Source too large: 5 bytes (maximum: 4 bytes / 4 GiB)\", span: None }"
        );
    }

    /// `{}` is one line: the message and the frame header's `line:col`, a byte offset for a
    /// located error no context has been filled for, the message alone without a position.
    #[test]
    fn test_display_is_one_line() {
        let source = "let x =\ny";
        let e = Error::invalid_syntax("bad token".to_string(), 4);
        assert_eq!(e.to_string(), "bad token (at byte 4)");
        assert_eq!(e.with_context(source, ECMA).to_string(), "bad token (1:5)");
        let e = Error::unexpected_token("';'".to_string(), "'y'".to_string(), 8)
            .with_context(source, ECMA);
        assert_eq!(e.to_string(), "Expected ';', found 'y' (2:1)");
        // the header's numbers, and the full text's first line, exactly
        let alternate = format!("{e:#}");
        let message = alternate.lines().next().unwrap();
        assert_eq!(message, e.message());
        assert_eq!(e.to_string(), format!("{message} ({})", header(&alternate)));
        assert_eq!(
            Error::source_too_large(5, 4).to_string(),
            "Source too large: 5 bytes (maximum: 4 bytes / 4 GiB)"
        );
        let refusal = Error::refusal("no", "a\nbc", 3, 4, LF);
        assert_eq!(refusal.to_string(), "no (2:2)");
        // a column at the `u32` cap prints whole, as the header does
        let at_cap = Error::new(Repr::UnexpectedEof {
            position: 0,
            context: Some(ErrorContext {
                source_line: "x".into(),
                caret_column: 1,
                point: point(u32::MAX, 1, u32::MAX),
                coordinates: ECMA,
            }),
        });
        assert_eq!(at_cap.to_string(), "Unexpected end of input (1:4294967296)");
    }

    /// `kind()` names each payload; `span()` is the point as an empty range for a located
    /// error, the refused bytes for a refusal, nothing for the size cap.
    #[test]
    fn test_kind_and_span() {
        let syntax = Error::invalid_syntax("bad".to_string(), 4).with_context("let x =\ny", ECMA);
        assert_eq!(syntax.kind(), ErrorKind::Syntax);
        assert_eq!(syntax.span().map(Span::range), Some(4..4));
        for e in [
            Error::unexpected_token("a".to_string(), "b".to_string(), 2),
            Error::unexpected_eof(2),
            Error::invalid_expression("b".to_string(), 2),
            Error::goal_gate("g".to_string(), 2),
        ] {
            assert_eq!(e.kind(), ErrorKind::Syntax, "{e:?}");
            // unfilled, the position is already the caller's
            assert_eq!(e.span().map(Span::range), Some(2..2), "{e:?}");
        }
        let deep = Error::depth_limit(DepthLimit::Nesting, 7);
        assert_eq!(deep.kind(), ErrorKind::TooDeep);
        assert_eq!(deep.span().map(Span::range), Some(7..7));
        let refusal = Error::refusal("no", "ab\ncd", 3, 5, LF);
        assert_eq!(refusal.kind(), ErrorKind::Refusal);
        assert_eq!(refusal.span().map(Span::range), Some(3..5));
        // an end short of the start is the start, as the report's points take it
        assert_eq!(
            Error::refusal("no", "abcd", 3, 1, LF)
                .span()
                .map(Span::range),
            Some(3..3)
        );
        let too_large = Error::source_too_large(5, 4);
        assert_eq!(too_large.kind(), ErrorKind::TooLarge);
        assert_eq!(too_large.span(), None);
        // the goal-gate mark and a shift move nothing but what they say
        let shifted = Error::invalid_syntax("bad".to_string(), 2).shift_position(10);
        assert_eq!(shifted.span().map(Span::range), Some(12..12));
    }

    /// The excerpt is bounded by the ECMAScript terminator class, not by `\n` alone, in
    /// EVERY language's coordinates. On a lone-`<CR>` source the `\n`-only reading made the
    /// whole file one excerpt, carrying raw `<CR>`s — which a terminal renders by
    /// overwriting, hiding the very text the caret points into. The header's line is the
    /// coordinates' own: the ECMAScript count for a TypeScript document, `\n` alone for a
    /// Svelte or CSS one.
    #[test]
    fn context_bounds_the_line_on_every_terminator() {
        let cr = "let a = 1;\rlet b = 2;\r";
        for coordinates in [ECMA, LF] {
            let ctx = ErrorContext::from_source(cr, 15, coordinates);
            assert_eq!(&*ctx.source_line, "let b = 2;");
            assert_eq!(ctx.caret_column, 4);
        }
        assert_eq!(
            ErrorContext::from_source(cr, 15, ECMA).point,
            point(15, 2, 4)
        );
        assert_eq!(
            ErrorContext::from_source(cr, 15, LF).point,
            point(15, 1, 15)
        );

        // `<CR><LF>` is ONE terminator, so the second line is still line 2 — and `\n`
        // alone counts it once too.
        let crlf = "let a = 1;\r\nlet b = 2;\r\n";
        for coordinates in [ECMA, LF] {
            let ctx = ErrorContext::from_source(crlf, 16, coordinates);
            assert_eq!(&*ctx.source_line, "let b = 2;");
            assert_eq!(ctx.caret_column, 4);
            assert_eq!(ctx.point, point(16, 2, 4));
        }

        // `<LS>` and `<PS>` terminate a line for ECMAScript, and are ordinary characters
        // (one UTF-16 unit each) on a `\n` line.
        let ls = "let a = 1;\u{2028}let b = 2;";
        for coordinates in [ECMA, LF] {
            let ctx = ErrorContext::from_source(ls, 17, coordinates);
            assert_eq!(&*ctx.source_line, "let b = 2;");
            assert_eq!(ctx.caret_column, 4);
        }
        assert_eq!(
            ErrorContext::from_source(ls, 17, ECMA).point,
            point(15, 2, 4)
        );
        assert_eq!(
            ErrorContext::from_source(ls, 17, LF).point,
            point(15, 1, 15)
        );
    }

    /// The rendered excerpt never carries a raw terminator or a leading BOM, and the header
    /// is the point's `line:column+1` — whatever the coordinates and wherever the error sits.
    #[test]
    fn header_is_the_point_and_the_excerpt_holds_no_terminator() {
        let sources = [
            "a\rb\r\nc\u{2028}d\u{2029}e\nf",
            "\u{FEFF}x𝒜y\r\nz",
            "",
            "\r\n",
        ];
        for source in sources {
            for coordinates in [ECMA, LF] {
                for position in 0..=source.len() + 2 {
                    let e = Error::invalid_syntax("bad".to_string(), position)
                        .with_context(source, coordinates);
                    let p = e.wire_point().expect("a located, filled error has a point");
                    let rendered = format!("{e:#}");
                    assert_eq!(header(&rendered), format!("{}:{}", p.line, p.column + 1));
                    let excerpt = rendered.lines().nth(1).expect("located line");
                    assert!(
                        !excerpt.contains(['\r', '\u{2028}', '\u{2029}']),
                        "{source:?} @ {position}: {rendered:?}"
                    );
                    assert!(
                        !excerpt.contains('\u{FEFF}'),
                        "{source:?} @ {position}: {rendered:?}"
                    );
                    assert_eq!(rendered.split('\n').count(), 3, "{rendered:?}");
                }
            }
        }
    }

    /// `WireCoordinates::point` across both line rules and both BOM readings.
    #[test]
    fn wire_point_across_rules_and_bom_readings() {
        // An astral character is two UTF-16 units: `start` and the column both step 2.
        let astral = "a𝒜b";
        assert_eq!(ECMA.point(astral, 5), point(3, 1, 3));
        assert_eq!(LF.point(astral, 5), point(3, 1, 3));
        // A position INSIDE a multibyte character floors to its start.
        for inside in 2..=4 {
            assert_eq!(ECMA.point(astral, inside), point(1, 1, 1));
        }
        // Past the end clamps to the end.
        assert_eq!(ECMA.point(astral, 99), point(4, 1, 4));
        assert_eq!(ECMA.point("", 3), point(0, 1, 0));

        // A leading BOM: counted, it is one unit at position 0 (acorn); elided, it occupies
        // no position, so everything after it — line 1's columns included — is one lower.
        let bom = "\u{FEFF}ab\ncd";
        assert_eq!(ECMA.point(bom, 0), point(0, 1, 0));
        assert_eq!(LF.point(bom, 0), point(0, 1, 0));
        // Inside the BOM's three bytes floors to 0.
        assert_eq!(LF.point(bom, 2), point(0, 1, 0));
        assert_eq!(ECMA.point(bom, 4), point(2, 1, 2));
        assert_eq!(LF.point(bom, 4), point(1, 1, 1));
        assert_eq!(ECMA.point(bom, 7), point(5, 2, 1));
        assert_eq!(LF.point(bom, 7), point(4, 2, 1));
        // A U+FEFF anywhere but byte 0 is an ordinary character under both readings.
        assert_eq!(LF.point("a\u{FEFF}b", 4), point(2, 1, 2));

        // Inside `<CR><LF>` — the byte between the two — the CR has not ended the line
        // (CRLF is one terminator, ended by its LF), so the point is the CR's line, one
        // column past it. `\n` alone reads the CR as an ordinary character: the same point.
        let crlf = "ab\r\ncd";
        assert_eq!(ECMA.point(crlf, 3), point(3, 1, 3));
        assert_eq!(LF.point(crlf, 3), point(3, 1, 3));
        assert_eq!(ECMA.point(crlf, 4), point(4, 2, 0));
        assert_eq!(LF.point(crlf, 4), point(4, 2, 0));

        // A lone CR, U+2028 and U+2029 break an ECMAScript line only.
        for terminator in ["\r", "\u{2028}", "\u{2029}"] {
            let source = format!("ab{terminator}cd");
            let at = source.len() - 1;
            assert_eq!(ECMA.point(&source, at), point(4, 2, 1), "{terminator:?}");
            assert_eq!(LF.point(&source, at), point(4, 1, 4), "{terminator:?}");
        }
    }

    /// `unfold_position` maps a byte offset in the CR-folded text back to the byte the fold
    /// produced it from: a CRLF's single folded LF maps to the CR that opens the pair, a
    /// lone CR's LF to that CR, and every later byte past the dropped LFs.
    #[test]
    fn unfold_position_maps_folded_offsets_to_the_original() {
        use crate::printing::{normalize_carriage_returns, unfold_position};

        // No CR: the identity.
        for p in 0..=6 {
            assert_eq!(unfold_position("ab\ncdé", p), p);
        }
        // CRLF: folded "a\nb\nc" from "a\r\nb\r\nc".
        let original = "a\r\nb\r\nc";
        assert_eq!(normalize_carriage_returns(original).text(), "a\nb\nc");
        let expected = [0, 1, 3, 4, 6, 7];
        for (folded, original_pos) in expected.into_iter().enumerate() {
            assert_eq!(unfold_position(original, folded), original_pos, "{folded}");
        }
        // Lone CR: the fold changes the byte, not the length.
        for p in 0..=5 {
            assert_eq!(unfold_position("a\rb\rc", p), p);
        }
        // Mixed, with a multibyte character ahead: folded "é\nx\ny" from "é\r\nx\ry".
        let original = "é\r\nx\ry";
        assert_eq!(normalize_carriage_returns(original).text(), "é\nx\ny");
        let expected = [0, 1, 2, 4, 5, 6, 7];
        for (folded, original_pos) in expected.into_iter().enumerate() {
            assert_eq!(unfold_position(original, folded), original_pos, "{folded}");
        }
    }

    /// A line longer than the window is cut to `EXCERPT_CONTEXT` characters each side of the
    /// caret's character, each cut end marked, the caret still under the error and the header still the
    /// true point; a line inside the window is echoed whole.
    #[test]
    fn a_long_line_is_excerpted_around_the_caret() {
        let before = "a".repeat(EXCERPT_CONTEXT + 50);
        let after = "b".repeat(EXCERPT_CONTEXT + 50);
        let source = format!("{before}X{after}");
        let position = before.len();
        let frame = ErrorContext::from_source(&source, position, ECMA).frame();
        let (line, caret) = frame.split_once('\n').expect("two lines");
        let header = format!("1:{}", position + 1);
        assert_eq!(
            line,
            format!(
                "{header} …{}X{}…",
                "a".repeat(EXCERPT_CONTEXT),
                "b".repeat(EXCERPT_CONTEXT)
            )
        );
        // the caret sits under the `X`: the header, its space, the mark, the kept prefix
        let column = caret.find('^').expect("a caret");
        assert_eq!(column, header.len() + 1 + 1 + EXCERPT_CONTEXT);
        assert_eq!(line.chars().nth(column), Some('X'));

        // at the window's edge nothing is cut
        let fits = format!(
            "{}X{}",
            "a".repeat(EXCERPT_CONTEXT),
            "b".repeat(EXCERPT_CONTEXT - 1)
        );
        let frame = ErrorContext::from_source(&fits, EXCERPT_CONTEXT, ECMA).frame();
        assert!(!frame.contains(EXCERPT_CUT), "{frame}");
    }

    /// A refusal renders the located error's `line:col` header and excerpt and reports its
    /// span, but carries no position a binding could report as a syntax error's point — and
    /// an unfold, which re-takes a located error's context, leaves its already-caller-side
    /// text alone.
    #[test]
    fn a_refusal_renders_its_point_but_is_no_syntax_error() {
        let source = "ab\nc\rd";
        // The `<CR>` itself, as the Svelte format entry's refusal points: the header counts
        // `\n` lines, the excerpt stops at the `<CR>`.
        let refusal = Error::refusal("no", source, 4, 5, LF);
        assert_eq!(format!("{refusal:#}"), "no\n2:2 c\n     ^ here");
        assert_eq!(refusal.position(), None);
        assert_eq!(refusal.wire_point(), None);
        assert_eq!(refusal.kind(), ErrorKind::Refusal);
        assert_eq!(refusal.span().map(Span::range), Some(4..5));
        assert_eq!(
            refusal.to_report(),
            Some(ErrorReport {
                message: "no".to_owned(),
                frame: "2:2 c\n     ^ here".to_owned(),
                start: point(4, 2, 1),
                end: point(5, 2, 2),
                kind: ErrorKind::Refusal,
            })
        );
        assert_eq!(
            format!("{:#}", refusal.clone().unfold(source)),
            format!("{refusal:#}")
        );
    }

    /// A message quoting source text never carries a raw line terminator: LF, CR, U+2028 and
    /// U+2029 are spelled `<U+XXXX>`, in the full text and the report alike, for a syntax
    /// error and a refusal — so the message stays one line and the full text stays
    /// `message + "\n" + frame`.
    #[test]
    fn a_message_spells_out_its_line_terminators() {
        let source = "x\ny";
        for (raw, spelled) in [
            ("a\nb", "a<U+000A>b"),
            ("a\rb", "a<U+000D>b"),
            ("a\r\nb", "a<U+000D><U+000A>b"),
            ("a\u{2028}b", "a<U+2028>b"),
            ("a\u{2029}b", "a<U+2029>b"),
            ("plain", "plain"),
        ] {
            let e = Error::invalid_syntax(format!("bad '{raw}'"), 2).with_context(source, ECMA);
            let report = e.to_report().expect("a filled syntax error reports");
            assert_eq!(report.message, format!("bad '{spelled}'"));
            assert_eq!(e.message(), report.message);
            assert_eq!(
                format!("{e:#}"),
                format!("{}\n{}", report.message, report.frame)
            );
            let e = Error::unexpected_token("';'".to_string(), format!("'{raw}'"), 2)
                .with_context(source, ECMA);
            let report = e.to_report().expect("reports");
            assert_eq!(report.message, format!("Expected ';', found '{spelled}'"));
            assert_eq!(e.message(), report.message);
            let refusal = Error::refusal(raw, source, 2, 3, LF);
            let report = refusal.to_report().expect("a refusal reports");
            assert_eq!(report.message, spelled);
            assert_eq!(refusal.message(), report.message);
            assert_eq!(
                format!("{refusal:#}"),
                format!("{}\n{}", report.message, report.frame)
            );
        }
    }

    /// A filled syntax error reports its message and frame apart — the two its full text
    /// joins with one `\n` — over a one-point span; an unfilled one and the size cap report
    /// nothing.
    #[test]
    fn a_syntax_error_reports_its_message_frame_and_point() {
        let source = "let x =\ny";
        let e = Error::unexpected_token("';'".to_string(), "'y'".to_string(), 8);
        assert_eq!(e.to_report(), None);
        let e = e.with_context(source, ECMA);
        let report = e.to_report().expect("a filled syntax error reports");
        assert_eq!(report.message, "Expected ';', found 'y'");
        assert_eq!(e.message(), report.message);
        assert_eq!(report.frame, "2:1 y\n    ^ here");
        assert_eq!(report.start, point(8, 2, 0));
        assert_eq!(report.end, report.start);
        assert_eq!(report.kind, ErrorKind::Syntax);
        assert_eq!(
            format!("{e:#}"),
            format!("{}\n{}", report.message, report.frame)
        );
        // the size cap reports nothing, but still has its message
        let too_large = Error::source_too_large(5, 4);
        assert_eq!(too_large.to_report(), None);
        assert_eq!(
            too_large.message(),
            "Source too large: 5 bytes (maximum: 4 bytes / 4 GiB)"
        );
        assert_eq!(too_large.message(), format!("{too_large:#}"));
    }

    /// An error raised over the folded text, unfolded, is the error a parse of the original
    /// would report at the same character: position, point and message.
    #[test]
    fn unfold_error_retakes_the_context_over_the_original() {
        let original = "a;\r\nb;\r\n  @";
        let folded = crate::printing::normalize_carriage_returns(original);
        let at_folded = folded.text().find('@').expect("@");
        let e =
            Error::invalid_syntax("bad".to_string(), at_folded).with_context(folded.text(), ECMA);
        let unfolded = folded.unfold_error(e);
        let at_original = original.find('@').expect("@");
        let direct =
            Error::invalid_syntax("bad".to_string(), at_original).with_context(original, ECMA);
        assert_eq!(unfolded.position(), Some(at_original));
        assert_eq!(unfolded.wire_point(), direct.wire_point());
        assert_eq!(format!("{unfolded:#}"), format!("{direct:#}"));
        assert_eq!(unfolded.wire_point(), Some(point(10, 3, 2)));

        // A text the fold left alone is handed back untouched.
        let plain = "a;\n@";
        let folded = crate::printing::normalize_carriage_returns(plain);
        let e = Error::invalid_syntax("bad".to_string(), 3).with_context(plain, LF);
        assert_eq!(folded.unfold_error(e.clone()), e);
    }

    /// A position INSIDE a terminator sequence — the byte between a `<CR>` and its `<LF>`
    /// — belongs to the line that sequence ends, and the excerpt stops before the `<CR>`
    /// rather than carrying it.
    #[test]
    fn context_of_a_position_inside_a_terminator_sequence() {
        let crlf = "let a = 1;\r\nlet b = 2;\r\n";
        let ctx = ErrorContext::from_source(crlf, 11, ECMA);
        assert_eq!(&*ctx.source_line, "let a = 1;");
        assert_eq!(ctx.caret_column, 10);
        assert_eq!(ctx.point, point(11, 1, 11));
    }

    /// The caret pads by DISPLAY width; the header's column counts UTF-16 units — the
    /// two differ from a byte count in opposite directions, and a byte count gets both
    /// wrong.
    #[test]
    fn caret_lands_under_its_token_past_a_multibyte_prefix() {
        // `à` is 2 bytes, 1 UTF-16 unit, 1 column: a byte column would report 12 and pad one
        // space too far.
        let src = "const à = ;";
        let ctx = ErrorContext::from_source(src, src.find(';').expect("semi"), ECMA);
        assert_eq!(ctx.point.column, 10);
        assert_eq!(
            ctx.format_with_caret("bad"),
            "bad\n1:11 const à = ;\n               ^ here"
        );

        // `𝒜` is 4 bytes, 1 character, 1 display column and 2 UTF-16 units: the header
        // counts the units (the wire's column), the caret pads the one column it prints.
        let src = "x𝒜 = ;";
        let ctx = ErrorContext::from_source(src, src.find(';').expect("semi"), ECMA);
        assert_eq!(ctx.point.column, 6);
        assert_eq!(
            ctx.format_with_caret("bad"),
            "bad\n1:7 x𝒜 = ;\n         ^ here"
        );

        // A tab is 1 character and however many columns the terminal's stops give it, so
        // the pad echoes the tab itself rather than guessing a width for it.
        let src = "\tconst a = ;";
        let ctx = ErrorContext::from_source(src, src.find(';').expect("semi"), ECMA);
        assert_eq!(ctx.point.column, 11);
        assert_eq!(
            ctx.format_with_caret("bad"),
            "bad\n1:12 \tconst a = ;\n     \t          ^ here"
        );

        // An elided BOM moves line 1's header column, never the caret: the excerpt leaves
        // it out (`leading_bom_is_not_echoed`).
        let src = "\u{FEFF}a = ;";
        let ctx = ErrorContext::from_source(src, src.find(';').expect("semi"), LF);
        assert_eq!(ctx.point, point(4, 1, 4));
        assert_eq!(
            ctx.format_with_caret("bad"),
            "bad\n1:5 a = ;\n        ^ here"
        );
    }

    /// The excerpt is display text, so it never shows a leading BOM, whatever the language;
    /// the header keeps the wire's reading of it — counted on line 1 for TypeScript, elided
    /// for Svelte and CSS. Only the byte-0 mark goes: a content U+FEFF stays, and so does
    /// every line past the first.
    #[test]
    fn leading_bom_is_not_echoed() {
        let src = "\u{FEFF}a = ;";
        let semi = src.find(';').expect("semi");
        // Counted: the header's column is one higher, the excerpt and caret the same.
        let ctx = ErrorContext::from_source(src, semi, ECMA);
        assert_eq!(&*ctx.source_line, "a = ;");
        assert_eq!(ctx.caret_column, 4);
        assert_eq!(ctx.point, point(5, 1, 5));
        assert_eq!(
            ctx.format_with_caret("bad"),
            "bad\n1:6 a = ;\n        ^ here"
        );
        let ctx = ErrorContext::from_source(src, semi, LF);
        assert_eq!(&*ctx.source_line, "a = ;");
        assert_eq!(ctx.caret_column, 4);

        // At the BOM itself, and inside its three bytes (floored to it): the caret is under
        // the excerpt's first character.
        for position in 0..=2 {
            for coordinates in [ECMA, LF] {
                let ctx = ErrorContext::from_source(src, position, coordinates);
                assert_eq!(&*ctx.source_line, "a = ;");
                assert_eq!(ctx.caret_column, 0);
                assert_eq!(ctx.format_with_caret("bad"), "bad\n1:1 a = ;\n    ^ here");
            }
        }
        // Just past it: the excerpt's first character, the header counting the BOM or not.
        assert_eq!(
            ErrorContext::from_source(src, 3, ECMA).format_with_caret("bad"),
            "bad\n1:2 a = ;\n    ^ here"
        );
        assert_eq!(
            ErrorContext::from_source(src, 3, LF).format_with_caret("bad"),
            "bad\n1:1 a = ;\n    ^ here"
        );

        // A BOM-only source is one empty line, at either end of the mark.
        for position in [0, 3] {
            let ctx = ErrorContext::from_source("\u{FEFF}", position, ECMA);
            assert_eq!(&*ctx.source_line, "");
            assert_eq!(ctx.caret_column, 0);
            let ctx = ErrorContext::from_source("\u{FEFF}", position, LF);
            assert_eq!(ctx.format_with_caret("bad"), "bad\n1:1 \n    ^ here");
        }

        // A content U+FEFF later on line 1 is echoed: only the byte-0 mark is metadata.
        let src = "\u{FEFF}a\u{FEFF}b = ;";
        let ctx = ErrorContext::from_source(src, src.find(';').expect("semi"), LF);
        assert_eq!(&*ctx.source_line, "a\u{FEFF}b = ;");
        assert_eq!(ctx.caret_column, 6);
        // ...and a U+FEFF that is not at byte 0 is never a mark.
        let src = " \u{FEFF}a = ;";
        let ctx = ErrorContext::from_source(src, src.find(';').expect("semi"), LF);
        assert_eq!(&*ctx.source_line, " \u{FEFF}a = ;");

        // A line-2 error is untouched.
        let src = "\u{FEFF}a;\nb = ;";
        for coordinates in [ECMA, LF] {
            let ctx = ErrorContext::from_source(src, src.rfind(';').expect("semi"), coordinates);
            assert_eq!(&*ctx.source_line, "b = ;");
            assert_eq!(ctx.caret_column, 4);
        }
    }

    #[test]
    fn test_error_context_at_eof_no_newline() {
        // Position at EOF, source doesn't end with newline
        let ctx = ErrorContext::from_source("hello", 5, ECMA);
        assert_eq!(&*ctx.source_line, "hello");
        assert_eq!(ctx.caret_column, 5);
        assert_eq!(ctx.point, point(5, 1, 5));
    }

    #[test]
    fn test_error_context_at_eof_with_newline() {
        // Position at EOF, source ends with newline
        let ctx = ErrorContext::from_source("hello\n", 6, ECMA);
        assert_eq!(&*ctx.source_line, ""); // Empty line after newline
        assert_eq!(ctx.caret_column, 0);
        assert_eq!(ctx.point, point(6, 2, 0));
    }

    #[test]
    fn test_error_context_middle_of_line() {
        let ctx = ErrorContext::from_source("abc\ndef\nghi", 5, ECMA); // 'e' in "def"
        assert_eq!(&*ctx.source_line, "def");
        assert_eq!(ctx.caret_column, 1);
        assert_eq!(ctx.point, point(5, 2, 1));
    }

    #[test]
    fn test_error_context_start_of_file() {
        let ctx = ErrorContext::from_source("hello", 0, ECMA);
        assert_eq!(&*ctx.source_line, "hello");
        assert_eq!(ctx.caret_column, 0);
        assert_eq!(ctx.point, point(0, 1, 0));
    }

    #[test]
    fn test_error_context_position_inside_multibyte_char() {
        // A byte offset landing *inside* a multibyte char must not panic — it's
        // floored to the char boundary. `名` is 3 bytes (starts at byte 4).
        let source = "abc 名 def";
        for pos in 4..=6 {
            let ctx = ErrorContext::from_source(source, pos, ECMA);
            assert_eq!(&*ctx.source_line, source);
            // Floored to the char boundary at byte 4 (the start of `名`) — which is
            // character 4 as well, everything before it being ASCII.
            assert_eq!(ctx.caret_column, 4);
            assert_eq!(ctx.point, point(4, 1, 4));
        }
        // A boundary just past the multibyte char is kept as-is: byte 7, character 5.
        let ctx = ErrorContext::from_source(source, 7, ECMA);
        assert_eq!(ctx.caret_column, 5);
        assert_eq!(ctx.point, point(5, 1, 5));
    }

    /// An empty source is one empty line, and its one position is the start of it.
    #[test]
    fn test_error_context_empty_source() {
        let ctx = ErrorContext::from_source("", 0, LF);
        assert_eq!(&*ctx.source_line, "");
        assert_eq!(ctx.point, point(0, 1, 0));
    }

    /// A position past the end — a bug upstream (a double `shift_position`) — clamps to
    /// the end rather than dropping the caret.
    #[test]
    fn test_error_context_position_out_of_bounds() {
        let ctx = ErrorContext::from_source("hello", 10, ECMA);
        assert_eq!(&*ctx.source_line, "hello");
        assert_eq!(ctx.caret_column, 5);
        assert_eq!(ctx.point, point(5, 1, 5));
    }
}
