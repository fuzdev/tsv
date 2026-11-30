//! The worker pool behind `format`'s two path-mode routes: how wide it is by default
//! ([`default_jobs`]), how it comes up and goes down ([`spawn_pool`] / [`join_pool`]),
//! the queue of files and directories a walk and the pool share ([`WorkQueue`]), the
//! claim loop every worker runs ([`drain`]) and the read-out that puts each claimed
//! outcome back at its index ([`slot_outcomes`]). Nothing here knows what a file's
//! outcome *is* — that stays with the command (`commands/format.rs`, whose
//! `WorkerFormatters` is the work a claim hands to `drain`) — so the pool reads as one
//! mechanism beside the stack sizing it shares with `main` (`cli/stack.rs`).

use crate::cli::stack::sized_thread;
use crate::err_line;
use std::fs;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

/// Worker count when `--jobs` is not given.
///
/// **Not `available_parallelism()`** — that counts *logical* CPUs, and this
/// workload does not scale onto SMT siblings: the per-file work is memory-bound, so a
/// sibling thread adds far less than a core.
///
/// `min(logical, ceil(1.5 × physical))` is the width with the lowest worst-case
/// regret over the machine shapes measured (SMT siblings masked off with `taskset`). Note
/// what it does *not* do: on a machine without SMT it returns
/// `available_parallelism()` unchanged, and so does any platform where the sibling
/// count is unreadable — the cap can only lower the worker count, never raise it,
/// so the fallback everywhere else is exactly today's behavior.
pub(crate) fn default_jobs() -> usize {
    let logical = thread::available_parallelism().map_or(1, NonZeroUsize::get);
    // One read, not one per CPU: SMT width is uniform on every machine that has it
    // (a heterogeneous core layout — big.LITTLE — has no SMT at all, so this reads
    // 1 and the cap is inert). Walking every `cpuN` instead would put hundreds of
    // file reads in front of a run that can finish in ten milliseconds.
    let siblings = fs::read_to_string("/sys/devices/system/cpu/cpu0/topology/thread_siblings_list")
        .map_or(1, |list| cpu_list_len(&list));
    let physical = (logical / siblings.max(1)).max(1);
    logical.min((physical * 3).div_ceil(2))
}

/// Length of a Linux CPU-list string (`"0-1"`, `"0,6"`, `"0-3,8-11"`, `"0"`).
/// Any malformed field yields 0 so a surprise format degrades to "no SMT" rather
/// than to a bogus width.
fn cpu_list_len(list: &str) -> usize {
    list.trim()
        .split(',')
        .map(|part| match part.split_once('-') {
            Some((lo, hi)) => match (lo.trim().parse::<usize>(), hi.trim().parse::<usize>()) {
                (Ok(lo), Ok(hi)) if hi >= lo => hi - lo + 1,
                _ => 0,
            },
            None => usize::from(part.trim().parse::<usize>().is_ok()),
        })
        .sum()
}

/// Bring up at most `jobs` format workers in `scope`, returning however many the
/// OS actually gave.
///
/// [`sized_thread`] is the same constructor `main` runs the whole subcommand through
/// (see `cli::stack`): the pool is one more thread tsv dispatches language work on,
/// not a route with a ceiling of its own.
///
/// **A refused thread narrows the pool; it never fails the run.** `--jobs` is a
/// user-supplied number, so the OS refusing the *n*th thread is an ordinary outcome
/// of an ordinary argument — and `Builder::spawn_scoped`'s `Err` must not reach an
/// `expect` here, which would make this the one `format` argument that answers with a
/// panic where every other bad one exits 2 with a message. On the streamed path it
/// is worse than a crash: the panic would unwind past the walk the workers are waiting on,
/// and `thread::scope` joins the pool *before* it resumes a panic.
///
/// Narrowing is safe because the work is *claimed*, not partitioned: however few
/// workers exist drain the whole list between them. It is the answer the JS CLI
/// already gives for the same situation (`crates/tsv_wasm/npm/cli.js`), warning text
/// included, and the caller's own thread is the floor under it — [`join_pool`] runs
/// the same drain there when the pool comes up empty, so "no thread was available"
/// costs parallelism rather than the run.
pub(crate) fn spawn_pool<'scope, F, T>(
    scope: &'scope thread::Scope<'scope, '_>,
    jobs: usize,
    worker: F,
) -> Vec<thread::ScopedJoinHandle<'scope, T>>
where
    F: FnOnce() -> T + Send + Copy + 'scope,
    T: Send + 'scope,
{
    // Deliberately not `with_capacity(jobs)`: `jobs` is whatever the user typed, and
    // reserving for `--jobs 18446744073709551615` aborts on the allocation failure —
    // the same "an argument reaches a fatal" shape one layer down.
    let mut handles = Vec::new();
    for _ in 0..jobs {
        match sized_thread("tsv-format").spawn_scoped(scope, worker) {
            Ok(handle) => handles.push(handle),
            Err(e) => {
                // Same two sentences the JS CLI prints, deliberately word for word:
                // one situation should not read as two different failures depending
                // on which `tsv` the caller invoked.
                if handles.is_empty() {
                    err_line!(
                        "warning: could not start format workers ({e}); formatting on one thread"
                    );
                } else {
                    err_line!(
                        "warning: only {} of {jobs} format workers started",
                        handles.len()
                    );
                }
                break;
            }
        }
    }
    handles
}

/// Every outcome the pool produced, in no particular order — and when [`spawn_pool`]
/// came up empty, `fallback`'s: the calling thread runs the same drain the workers
/// would have, so a refused pool costs parallelism rather than the run (or, worse, a
/// run that formats nothing and reads every unclaimed file out as a panic from a
/// worker that never existed). The one join for both discovery paths, so the fallback
/// cannot drift between them; a worker that died outside `catch_unwind` contributes
/// nothing, and its files read out as `WORKER_PANICKED` at the caller ([`slot_outcomes`]).
pub(crate) fn join_pool<T>(
    handles: Vec<thread::ScopedJoinHandle<'_, Vec<T>>>,
    fallback: impl FnOnce() -> Vec<T>,
) -> Vec<T> {
    let mut outcomes = if handles.is_empty() {
        fallback()
    } else {
        Vec::new()
    };
    for handle in handles {
        if let Ok(mut claimed) = handle.join() {
            outcomes.append(&mut claimed);
        }
    }
    outcomes
}

/// What a thread takes from a [`WorkQueue`].
pub(crate) enum Claim<D> {
    /// A file and its index in the queue.
    File(usize, PathBuf),
    /// A directory to walk, which the walk is not over until [`WorkQueue::finish`] answers.
    Dir(D),
}

/// A found file's place in the report, in the order the fields read.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ReportKey {
    /// The path's sort key, which two spellings of one path share.
    pub(crate) path: Vec<u8>,
    /// Which argument led to it — what orders those two, so the answer is the same however
    /// the walk's threads ran.
    pub(crate) arg: u32,
    /// Its index in the queue, which [`WorkQueue::push_files`] sets.
    pub(crate) index: u32,
}

/// The files a walk has found and the directories (`D`) it has yet to look in, shared by
/// the threads walking and the pool formatting.
///
/// Paths arrive in whatever order the directories are walked and are claimed by index, so
/// the reporting order is recovered by sorting afterwards rather than by the order work is
/// handed out — `format` promises sorted-path *output*, not sorted-path execution.
pub(crate) struct WorkQueue<D> {
    state: Mutex<QueueState<D>>,
    /// Signaled for a thread that takes either kind of work ([`WorkQueue::claim`]).
    work: Condvar,
    /// Signaled for a thread that takes directories alone ([`WorkQueue::claim_dir`]) — its
    /// own, so that a file's wakeup never goes to a thread that cannot take it.
    dir: Condvar,
}

struct QueueState<D> {
    /// Discovered paths in the order they were found. A worker claiming index `i` takes the
    /// `PathBuf` out of its slot and hands it back with the outcome, so the path
    /// is never copied and the lock is held for a pointer swap.
    files: Vec<PathBuf>,
    /// Index of the next unclaimed path.
    next_file: usize,
    /// The place of every path found in the report, until [`WorkQueue::take_keys`].
    keys: Vec<ReportKey>,
    /// Directories nobody is walking yet; the last is the next claimed, so the walk stays
    /// depth-first and the list holds siblings of what is being walked, not a whole level.
    dirs: Vec<D>,
    /// Units of the walk begun and not finished. The walk is over once there are none and
    /// no directory is left.
    open: usize,
    /// Threads parked on `work` and on `dir`. Lets a signal be skipped entirely while
    /// nobody is parked, which is the steady state on any real tree.
    waiting: usize,
    waiting_for_dir: usize,
}

impl<D> QueueState<D> {
    fn walk_over(&self) -> bool {
        self.open == 0 && self.dirs.is_empty()
    }

    fn claim_dir(&mut self) -> Option<D> {
        let dir = self.dirs.pop()?;
        self.open += 1;
        Some(dir)
    }
}

impl<D> WorkQueue<D> {
    /// An empty queue with one unit of work open — the arguments' — so the walk is not over
    /// before they are in it.
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new(QueueState {
                files: Vec::new(),
                next_file: 0,
                keys: Vec::new(),
                dirs: Vec::new(),
                open: 1,
                waiting: 0,
                waiting_for_dir: 0,
            }),
            work: Condvar::new(),
            dir: Condvar::new(),
        }
    }

    /// Poisoning can only come from a panic while the lock is held, and nothing
    /// under it can panic (the format and walk work happens outside it) — so recovering
    /// the guard is strictly better than turning a worker's death into every
    /// other worker's death.
    fn lock(&self) -> MutexGuard<'_, QueueState<D>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queue `files` with their report `keys` in the same order, emptying both.
    pub(crate) fn push_files(&self, files: &mut Vec<PathBuf>, keys: &mut Vec<ReportKey>) {
        let added = files.len();
        let waiting = {
            let mut state = self.lock();
            let start = state.files.len();
            // the index is a `u32` to keep the key small; past 2³² files it would alias
            debug_assert!(
                u32::try_from(start + added).is_ok(),
                "more discovered files than a u32 index can address"
            );
            for (key, index) in keys.iter_mut().zip(start as u32..) {
                key.index = index;
            }
            state.keys.append(keys);
            state.files.append(files);
            state.waiting
        };
        // Wake exactly as many workers as there is new work for. A `notify_all`
        // here is correct, and is fine while the pool is saturated (it then finds
        // nobody parked), but every batch that does find the pool parked would pay N
        // wakeups to hand out `added` files and N−added of them park again having done
        // nothing. Under-waking is safe: a worker that misses a batch is by definition
        // busy and comes back to the queue when it finishes, and the end of the walk
        // wakes everyone unconditionally.
        for _ in 0..waiting.min(added) {
            self.work.notify_one();
        }
    }

    /// End one unit of the walk, queueing the directories it leads to — the first of `dirs`
    /// the next claimed, so one thread alone walks in listing order.
    pub(crate) fn finish(&self, dirs: &mut Vec<D>) {
        let (over, spare, waiting, waiting_for_dir) = {
            let mut state = self.lock();
            // The thread finishing this unit comes back for one of them itself — unless it
            // is unwinding, or a file is ready, which a format worker takes instead (and may
            // die on). Counting on a thread that does not come would leave a directory
            // nobody is awake to walk.
            let returns = !thread::panicking() && state.next_file == state.files.len();
            let spare = dirs.len().saturating_sub(usize::from(returns));
            state.dirs.extend(dirs.drain(..).rev());
            state.open -= 1;
            (
                state.walk_over(),
                spare,
                state.waiting,
                state.waiting_for_dir,
            )
        };
        if over {
            self.work.notify_all();
            self.dir.notify_all();
            return;
        }
        let walkers = waiting_for_dir.min(spare);
        for _ in 0..walkers {
            self.dir.notify_one();
        }
        for _ in 0..waiting.min(spare - walkers) {
            self.work.notify_one();
        }
    }

    /// The next file, else the next directory, blocking while the walk may still find
    /// either. `None` once it is over and every file is claimed.
    pub(crate) fn claim(&self) -> Option<Claim<D>> {
        let mut state = self.lock();
        loop {
            if state.next_file < state.files.len() {
                let i = state.next_file;
                state.next_file += 1;
                return Some(Claim::File(i, std::mem::take(&mut state.files[i])));
            }
            if let Some(dir) = state.claim_dir() {
                return Some(Claim::Dir(dir));
            }
            if state.walk_over() {
                return None;
            }
            state.waiting += 1;
            state = self
                .work
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
            state.waiting -= 1;
        }
    }

    /// The next directory, blocking while one being walked may lead to more. `None` once
    /// the walk is over.
    pub(crate) fn claim_dir(&self) -> Option<D> {
        let mut state = self.lock();
        loop {
            if let Some(dir) = state.claim_dir() {
                return Some(dir);
            }
            if state.walk_over() {
                return None;
            }
            state.waiting_for_dir += 1;
            state = self.dir.wait(state).unwrap_or_else(PoisonError::into_inner);
            state.waiting_for_dir -= 1;
        }
    }

    /// Whether exactly these many threads are parked for work and for a directory.
    #[cfg(test)]
    pub(crate) fn all_parked(&self, for_work: usize, for_dir: usize) -> bool {
        let state = self.lock();
        (state.waiting, state.waiting_for_dir) == (for_work, for_dir)
    }

    /// Whether a directory is waiting to be walked.
    pub(crate) fn has_dirs(&self) -> bool {
        !self.lock().dirs.is_empty()
    }

    /// The report key of every file queued so far, unordered.
    pub(crate) fn take_keys(&self) -> Vec<ReportKey> {
        std::mem::take(&mut self.lock().keys)
    }

    /// Every file, by index, of a queue nobody claimed one from.
    pub(crate) fn into_files(self) -> Vec<PathBuf> {
        self.state
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner)
            .files
    }
}

/// One worker's whole life, on either discovery path: `claim` the next item — a streamed
/// path taken out of the [`WorkQueue`], or the next index of a collected list — hand it
/// to `work`, keep the outcome against the index it was claimed at; stop when `claim` has
/// nothing left. The one loop behind both pools, so the two ways files reach them cannot
/// drift on what happens to a file once claimed — and the loop the calling thread runs
/// itself when the pool comes up empty ([`join_pool`]).
pub(crate) fn drain<P, T>(
    mut claim: impl FnMut() -> Option<(usize, P)>,
    mut work: impl FnMut(&P) -> T,
) -> Vec<(usize, P, T)> {
    let mut outcomes = Vec::new();
    while let Some((i, item)) = claim() {
        let outcome = work(&item);
        outcomes.push((i, item, outcome));
    }
    outcomes
}

/// Every claimed outcome placed at the index it was claimed for, in a `len`-long list —
/// `None` where no worker ever filled a slot, which the caller names
/// (`WORKER_PANICKED` in `commands/format.rs`). The one read-out for both routes: the
/// streamed one slots by queue index and then reads the slots out in sort-key order, the
/// collected one slots by list index, and neither spells the fill on its own.
pub(crate) fn slot_outcomes<T>(
    len: usize,
    claimed: impl IntoIterator<Item = (usize, T)>,
) -> Vec<Option<T>> {
    let mut slots: Vec<Option<T>> = Vec::with_capacity(len);
    slots.resize_with(len, || None);
    for (i, outcome) in claimed {
        slots[i] = Some(outcome);
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::{cpu_list_len, default_jobs};

    #[test]
    fn cpu_list_len_counts_ranges_and_singletons() {
        assert_eq!(cpu_list_len("0"), 1); // no SMT
        assert_eq!(cpu_list_len("0-1"), 2); // the common SMT pair
        assert_eq!(cpu_list_len("0,6"), 2); // siblings numbered apart
        assert_eq!(cpu_list_len("0-3,8-11"), 8); // 4-way SMT, split numbering
        assert_eq!(cpu_list_len(" 0-1 \n"), 2); // sysfs writes a trailing newline
    }

    /// A shape this doesn't understand must read as "no SMT", which makes the cap
    /// inert and leaves `available_parallelism()` in charge — never a bogus width.
    #[test]
    fn cpu_list_len_degrades_to_zero_on_junk() {
        assert_eq!(cpu_list_len(""), 0);
        assert_eq!(cpu_list_len("garbage"), 0);
        assert_eq!(cpu_list_len("3-1"), 0); // reversed range
        assert_eq!(cpu_list_len("0-"), 0);
    }

    /// The cap can only ever lower the worker count, on any machine.
    #[test]
    fn default_jobs_never_exceeds_available_parallelism() {
        let logical = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
        let jobs = default_jobs();
        assert!(
            jobs >= 1 && jobs <= logical,
            "jobs={jobs} logical={logical}"
        );
    }
}
