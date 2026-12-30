//! [`Formatter`]: [`format()`](crate::format) and [`format_with`](crate::format_with)
//! over a doc arena and stores kept warm across calls.

use crate::__private::Reading;
use crate::ast::WarmStores;
use crate::{FormatOptions, Result, format_in};
use tsv_lang::doc::arena::DocArena;

/// Formats many TypeScript sources on one thread, reusing its allocations from one
/// source to the next.
///
/// [`format()`](crate::format) borrows the thread's parked doc arena and AST stores, keeping
/// each for the next call only while it holds at most 1 MiB ([Memory](crate#memory)). A
/// `Formatter` owns both and rewinds them instead, keeping all the capacity they have grown,
/// so after the first few sources the work allocates almost nothing new — the shape of a
/// driver that formats a directory, or an editor that formats on every save. The output is
/// exactly [`format()`](crate::format)'s (and [`format_with`](crate::format_with)'s)
/// for the same source.
///
/// **The doc arena rewinds at the start of every call**, so nothing one call leaves behind
/// reaches the next — including a call that never returned because it panicked and the
/// panic was caught: the next call starts from a clean doc arena all the same, and from new
/// stores, the old ones having been out of the `Formatter` while the call ran. The stores
/// are parked rewound as each call returns, keeping their capacity.
///
/// Catching that panic takes [`std::panic::AssertUnwindSafe`] around the call — a closure
/// borrowing the `Formatter` mutably is not [`UnwindSafe`](std::panic::UnwindSafe) — and the
/// rewind is what makes the assertion sound.
///
/// **Nothing is trimmed**: the capacity the largest source so far grew stays with the
/// `Formatter` for as long as it lives — that reuse is the point. Drop it to give the memory
/// back (after an outsized source, say) and start a new one; the output is the same either
/// way.
///
/// A `Formatter` is [`Send`], so it can move to (or be created on) a worker thread, but
/// not [`Sync`]: give each thread its own.
///
/// ```
/// # fn main() -> tsv_ts::Result<()> {
/// use tsv_ts::{FormatOptions, Formatter, Goal};
///
/// let mut formatter = Formatter::new();
/// for source in ["const x=42;", "let y = [1,2]"] {
///     let formatted = formatter.format(source)?;
///     assert_eq!(formatted, tsv_ts::format(source)?);
/// }
/// let module = FormatOptions::new().goal(Goal::Module);
/// assert!(formatter.format_with("with (a) b;", module).is_err());
/// assert_eq!(formatter.format("with (a) b;")?, "with (a) b;\n");
/// # Ok(())
/// # }
/// ```
pub struct Formatter {
    doc: DocArena,
    /// The AST stores between calls: out of the slot while one runs, so a caught panic leaves
    /// nothing half-used to carry into the next.
    stores: WarmStores,
}

impl Formatter {
    /// A `Formatter` with an empty doc arena and no stores; they grow to the sources it is
    /// given.
    #[must_use]
    pub fn new() -> Self {
        Self {
            doc: DocArena::new(),
            stores: WarmStores::default(),
        }
    }

    /// [`format()`](crate::format) on this formatter's doc arena and stores: no source type
    /// named, so `Module`, retried at `Script` only if that fails ([Goals](crate#goals)).
    ///
    /// # Errors
    ///
    /// A parse error under both goals (the one [Goals](crate#goals) picks).
    pub fn format(&mut self, source: &str) -> Result<String> {
        self.format_as(source, Reading::default())
    }

    /// [`format_with`](crate::format_with) on this formatter's doc arena and stores: at the
    /// options' goal, exact, or the fallback when none is named.
    ///
    /// # Errors
    ///
    /// As [`format_with`](crate::format_with).
    pub fn format_with(&mut self, source: &str, options: FormatOptions) -> Result<String> {
        self.format_as(source, options.reading)
    }

    fn format_as(&mut self, source: &str, reading: Reading) -> Result<String> {
        // The rewind is the contract, and it sits ahead of the work: a caller that caught
        // a panic out of the previous call left this arena mid-document. Its rewind frees
        // nothing (its buffers keep their capacity), so it waits for the next call rather
        // than following this one.
        self.doc.reset();
        let doc = &self.doc;
        self.stores
            .with(|stores| format_in(source, reading, stores, |_| doc))
    }
}

impl Default for Formatter {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for Formatter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Formatter").finish_non_exhaustive()
    }
}

// A driver hands a formatter to each worker thread; pin that it can move to one, so a field
// added later cannot take that away unnoticed.
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<Formatter>();
};

#[cfg(test)]
mod tests {
    use super::Formatter;
    use crate::__private::Dialect;
    use crate::{FormatOptions, Goal, format, format_with};

    /// A reused formatter answers every call as the one-shot functions do, across a failed
    /// parse, a goal or dialect change and a document much larger than the one before it.
    #[test]
    fn a_reused_formatter_matches_the_one_shot_functions() {
        let large = "const a = [1, 2, 3];\n".repeat(2_000);
        let sources = [
            "const x=42;",
            "const = ;",
            large.as_str(),
            "with (a) b;",
            "f(a < (x | y), c > (d));",
            "let y\r\n= 1",
            "",
        ];
        let mut formatter = Formatter::default();
        for source in sources {
            let reused = formatter.format(source).map_err(|e| format!("{e:#}"));
            let fresh = format(source).map_err(|e| format!("{e:#}"));
            assert_eq!(reused, fresh, "{source:?}");
            for options in [
                FormatOptions::new().goal(Goal::Module),
                FormatOptions::new().goal(Goal::Script),
                FormatOptions::new().dialect(Dialect::Js),
            ] {
                let reused = formatter
                    .format_with(source, options)
                    .map_err(|e| format!("{e:#}"));
                let fresh = format_with(source, options).map_err(|e| format!("{e:#}"));
                assert_eq!(reused, fresh, "{source:?} under {options:?}");
            }
        }
    }
}
