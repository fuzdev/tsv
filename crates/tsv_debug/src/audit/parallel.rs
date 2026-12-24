//! The stride-chunked worker-pool driver the injection audits and the pristine sweep run their
//! per-file loop under.
//!
//! `gap_audit`, `blank_audit` and `ignore_audit` each walk the fixture corpus on a small thread
//! pool, folding a per-worker tally into one after the join. The loop was byte-identical between
//! them (job-count resolution, stride chunking, join-and-merge) — extracted here so there is one
//! copy, and one home for the panic-safety and thread-sizing contracts below. The
//! [`sweep`](crate::audit::sweep) consumers reach the same pool through that loop rather than
//! calling [`run_pool`] themselves, so there is one answer to "how does a pooled audit walk a
//! corpus" and not two.
//!
//! [`run_pool`] itself is feature-free — four of its consumers drive no instrumentation seam and
//! exist in a default build. Only [`ArmedRun`], which arms `tsv_lang::comment_ledger`, carries
//! the `_internal_comment_check` gate.

use std::num::NonZero;
use std::path::{Path, PathBuf};

use tsv_cli::cli::stack::{clamp_worker_count, sized_thread};

#[cfg(feature = "_internal_comment_check")]
use crate::audit::panic_hook::SuppressedPanicHook;
use crate::cli::CliError;

/// The process-global arming bracket every injection audit wraps around its [`run_pool`]
/// call: the print-once comment ledger armed (the per-thread ledgers are thread-local, so
/// arming once covers every worker), optionally the swallow check (`gap_audit` — armed on
/// the SAME format the ledger rides, no extra format), and the default panic hook
/// suppressed (the audits provoke panics on purpose — a formatter crash IS a finding — so
/// the hook's per-panic output is noise).
///
/// RAII: `Drop` restores the hook and disarms the flags — including on the early-return
/// error path out of [`run_pool`], which the hand-rolled bracket this replaces leaked on
/// (documented as immaterial since nothing formats after a failed run, but structural
/// correctness is free here). Callers `drop(armed)` explicitly at the point the audit
/// stops formatting (gap's verify pass formats, so its window is wider), keeping each
/// audit's disarm point deliberate rather than wherever scope happens to end.
///
/// Gated where [`run_pool`] is not: it arms `tsv_lang::comment_ledger`, which only a
/// `_internal_comment_check` build has. The pristine sweep's own consumers that drain a sink
/// (`swallow_audit`, `comment_audit`) arm theirs directly and take the hook suppression from
/// [`sweep`](crate::audit::sweep), which installs the same [`SuppressedPanicHook`].
#[cfg(feature = "_internal_comment_check")]
pub(crate) struct ArmedRun {
    /// The hook suppression itself, restored by its own `Drop` — shared with
    /// the pristine sweep so there is one definition of "how a corpus walk
    /// silences the per-panic backtrace" rather than two that can drift.
    _hook: SuppressedPanicHook,
    swallow: bool,
}

#[cfg(feature = "_internal_comment_check")]
impl ArmedRun {
    pub(crate) fn arm(swallow: bool) -> Self {
        tsv_lang::comment_ledger::set_comment_check(true);
        if swallow {
            tsv_lang::doc::swallow::set_swallow_check(true);
        }
        Self {
            _hook: SuppressedPanicHook::install(),
            swallow,
        }
    }
}

#[cfg(feature = "_internal_comment_check")]
impl Drop for ArmedRun {
    fn drop(&mut self) {
        tsv_lang::comment_ledger::set_comment_check(false);
        if self.swallow {
            tsv_lang::doc::swallow::set_swallow_check(false);
        }
    }
}

/// Run `per_file` over `files` on a stride-chunked worker pool and return the merged tally.
///
/// `jobs_hint` is the `--jobs N` flag (`None` / `Some(0)` → `available_parallelism`, held to
/// `tsv_cli::cli::stack::clamp_worker_count` — the same ceiling `tsv format --jobs` takes, shared
/// so the two flags cannot drift — and capped at the file count). Every worker runs on the stated
/// [`tsv_lang::STACK_SIZE`] reservation rather than Rust's 2 MiB default: these sweeps
/// drive the same recursive descent the CLI does, and a stack overflow is uncatchable, so a
/// narrower pool thread would abort the whole audit on input `tsv format` handles. Chunking is by
/// **stride**, not contiguous block: fixture sizes cluster by
/// directory and the per-file work is quadratic in file size, so blocks would strand every large
/// file on one worker. Each file is visited by exactly one worker and `merge` must be
/// order-independent (workers finish in arbitrary order), so the merged result is
/// `--jobs`-invariant — the property the audits' snapshots depend on.
///
/// A worker that panics **outside** `per_file`'s own `catch_unwind` (a parse / format / enumerate
/// step the per-injection catches don't cover) is a HARD FAILURE, not a warning: its tally is
/// lost, and a lost tally can silently flip the ratchet verdict — a dropped `new` shape reads as a
/// false pass, a dropped sole instance of a pinned shape as a false stale. A gate that can
/// silently mis-verdict is worse than a loud abort, so this returns [`CliError::Failed`]. (On that
/// path the caller's [`ArmedRun`] still restores the panic hook and disarms the ledger when it
/// drops.)
pub(crate) fn run_pool<T: Default + Send>(
    files: &[PathBuf],
    jobs_hint: Option<usize>,
    per_file: impl Fn(&Path, &mut T) + Sync,
    merge: impl Fn(&mut T, T),
) -> Result<T, CliError> {
    let jobs = clamp_worker_count(
        jobs_hint
            .filter(|j| *j > 0)
            .or_else(|| std::thread::available_parallelism().ok().map(NonZero::get))
            .unwrap_or(1),
    )
    .min(files.len());

    let per_file = &per_file;
    let mut total = T::default();
    let mut panicked = false;
    std::thread::scope(|scope| {
        // The stride is keyed on `jobs`, so every index in `0..jobs` must be walked by
        // exactly one runner. That is why a refused thread cannot narrow the pool the
        // way `tsv format`'s does: its files are covered by nobody, and a silently
        // dropped stride is the lost tally this function already refuses to tolerate.
        // This thread takes the refused strides instead — slower, still complete.
        let run_stride = |worker: usize| {
            let mut tally = T::default();
            for path in files.iter().skip(worker).step_by(jobs) {
                per_file(path, &mut tally);
            }
            tally
        };
        let mut handles = Vec::with_capacity(jobs);
        let mut refused = Vec::new();
        for worker in 0..jobs {
            // `sized_thread`, not `scope.spawn`: the audits drive the same recursive
            // descent over whole corpora that the CLI does, and an overflow is
            // uncatchable — on Rust's default 2 MiB it would kill the sweep on input
            // `tsv format` handles. `Scope::spawn` also *panics* when the OS refuses a
            // thread, which is what makes this the `Builder` form.
            match sized_thread("tsv-audit").spawn_scoped(scope, move || run_stride(worker)) {
                Ok(handle) => handles.push(handle),
                Err(_) => refused.push(worker),
            }
        }
        if !refused.is_empty() {
            eprintln!(
                "warning: only {} of {jobs} audit workers started; {} stride(s) run on this thread",
                handles.len(),
                refused.len()
            );
            for worker in refused {
                merge(&mut total, run_stride(worker));
            }
        }
        for h in handles {
            match h.join() {
                Ok(t) => merge(&mut total, t),
                Err(_) => {
                    eprintln!(
                        "error: a worker thread panicked outside the audit's per-injection catch \
                         — its tally is lost, so the gate verdict would be unsound. Failing the \
                         run."
                    );
                    panicked = true;
                }
            }
        }
    });
    if panicked {
        return Err(CliError::Failed);
    }
    Ok(total)
}
