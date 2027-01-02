//! Opt-in switch and counter for `tsv_debug verbatim_audit` (`_internal_verbatim_check` feature,
//! off by default).
//!
//! A format's TypeScript parse proves, token by token, that a one-line statement prints as its
//! own source, and the printer then emits the slice and builds no doc (`tsv_ts`'s
//! `parser/verbatim.rs`). A wrong proof is wrong output with nothing to notice it, so the audit
//! formats each input twice, with the proofs and without them (`set_proofs`), and compares.
//! `emitted` says how many statements the first of the two printed from a proof: a run that
//! counts none has compared a path with itself.
//!
//! Both are per thread. **With the feature off [`proofs`] is a constant and [`count`] is
//! empty**, so no shipped build carries the switch.

#[cfg(feature = "_internal_verbatim_check")]
mod imp {
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;

    thread_local! {
        static REFUSED: Cell<bool> = const { Cell::new(false) };
        static EMITTED: Cell<u64> = const { Cell::new(0) };
        static INDENTS: RefCell<Option<BTreeMap<u32, u32>>> = const { RefCell::new(None) };
    }

    // `try_with`: a format run from a thread-local destructor, which the free functions
    // support, may find these destroyed

    /// Whether a format on this thread proves statements verbatim.
    pub fn proofs() -> bool {
        !REFUSED.try_with(Cell::get).unwrap_or(false)
    }

    /// Turn the proofs on or off for this thread's formats.
    pub fn set_proofs(on: bool) {
        let _ = REFUSED.try_with(|refused| refused.set(!on));
    }

    /// A statement was printed from its proof.
    pub fn count() {
        let _ = EMITTED.try_with(|emitted| emitted.set(emitted.get() + 1));
    }

    /// How many statements this thread has printed from a proof.
    pub fn emitted() -> u64 {
        EMITTED.try_with(Cell::get).unwrap_or(0)
    }

    /// The statement at `start` is taken to print at most `columns` in.
    pub fn note_indent(start: u32, columns: u32) {
        let _ = INDENTS.try_with(|indents| {
            if let Some(indents) = indents.borrow_mut().as_mut() {
                indents.insert(start, columns);
            }
        });
    }

    /// No statement in `[from, to)` is taken to print as its own source.
    pub fn forget_indents(from: u32, to: u32) {
        let _ = INDENTS.try_with(|indents| {
            if let Some(indents) = indents.borrow_mut().as_mut() {
                for (_, columns) in indents.range_mut(from..to) {
                    *columns = u32::MAX;
                }
            }
        });
    }

    /// What `run` takes each statement's indent to be at most, by the statement's start.
    pub fn indents(run: impl FnOnce()) -> BTreeMap<u32, u32> {
        INDENTS.with(|indents| *indents.borrow_mut() = Some(BTreeMap::new()));
        run();
        INDENTS
            .with(|indents| indents.borrow_mut().take())
            .unwrap_or_default()
    }
}

#[cfg(feature = "_internal_verbatim_check")]
pub use imp::{count, emitted, forget_indents, indents, note_indent, proofs, set_proofs};

/// Whether a format's parse proves statements verbatim: always, outside the audit.
#[cfg(not(feature = "_internal_verbatim_check"))]
#[inline]
pub const fn proofs() -> bool {
    true
}

/// A statement was printed from its proof.
#[cfg(not(feature = "_internal_verbatim_check"))]
#[inline]
pub const fn count() {}

/// The statement at `start` is taken to print at most `columns` in.
#[cfg(not(feature = "_internal_verbatim_check"))]
#[inline]
pub const fn note_indent(_start: u32, _columns: u32) {}

/// No statement in `[from, to)` is taken to print as its own source.
#[cfg(not(feature = "_internal_verbatim_check"))]
#[inline]
pub const fn forget_indents(_from: u32, _to: u32) {}
