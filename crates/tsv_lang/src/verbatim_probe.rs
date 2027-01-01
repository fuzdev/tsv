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
    use std::cell::Cell;

    thread_local! {
        static REFUSED: Cell<bool> = const { Cell::new(false) };
        static EMITTED: Cell<u64> = const { Cell::new(0) };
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
}

#[cfg(feature = "_internal_verbatim_check")]
pub use imp::{count, emitted, proofs, set_proofs};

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
