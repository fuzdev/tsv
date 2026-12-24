//! Glob matching for a single ignore pattern, segment by segment.
//!
//! A pattern is parsed into a list of `Seg`ments split on `/`. A `**` segment
//! matches zero or more path segments; a segment with no wildcard is the text it
//! matches, and every other segment is a list of `Tok`s that match within one path
//! segment (never crossing `/`, which is why `*` and character classes don't need to
//! special-case the separator — segments are already split). This mirrors the
//! gitignore(5) pattern grammar.

use std::str::Chars;

/// One segment of a pattern.
#[derive(Debug, Clone)]
pub(crate) enum Seg {
    /// A `**` segment (or any longer run of stars) — matches zero or more path
    /// segments.
    DoubleStar,
    /// A segment with no wildcard, its escapes resolved — matches the path segment
    /// equal to it. Most segments of a real ignore file are one, so a comparison is
    /// the matcher's common step.
    Literal(Box<str>),
    /// A segment with a wildcard.
    Glob(Box<Glob>),
}

/// A segment with a wildcard, split at its first and last one: the literal text it opens
/// and closes with is compared directly, so `*.log` against a name that does not end in
/// `.log` never reaches the token loop.
#[derive(Debug, Clone)]
pub(crate) struct Glob {
    /// The text before the first wildcard, its escapes resolved.
    prefix: Box<str>,
    /// The tokens from the first wildcard through the last.
    toks: Box<[Tok]>,
    /// The text after the last wildcard, its escapes resolved.
    suffix: Box<str>,
}

impl Glob {
    fn matches(&self, seg: &str) -> bool {
        seg.strip_prefix(&*self.prefix)
            .and_then(|rest| rest.strip_suffix(&*self.suffix))
            .is_some_and(|middle| match &*self.toks {
                [Tok::Star] => true,
                toks => match_toks(toks, middle),
            })
    }
}

/// A token within a single (non-`**`) segment.
#[derive(Debug, Clone)]
pub(crate) enum Tok {
    /// A literal character (escapes are resolved into this at parse time).
    Lit(char),
    /// `*` — matches zero or more characters within the segment.
    Star,
    /// `?` — matches exactly one character within the segment.
    Question,
    /// `[...]` — matches one character from (or not from) the set.
    Class {
        negated: bool,
        items: Vec<ClassItem>,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum ClassItem {
    Ch(char),
    Range(char, char),
}

impl Seg {
    /// The exact string this segment matches, or `None` if it carries any
    /// wildcard (`*`, `?`, `[...]`) or is a `**` segment. Used to resolve a
    /// rule's fixed leading path — the run of literal directory names before any
    /// glob — for the heuristic-shadow diagnostic (`IgnoreStack::negation_under`).
    pub(crate) fn literal(&self) -> Option<&str> {
        match self {
            Seg::Literal(text) => Some(text),
            Seg::DoubleStar | Seg::Glob(_) => None,
        }
    }

    /// Whether this one-segment pattern matches `seg`. A `**` spans segments, so the
    /// callers align it themselves and never ask.
    fn matches(&self, seg: &str) -> bool {
        #[cfg(test)]
        tests::SEG_MATCHES.with(|n| n.set(n.get() + 1));
        match self {
            Seg::Literal(text) => **text == *seg,
            Seg::Glob(glob) => glob.matches(seg),
            Seg::DoubleStar => false,
        }
    }
}

/// Parses one pattern segment into its matcher form, or `None` for a segment git's
/// matcher aborts on — an unterminated `[`, which `wildmatch` answers with
/// `WM_ABORT_ALL`, so the whole pattern matches nothing (not even a literal `[`).
pub(crate) fn parse_segment(s: &str) -> Option<Seg> {
    // `wildmatch` consumes a whole run of stars before it tests what bounds it, so a
    // segment that is nothing but stars — `***` included — is a double star
    if s.len() >= 2 && s.bytes().all(|b| b == b'*') {
        return Some(Seg::DoubleStar);
    }
    let chars: Vec<char> = s.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => {
                // backslash escapes the next char into a literal
                if i + 1 < chars.len() {
                    toks.push(Tok::Lit(chars[i + 1]));
                    i += 2;
                } else {
                    toks.push(Tok::Lit('\\'));
                    i += 1;
                }
            }
            '*' => {
                // collapse a run of `*` — inside a segment `**` is just `*`, as gitignore(5)
                // says. git's matcher departs from that for a `**` after a literal prefix
                // (`foo**/bar.ts`): it compares the prefix first and matches the rest as a
                // fresh pattern, whose `**` then leads and crosses directories, so git also
                // ignores `foox/y/bar.ts`. Deliberately not followed
                while i < chars.len() && chars[i] == '*' {
                    i += 1;
                }
                toks.push(Tok::Star);
            }
            '?' => {
                toks.push(Tok::Question);
                i += 1;
            }
            '[' => {
                let (class, next) = parse_class(&chars, i)?;
                toks.push(class);
                i = next;
            }
            c => {
                toks.push(Tok::Lit(c));
                i += 1;
            }
        }
    }
    let is_lit = |tok: &Tok| matches!(tok, Tok::Lit(_));
    let Some(first) = toks.iter().position(|tok| !is_lit(tok)) else {
        return Some(Seg::Literal(literal_text(&toks)));
    };
    let end = toks.iter().rposition(|tok| !is_lit(tok)).unwrap_or(first) + 1;
    Some(Seg::Glob(Box::new(Glob {
        prefix: literal_text(&toks[..first]),
        suffix: literal_text(&toks[end..]),
        toks: toks.drain(first..end).collect(),
    })))
}

/// The text a run of literal tokens spells.
fn literal_text(toks: &[Tok]) -> Box<str> {
    toks.iter()
        .filter_map(|tok| match tok {
            Tok::Lit(c) => Some(*c),
            Tok::Star | Tok::Question | Tok::Class { .. } => None,
        })
        .collect::<String>()
        .into_boxed_str()
}

/// Parses a `[...]` class starting at `open` (where `chars[open] == '['`).
/// Returns the class token and the index just past the closing `]`, or `None`
/// if the class is unterminated.
///
/// A transcription of git's `wildmatch` class loop, whose reading order decides
/// every edge. Each element is a member the moment it is read: an escape resolves
/// first (`[\a-c]` is the range `a`–`c`, not `a`, `-`, `c`), a `]` in the first
/// position is a literal rather than the terminator, and a range's low end has
/// already matched as a plain member by the time its `-` is read (so the empty
/// range `[z-a]` still matches `z`). A `-` opens a range only when an element
/// precedes it and the next character is not `]`; the element a range consumed
/// cannot open another (`[a-c-e]` is `a`–`c`, `-`, `e`), and the high end may be
/// escaped (`[a-\]]`).
///
/// One arm of that loop is deliberately absent: git's POSIX bracket expression
/// (`[[:alpha:]]`), which `wildmatch` reads as a named class where this reads `[`,
/// `:`, `a`, … as plain members, up to the first `]` — so the pattern's second `]` is a
/// literal after the class, and a malformed `[[:bogus:]]`, which git never matches,
/// matches here. prettier's `ignore` doesn't implement it either, so tsv tracks prettier
/// there — listed in the crate docs' §Differences from git, which is why "every edge"
/// above is the reading order's, not the grammar's.
fn parse_class(chars: &[char], open: usize) -> Option<(Tok, usize)> {
    let mut i = open + 1;
    let mut negated = false;
    if i < chars.len() && (chars[i] == '!' || chars[i] == '^') {
        negated = true;
        i += 1;
    }
    let first = i;
    let mut items = Vec::new();
    // `wildmatch`'s `prev_ch`: the element a following `-` ranges from, `None` at the
    // class start and once a range has consumed it
    let mut prev: Option<char> = None;
    loop {
        let c = *chars.get(i)?;
        // a `]` right after `[` (or `[!`) is a literal member, not the terminator
        if c == ']' && i > first {
            return Some((Tok::Class { negated, items }, i + 1));
        }
        if c == '\\' {
            let escaped = *chars.get(i + 1)?;
            items.push(ClassItem::Ch(escaped));
            prev = Some(escaped);
            i += 2;
        } else if c == '-'
            && let Some(low) = prev
            && let Some(&next) = chars.get(i + 1)
            && next != ']'
        {
            let (high, width) = if next == '\\' {
                (*chars.get(i + 2)?, 3)
            } else {
                (next, 2)
            };
            items.push(ClassItem::Range(low, high));
            prev = None;
            i += width;
        } else {
            items.push(ClassItem::Ch(c));
            prev = Some(c);
            i += 1;
        }
    }
}

fn class_matches(negated: bool, items: &[ClassItem], c: char) -> bool {
    let hit = items.iter().any(|it| match it {
        ClassItem::Ch(x) => *x == c,
        ClassItem::Range(a, b) => *a <= c && c <= *b,
    });
    hit != negated
}

/// Matches a pattern's segments against a path's segments, with `**` consuming
/// zero or more path segments.
///
/// What precedes the first `**` has a fixed segment count and can only align with the
/// path's start, and what follows the last one only with its end, so each has one place
/// to match and the segment counts alone settle most misses. The end is tried first: the
/// paths a walk asks about in turn differ there, while the start repeats.
pub(crate) fn match_segments(pat: &[Seg], path: &[&str]) -> bool {
    let is_double_star = |seg: &Seg| matches!(seg, Seg::DoubleStar);
    let Some(first) = pat.iter().position(is_double_star) else {
        return pat.len() == path.len() && match_aligned(pat, path);
    };
    let last = pat.iter().rposition(is_double_star).unwrap_or(first);
    let (head, tail) = (&pat[..first], &pat[last + 1..]);
    // a *trailing* `**` matches everything inside the anchor (≥ 1 segment), never the
    // anchor dir itself — so a later `!foo/keep.ts` can re-include the file (git's rule).
    // An interior `**` may consume zero, so `a/**/b` matches `a/b`
    let spanned = usize::from(tail.is_empty());
    path.len() >= head.len() + tail.len() + spanned
        && match_aligned(tail, &path[path.len() - tail.len()..])
        && match_aligned(head, &path[..head.len()])
        // every split point of every `**` is a candidate, which a recursive search tries
        // exponentially often — answer it in one bounded pass instead
        && (first == last || match_reachable(&pat[first..], &path[head.len()..]))
}

/// Matches a `**`-free pattern against as many path segments, one to one, last first.
fn match_aligned(pat: &[Seg], path: &[&str]) -> bool {
    pat.iter()
        .zip(path)
        .rev()
        .all(|(pat, seg)| pat.matches(seg))
}

/// [`match_segments`] for a pattern holding several `**`, as forward reachability:
/// after `pat[..i]`, which path prefixes `path[..j]` can it have consumed? A glob
/// segment advances each reachable `j` by one where it matches `path[j]`; a `**`
/// reaches every `j` at or past the earliest reachable one (strictly past it for a
/// *trailing* `**`, which matches at least one segment). The pattern matches when the
/// whole path is reachable after its last segment.
///
/// O(pattern × path) segment matches, where trying every split point of every `**`
/// recursively is exponential in the `**` count — a `.gitignore` line like
/// `**/a/**/a/…/b/` against a deep path, once per ancestor prefix discovery walks,
/// would otherwise hang the walk. Same answers, by the exhaustive differential in this
/// module's tests.
fn match_reachable(pat: &[Seg], path: &[&str]) -> bool {
    // `cur[j]`: the segments consumed so far can match exactly `path[..j]`
    let mut cur = vec![false; path.len() + 1];
    let mut next = vec![false; path.len() + 1];
    cur[0] = true;
    for (i, seg) in pat.iter().enumerate() {
        next.fill(false);
        match seg {
            Seg::DoubleStar => {
                let at_least = usize::from(i + 1 == pat.len());
                if let Some(earliest) = cur.iter().position(|&r| r) {
                    for r in next.iter_mut().skip(earliest + at_least) {
                        *r = true;
                    }
                }
            }
            Seg::Literal(_) | Seg::Glob(_) => {
                for (j, path_seg) in path.iter().enumerate() {
                    if cur[j] && seg.matches(path_seg) {
                        next[j + 1] = true;
                    }
                }
            }
        }
        std::mem::swap(&mut cur, &mut next);
        if !cur.contains(&true) {
            return false;
        }
    }
    cur[path.len()]
}

/// Matches text within one path segment against a run of tokens. Classic two-pointer
/// glob match with single-star backtracking; segments are short so this is cheap.
///
/// Both cursors advance one whole code point a step, so `?`, `*` and `[...]` are
/// code-point granular.
fn match_toks(toks: &[Tok], text: &str) -> bool {
    let mut ti = 0;
    let mut rest = text.chars();
    // (token index after the last `*`, the text that `*` has yet to swallow)
    let mut star: Option<(usize, Chars<'_>)> = None;
    loop {
        if let Some(Tok::Star) = toks.get(ti) {
            ti += 1;
            star = Some((ti, rest.clone()));
            continue;
        }
        let mut after = rest.clone();
        let Some(c) = after.next() else {
            return ti == toks.len();
        };
        let matched = match toks.get(ti) {
            Some(Tok::Question) => true,
            Some(Tok::Lit(lit)) => *lit == c,
            Some(Tok::Class { negated, items }) => class_matches(*negated, items, c),
            Some(Tok::Star) | None => false,
        };
        if matched {
            ti += 1;
            rest = after;
        } else if let Some((star_ti, swallowed)) = &mut star {
            // mismatch (or tokens exhausted) — backtrack to the last `*` and let it
            // swallow one more character
            swallowed.next();
            ti = *star_ti;
            rest = swallowed.clone();
        } else {
            return false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Seg, Tok, match_segments, match_toks, parse_segment};
    use std::cell::Cell;

    thread_local! {
        /// How many single-segment matches this thread has run — the matcher's
        /// unit of work, counted so a complexity bound is graded without a clock.
        pub(super) static SEG_MATCHES: Cell<usize> = const { Cell::new(0) };
    }

    /// The single-segment matches `f` runs.
    fn count_matches(f: impl FnOnce() -> bool) -> (bool, usize) {
        let before = SEG_MATCHES.with(Cell::get);
        let result = f();
        (result, SEG_MATCHES.with(Cell::get) - before)
    }

    /// The plain recursive matcher: every split point of every `**` tried in turn.
    /// Exponential in the `**` count, so only the reference the matcher is graded
    /// against.
    fn match_segments_reference(pat: &[Seg], path: &[&str]) -> bool {
        match pat.split_first() {
            None => path.is_empty(),
            Some((Seg::DoubleStar, rest)) => {
                if rest.iter().any(|s| matches!(s, Seg::DoubleStar)) {
                    (0..=path.len()).any(|i| match_segments_reference(rest, &path[i..]))
                } else if rest.is_empty() {
                    !path.is_empty()
                } else {
                    rest.len() <= path.len()
                        && match_segments_reference(rest, &path[path.len() - rest.len()..])
                }
            }
            Some((seg, rest)) => match path.split_first() {
                Some((head, tail)) if seg_matches_reference(seg, head) => {
                    match_segments_reference(rest, tail)
                }
                _ => false,
            },
        }
    }

    /// One segment by its tokens alone — its literal text as the run of character tokens
    /// it was parsed from, so the comparisons that stand in for them are graded too.
    fn seg_matches_reference(seg: &Seg, path: &str) -> bool {
        SEG_MATCHES.with(|n| n.set(n.get() + 1));
        let toks: Vec<Tok> = match seg {
            Seg::DoubleStar => return false,
            Seg::Literal(text) => text.chars().map(Tok::Lit).collect(),
            Seg::Glob(glob) => (glob.prefix.chars().map(Tok::Lit))
                .chain(glob.toks.iter().cloned())
                .chain(glob.suffix.chars().map(Tok::Lit))
                .collect(),
        };
        match_toks(&toks, path)
    }

    fn segs(pattern: &[&str]) -> Vec<Seg> {
        pattern
            .iter()
            .map(|s| parse_segment(s).expect("a valid segment"))
            .collect()
    }

    /// Every sequence of `len` items drawn from `alphabet`, for each `len` up to `max`.
    fn sequences<'a>(alphabet: &[&'a str], max: usize) -> Vec<Vec<&'a str>> {
        let mut all = vec![Vec::new()];
        let mut level = vec![Vec::new()];
        for _ in 0..max {
            level = level
                .iter()
                .flat_map(|prefix: &Vec<&str>| {
                    alphabet.iter().map(move |item| {
                        let mut seq = prefix.clone();
                        seq.push(*item);
                        seq
                    })
                })
                .collect();
            all.extend(level.iter().cloned());
        }
        all
    }

    #[test]
    fn reachability_agrees_with_the_recursive_reference_exhaustively() {
        // every pattern of up to six segments over `**`, two literals and `*`, against
        // every path of up to six segments over the literals: each `**` placement
        // (leading, interior, trailing, adjacent pairs) meets every alignment
        let patterns = sequences(&["**", "a", "b", "*"], 6);
        let paths = sequences(&["a", "b"], 6);
        let mut multi = 0;
        for pattern in &patterns {
            let pat = segs(pattern);
            if pat.iter().filter(|s| matches!(s, Seg::DoubleStar)).count() >= 2 {
                multi += 1;
            }
            for path in &paths {
                assert_eq!(
                    match_segments(&pat, path),
                    match_segments_reference(&pat, path),
                    "pattern {pattern:?} against {path:?}",
                );
            }
        }
        // the multi-`**` branch is what changed, so the domain must reach it
        assert!(multi > 1000, "only {multi} multi-`**` patterns");
    }

    #[test]
    fn many_double_stars_match_in_bounded_work() {
        // `**/a/` six times then a `c` that never matches, ahead of a `**/b` that does (a
        // last segment that missed would settle it alone): the recursive search tries
        // every split point of every `**`; reachability runs at most one match per
        // pattern segment per path segment
        let mut pattern = ["**", "a"].repeat(6);
        pattern.extend(["c", "**", "b"]);
        let pat = segs(&pattern);
        let mut path = vec!["a"; 23];
        path.push("b");
        let bound = pat.len() * path.len();
        let (matched, work) = count_matches(|| match_segments(&pat, &path));
        assert!(!matched);
        assert!(work <= bound, "{work} matches, bound {bound}");
        // the bound discriminates: the reference blows through it at this size
        let (reference, reference_work) = count_matches(|| match_segments_reference(&pat, &path));
        assert!(!reference);
        assert!(
            reference_work > 100 * bound,
            "the reference ran only {reference_work} matches"
        );
    }

    #[test]
    fn many_double_stars_in_a_gitignore_stay_bounded_across_ancestors() {
        // the shipped query: one rule, every ancestor prefix of a deep path walked — at a
        // size the recursive search still finishes, so a regression fails the bound
        // rather than hanging the suite
        let double_stars = 6;
        let mut rule = "**/a/".repeat(double_stars);
        // ending in a segment every prefix matches, so the rule's end never settles it
        rule.push_str("c/**/a/");
        let rule_segments = 2 * double_stars + 3;
        let mut stack = crate::IgnoreStack::new();
        stack.push_gitignore("", &rule);
        let depth = 24;
        let path = format!("{}/x.ts", vec!["a"; depth].join("/"));
        let (ignored, work) = count_matches(|| stack.is_ignored(&path, crate::PathKind::File));
        assert!(!ignored);
        // per ancestor prefix of `k` segments, at most one match per rule segment per
        // path segment
        let bound: usize = (1..=depth).map(|k| rule_segments * k).sum();
        assert!(work <= bound, "{work} matches, bound {bound}");
    }

    /// A seeded linear congruential generator — deterministic, dependency-free.
    struct Lcg(u64);

    impl Lcg {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(self.0 >> 33).unwrap_or(0) % n
        }
    }

    #[test]
    fn reachability_agrees_with_the_recursive_reference_on_random_cases() {
        // past the exhaustive domain: longer patterns and paths, and every token kind in
        // the segments around a `**` (`?`, classes, negated classes, `]` as a member,
        // star-only runs that parse as `**`)
        let pattern_alphabet = [
            "**", "**", "***", "a", "b", "*", "?", "[ab]", "[!a]", "c*", "*b", "[a-c]", "a?",
            "[]a]",
            // literal text on both sides of the wildcards, overlapping and multibyte
            "a*b", "a?b", "ab*ba", "*a*", "a*b*a", "é*", "*é", "é?é", "a*\\*",
        ];
        let path_alphabet = [
            "a", "b", "c", "ab", "ba", "cb", "]", "aba", "abba", "aab", "é", "éé", "éaé", "a*",
        ];
        let mut rng = Lcg(0x5eed);
        for _ in 0..100_000 {
            let pattern: Vec<&str> = (0..=rng.below(8))
                .map(|_| pattern_alphabet[rng.below(pattern_alphabet.len())])
                .collect();
            let path: Vec<&str> = (0..rng.below(10))
                .map(|_| path_alphabet[rng.below(path_alphabet.len())])
                .collect();
            let pat = segs(&pattern);
            assert_eq!(
                match_segments(&pat, &path),
                match_segments_reference(&pat, &path),
                "pattern {pattern:?} against {path:?}",
            );
        }
    }
}
