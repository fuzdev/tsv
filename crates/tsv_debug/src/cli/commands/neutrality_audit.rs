//! Layout-neutrality audit — the ownership-blind-gate probe.
//!
//! ## Why this exists
//!
//! `Comment::owned_by_node` takes a comment out of the positional model: the node
//! its token begins prints it. **Ownership must be invisible to layout** — an
//! owned comment occupies exactly the page space a same-width ordinary comment
//! does. A layout gate that instead *skips* owned comments (asks the *to-emit*
//! question where it should ask *on-page*) goes blind: it lays an owned comment
//! out differently, and the comment silently changes the layout it should have
//! forced (a call that should expand hugs, a value that should hang stays inline).
//! A whole class of layout bugs is exactly this.
//!
//! This mechanizes the length-matched-control technique that found them by hand:
//! at each glued block-comment position, format the file with the comment made
//! **owned** (annotation-shaped, `/* @__PP__ */`) and made **ordinary** (plain
//! filler, `/* xxxxx */`) at the **same width** — so the only thing that varies is
//! ownership. If the two layouts differ, a gate read ownership → it is blind.
//!
//! ## Pre-change tool, not a standing gate
//!
//! The probe needs an owned/ordinary *contrast* to detect anything. Before the
//! general "own every glued block comment" rule, an annotation is owned and plain
//! filler is not — the contrast exists, and the probe enumerates exactly the gates
//! that rule would newly trip. After it, plain glued comments are owned too, so the
//! contrast vanishes and the probe passes vacuously — it is a development /
//! characterization tool (and a guard to run *before* any future ownership-rule
//! change), report-and-triage, not an `npm run check` gate.
//!
//! TypeScript-family files only; glued block comments concentrate in JSDoc-typed JS.

use argh::FromArgs;
use std::collections::BTreeMap;
use std::path::Path;

use crate::format_source::{format_source, seed_reading};
use tsv_cli::cli::input::SourceReading;

use crate::audit::vacuity::check_graded_nonzero;
use crate::cli::CliError;

use super::profile::{is_input_invalid_fixture, is_ts_family, resolve_seed_files_named};
use super::skip_ascii_whitespace;

/// Audit whether a comment's *ownership* ever changes tsv's layout (a gate reading
/// ownership where it should be blind to it).
///
/// Defaults to `tests/fixtures`; point it at external corpora
/// (`../svelte/packages/svelte/src`, `../prettier/tests/format/{js,typescript}`)
/// for the real yield. TypeScript-family files only.
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "neutrality_audit")]
pub struct NeutralityAuditCommand {
    /// exit 1 if any layout-non-neutral position is found (dev-loop convenience;
    /// this is not an `npm run check` gate — see the module docs)
    #[argh(switch)]
    gate: bool,

    /// print the owned-vs-ordinary output diff for each finding
    #[argh(switch)]
    verbose: bool,

    /// cap the number of files audited (0 = unlimited)
    #[argh(option, default = "0")]
    limit: usize,

    /// emit JSON
    #[argh(switch)]
    json: bool,

    /// file paths / directories (default: tests/fixtures)
    #[argh(positional)]
    paths: Vec<String>,
}

/// A position whose layout depends on the comment's ownership.
struct Finding {
    display: String,
    /// The original comment content (delimiters excluded) at this position.
    content: String,
    /// 1-based line of the comment in the source (for the report).
    line: usize,
    owned_layout: String,
    ordinary_layout: String,
}

impl NeutralityAuditCommand {
    pub(crate) fn run(self) -> Result<(), CliError> {
        // TypeScript-family only; `.svelte`/`.css` (and intentionally-invalid fixture
        // inputs) aren't neutrality subjects. An empty scan must not read as a pass —
        // the report renders its (empty) counts and reports "no ownership-dependent
        // layout" — so resolution fails loud on one.
        let files =
            resolve_seed_files_named(&self.paths, self.limit, "TypeScript-family files", |p| {
                is_ts_family(p) && !is_input_invalid_fixture(p)
            })?;

        let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
        let mut findings: Vec<Finding> = Vec::new();
        // The graded denominator: files the ownership probe actually ran on. `skipped`
        // is everything else, and a run that skipped all of them proves nothing.
        let mut probed = 0usize;
        let mut positions = 0usize;
        for path in &files {
            match audit_file(path) {
                Ok(audited) => {
                    probed += 1;
                    positions += audited.positions;
                    if audited.findings.is_empty() {
                        *counts.entry("clean").or_default() += 1;
                    } else {
                        *counts.entry("non_neutral").or_default() += 1;
                        findings.extend(audited.findings);
                    }
                }
                Err(Skip::Unreadable) => *counts.entry("read_error").or_default() += 1,
                Err(Skip::Unformattable) => *counts.entry("skipped").or_default() += 1,
            }
        }
        findings.sort_by(|a, b| a.display.cmp(&b.display).then(a.line.cmp(&b.line)));

        self.report(files.len(), positions, &counts, &findings)?;
        // The floor UNDER the non-empty resolution: resolution proves files were found,
        // not that any was graded. Every file landing in `skipped` reads exactly like a
        // clean run here — "✓ no ownership-dependent layout", exit 0 — and this audit
        // has no `default_paths` pin above it at any scope.
        check_graded_nonzero(probed, "TypeScript-family files probed")
    }

    fn report(
        &self,
        scanned: usize,
        positions: usize,
        counts: &BTreeMap<&'static str, usize>,
        findings: &[Finding],
    ) -> Result<(), CliError> {
        if self.json {
            let findings_json: Vec<_> = findings
                .iter()
                .map(|f| {
                    serde_json::json!({
                        "path": f.display,
                        "line": f.line,
                        "content": f.content,
                        "owned": f.owned_layout,
                        "ordinary": f.ordinary_layout,
                    })
                })
                .collect();
            let out = serde_json::json!({
                "scanned": scanned,
                "positions": positions,
                "counts": counts,
                "findings": findings_json,
            });
            super::print_json_pretty(&out);
            return self.finish(findings);
        }

        println!("layout-neutrality audit — {scanned} files, {positions} glued positions probed\n");
        for (label, n) in counts {
            println!("  {n:>6}  {label}");
        }
        println!();
        if findings.is_empty() {
            println!("✓ no ownership-dependent layout (every gate is blind to ownership)");
            return self.finish(findings);
        }
        println!(
            "✗ {} ownership-dependent position(s) — a layout gate reads ownership:\n",
            findings.len()
        );
        for f in findings {
            println!("  {}:{}  /*{}*/", f.display, f.line, f.content);
            if self.verbose {
                println!("    --- owned ---\n{}", indent(&f.owned_layout));
                println!("    --- ordinary ---\n{}", indent(&f.ordinary_layout));
            }
        }
        self.finish(findings)
    }

    fn finish(&self, findings: &[Finding]) -> Result<(), CliError> {
        if self.gate && !findings.is_empty() {
            Err(CliError::Failed)
        } else {
            Ok(())
        }
    }
}

/// What a probed file gave.
#[derive(Default)]
struct Audited {
    /// The glued positions whose two variants both formatted, so their layouts were compared.
    positions: usize,
    findings: Vec<Finding>,
}

/// What one position gave.
enum Probe {
    /// A variant does not format, so no layouts were compared.
    Unprobed,
    /// The two layouts are the same.
    Neutral,
    NonNeutral(Finding),
}

/// Why a file was not probed.
enum Skip {
    /// The file could not be read.
    Unreadable,
    /// tsv cannot format the file as authored, so it is out of scope.
    Unformattable,
}

/// Probe every glued block-comment position in one file.
fn audit_file(path: &Path) -> Result<Audited, Skip> {
    let source = std::fs::read_to_string(path).map_err(|_| Skip::Unreadable)?;
    // Format the file as-authored first: if tsv can't, it's out of scope.
    let reading = seed_reading(path);
    if format_source(&source, reading).is_err() {
        return Err(Skip::Unformattable);
    }
    let sites = glued_block_sites(&source, reading);
    let mut audited = Audited::default();
    for site in sites {
        match probe_site(path, &source, &site, reading) {
            Probe::Unprobed => continue,
            Probe::Neutral => {}
            Probe::NonNeutral(finding) => audited.findings.push(finding),
        }
        audited.positions += 1;
    }
    Ok(audited)
}

/// A glued block comment's content byte-range in the source.
struct Site {
    content_start: usize,
    content_end: usize,
    line: usize,
}

/// Every same-line-glued block comment whose content is wide enough to host an
/// annotation (≥6 bytes), keyed by its content byte-range.
fn glued_block_sites(source: &str, reading: SourceReading) -> Vec<Site> {
    // With the format's own retry as a script, so a file it accepts has its sites read.
    let Ok(program) = tsv_ts::__private::parse_or_fallback(source, reading.reading) else {
        return Vec::new();
    };
    let bytes = source.as_bytes();
    let mut sites = Vec::new();
    for c in program.view().comments(program.comments) {
        if !c.is_block {
            continue;
        }
        let end = c.span.end as usize;
        let anchor = skip_ascii_whitespace(bytes, end);
        // Glued to a token on the same line (not another comment / EOF).
        if anchor >= bytes.len() || bytes[anchor] == b'/' || source[end..anchor].contains('\n') {
            continue;
        }
        let (cs, ce) = (c.content_span.start as usize, c.content_span.end as usize);
        if ce - cs < ANNOTATION_MIN {
            continue;
        }
        sites.push(Site {
            content_start: cs,
            content_end: ce,
            line: source[..cs].bytes().filter(|&b| b == b'\n').count() + 1,
        });
    }
    sites
}

/// Format `source` with the site's comment made owned (annotation-shaped) and made
/// ordinary (plain filler) at the same width; a layout difference is the finding.
fn probe_site(path: &Path, source: &str, site: &Site, reading: SourceReading) -> Probe {
    let width = site.content_end - site.content_start;
    let owned_src = splice(source, site, &annotation_of_width(width));
    let ordinary_src = splice(source, site, &"x".repeat(width));

    let (Ok(owned), Ok(ordinary)) = (
        format_source(&owned_src, reading),
        format_source(&ordinary_src, reading),
    ) else {
        return Probe::Unprobed;
    };

    // Layout-neutral iff the two outputs differ ONLY in the comment's own content:
    // equal length, and the differing bytes form one contiguous run of exactly
    // `width` (the content the two variants swap). Any other diff — a shifted line
    // break, a changed indent — means a gate laid the owned comment out differently.
    if owned.len() == ordinary.len() {
        let ob = owned.as_bytes();
        let xb = ordinary.as_bytes();
        let first = (0..ob.len()).find(|&i| ob[i] != xb[i]);
        let Some(first) = first else {
            return Probe::Neutral; // identical (both comments dropped) — not a layout issue
        };
        let last = (0..ob.len())
            .rev()
            .find(|&i| ob[i] != xb[i])
            .unwrap_or(first);
        if last - first + 1 == width {
            return Probe::Neutral;
        }
    }

    Probe::NonNeutral(Finding {
        display: path.to_string_lossy().into_owned(),
        content: source[site.content_start..site.content_end].to_string(),
        line: site.line,
        owned_layout: owned,
        ordinary_layout: ordinary,
    })
}

/// Replace the site's comment content with `replacement` (same width).
fn splice(source: &str, site: &Site, replacement: &str) -> String {
    let mut s = String::with_capacity(source.len());
    s.push_str(&source[..site.content_start]);
    s.push_str(replacement);
    s.push_str(&source[site.content_end..]);
    s
}

/// Minimum content width that can host a bundler annotation (`@__A__`).
const ANNOTATION_MIN: usize = 6;

/// A bundler-annotation-shaped comment content of exactly `width` bytes (owned by
/// the parser): `@__` + payload + `__`. Requires `width >= ANNOTATION_MIN`.
fn annotation_of_width(width: usize) -> String {
    debug_assert!(width >= ANNOTATION_MIN);
    format!("@__{}__", "P".repeat(width - 5))
}

fn indent(s: &str) -> String {
    use std::fmt::Write as _;
    s.lines().fold(String::new(), |mut acc, l| {
        let _ = writeln!(acc, "      {l}");
        acc
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotation_of_width_is_owned_shape() {
        // Exactly `width` bytes, and glued to a token the parser owns it.
        for w in [ANNOTATION_MIN, 9, 11, 20] {
            let a = annotation_of_width(w);
            assert_eq!(a.len(), w, "width {w}");
            let src = format!("const a = /*{a}*/ x;\n");
            let program = tsv_ts::__private::parse(&src).expect("the probe source parses");
            let comments = program.view().comments(program.comments);
            assert_eq!(comments.len(), 1, "width {w}");
            assert!(
                comments[0].owned_by_node,
                "width {w}: a glued annotation must be owned"
            );
        }
    }

    /// Every parse of a `.js` file reads JS: TypeScript ends a type argument list at the `>` and
    /// refuses the operand after it, and a refusal would leave the file or its position unprobed.
    #[test]
    fn a_js_file_is_probed_as_js() {
        let dir = tempfile::tempdir().expect("temp dir");
        let audited = |name: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, "f(a < b, c >\n /* a wide one */ d);\n").expect("write");
            audit_file(&path)
        };
        assert!(matches!(
            audited("a.js"),
            Ok(Audited { positions: 1, findings }) if findings.is_empty()
        ));
        assert!(matches!(audited("a.ts"), Err(Skip::Unformattable)));
    }

    /// A file that parses only as a script is formatted by the retry, so its positions are probed
    /// too.
    #[test]
    fn a_script_only_file_is_probed() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("a.js");
        std::fs::write(&path, "with (o) f(/* a wide one */ d);\n").expect("write");
        assert!(matches!(
            audit_file(&path),
            Ok(Audited { positions: 1, .. })
        ));
    }

    #[test]
    fn neutral_when_ownership_is_ignored() {
        // A leading comment on a plain identifier binding: owned or not, the layout
        // is the same, so this position is neutral (no finding).
        let src = "const a = /* @__PURE__ */ x;\n";
        let sites = glued_block_sites(src, seed_reading("t.ts"));
        assert_eq!(sites.len(), 1);
        assert!(
            matches!(
                probe_site(Path::new("t.ts"), src, &sites[0], seed_reading("t.ts")),
                Probe::Neutral
            ),
            "a plain leading-comment position must be layout-neutral"
        );
    }
}
