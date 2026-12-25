//! A nested type-argument list that closes INTO a shift token (`A<…>>`, `A<…>>>`), behind a
//! name in a `<` region: graded as a list of its own, so a body that is no type leaves the
//! source the comparison chain tsc and acorn-typescript read (`type_arg_region_walk`'s `<`
//! arm behind a name).
//!
//! The readings are a fixture claim
//! (`expressions/binary/relational_chain_nested_list_shift_close`).
//! Pinned here: that the grade nests without running past the depth limit, and the bracket
//! it keeps out of.
//!
//! A `<<` behind an operand of the region has a rule of its own. A type opens with a `<` only
//! as a generic function type, so a `<<` with no type-parameter list behind it is the shift
//! operator (`expressions/binary/relational_chain_shift_right_operand`), and one that names
//! alone follow keeps the claim, as tsc's list parse carries those to a `>`
//! (`shift_tail_may_open_list`).

fn accepts(source: &str) -> bool {
    tsv_ts::__private::parse(source).is_ok()
}

/// tsc reads a `<<` behind a type name as two `<`, and names alone up to the `>` are a
/// type-parameter list to it, so it rejects these: the claim stands, and tsv rejects them
/// too. Their acorn readings are shifts and comparisons.
#[test]
fn a_list_opened_by_a_shift_keeps_the_claim() {
    for source in [
        "x = a < b << c >>> `t`;",
        "fn(a < b << c, d >>> (await e));",
        "fn(a < b << c >>> (e));",
        "x = a < b << c, d >>> `t`;",
        "fn(i < n << /* c */ s, h >>> (r - 1));",
        "fn(i < n << await s, h >>> (r - 1));",
        "fn(i < n << s as T, h >>> (r - 1));",
        "x = i < n << s in h >>> (r - 1);",
        "fn(i < n << s, k = 2, h >>> (r - 1));",
    ] {
        assert!(!accepts(source), "{source}");
    }
}

/// Each source reads as the comparison and the shifts, and prints as itself.
fn assert_reads_as_itself(sources: &[&str]) {
    for source in sources {
        assert_eq!(
            tsv_ts::format(source).ok().as_deref(),
            Some(format!("{source}\n").as_str()),
            "{source}"
        );
    }
}

/// Each source prints as the text beside it, which reads back as itself.
fn assert_prints_and_reads_back(cases: &[(&str, &str)]) {
    for (source, printed) in cases {
        assert_eq!(
            tsv_ts::format(source).ok().as_deref(),
            Some(format!("{printed}\n").as_str()),
            "{source}"
        );
        assert_reads_as_itself(&[printed]);
    }
}

/// A token that is no type parameter's stands behind the `<<`, at once or past some names (an
/// operator, a call, a member, a reserved word), and the `<` is the comparison to tsc and to
/// acorn-typescript alike.
#[test]
fn a_shift_with_no_type_parameter_tail_is_the_operator() {
    assert_reads_as_itself(&[
        "x = i < n << 1 || h >>> (32 - r);",
        "x = i < n << -s || h >>> (32 - r);",
        "x = i < n << 'a' || h >>> `t`;",
        "x = i < n << [s] || h >>> `t`;",
        "x = i < n << s || h >>> (32 - r);",
        "x = i < n << s.k || h >>> (32 - r);",
        "x = i < n << s(0) || h >>> (32 - r);",
        "x = i < n << s[0] || h >>> (32 - r);",
        "x = i < n << (s + 1) || h >>> (32 - r);",
        "x = i < n << s == h >>> (32 - r);",
        "x = i < n << s === h >>> (32 - r);",
        // a `>=` is one token, and no list's close
        "x = i < n << s >= m || h >>> (32 - r);",
        "fn(i < n << s, d >= e, h >>> (32 - r));",
        "fn(i < n << 1, h >>> (32 - r));",
        "fn(i < n << s, h.k >>> (32 - r));",
        "fn(i < n << s(t), h >>> (32 - r));",
        "fn(i < n << s, (k) => k, h >>> (32 - r));",
        "fn(i < n << this, h >>> (32 - r));",
        "fn(i < n << s, null, h >>> (32 - r));",
        "fn(i < n << typeof s, h >>> (32 - r));",
        "fn(i < n << s instanceof S, h >>> (32 - r));",
    ]);
    // the printer moves a pair in these
    assert_prints_and_reads_back(&[
        (
            "x = i < n << s + 1 || h >>> (32 - r);",
            "x = i < n << (s + 1) || h >>> (32 - r);",
        ),
        (
            "fn(i < n << 1 << s, h >>> (32 - r));",
            "fn(i < (n << 1) << s, h >>> (32 - r));",
        ),
        (
            "fn(i < n << s, h * 2 >>> (32 - r));",
            "fn(i < n << s, (h * 2) >>> (32 - r));",
        ),
        (
            "fn(i < n << (s)(t), h >>> (32 - r));",
            "fn(i < n << s(t), h >>> (32 - r));",
        ),
        (
            "fn(i < n << (typeof s), h >>> (32 - r));",
            "fn(i < n << typeof s, h >>> (32 - r));",
        ),
        (
            "fn(i < n << typeof (s), h >>> (32 - r));",
            "fn(i < n << typeof (s), h >>> (32 - r));",
        ),
        (
            "x = a < b[n << 1 >> [0]] > (t, u);",
            "x = (a < b[(n << 1) >> [0]]) > (t, u);",
        ),
    ]);
}

/// With an earlier `<` still open, tsc's recovery finds the later `>>>` closes enough for the
/// lists it has begun and rejects the text. The reading is acorn-typescript's.
#[test]
fn a_shift_behind_a_second_comparison_is_the_operator() {
    assert_reads_as_itself(&[
        "fn(a < b, i < n << 1, h >>> (32 - r));",
        "fn(z < i < n << 1, h >>> (32 - r));",
    ]);
}

/// The pair right behind the `<<` prints wherever it holds more than a name, and one further
/// on that holds a `>` prints ahead of an operator binding tighter, or a bitwise one. The `(`
/// then ends the list tsc reads, in the source and in the output.
#[test]
fn a_kept_pair_behind_a_shift_takes_no_list() {
    assert_reads_as_itself(&[
        "fn(i < n << (s >> 1), h >>> (r - 1));",
        "fn(i < n << (s > t), h >>> (r - 1));",
        "fn(i < n << (s >= t), h >>> (r - 1));",
        "fn(i < n << (s > t ? 1 : 2), h >>> (r - 1));",
        "fn(i < n << (s, t), h >>> (r - 1));",
        "fn(i < n << (s = 1), h >>> (r - 1));",
        "fn(i < n << (s in m), h >>> (r - 1));",
        "fn(i < n << (s as T), h >>> (r - 1));",
        "fn(i < n << (await s), h >>> (r - 1));",
        "fn(i < n << s, (h >> k) >>> (r - 1));",
        "fn(i < n << s, (h > k) * 2, m >>> (r - 1));",
        "fn(i < n << s, (h > k) / 2, m >>> (r - 1));",
        "fn(i < n << s, (h > k) % 2, m >>> (r - 1));",
        "fn(i < n << s, (h > k) + 2, m >>> (r - 1));",
        "fn(i < n << s, (h > k) - 2, m >>> (r - 1));",
        "fn(i < n << s, (h > k) & t, m >>> (r - 1));",
        "fn(i < n << s, (h > k) | t, m >>> (r - 1));",
        "fn(i < n << s, (h > k) ^ t, m >>> (r - 1));",
        "fn(i < n << s, (h > k).m, m >>> (r - 1));",
        "fn(i < n << s, (h > k)?.m, m >>> (r - 1));",
        "fn(i < n << s, (h > k)[t], m >>> (r - 1));",
        "fn(i < n << s, (h > k)!, m >>> (r - 1));",
        "fn(i < n << s, (h > k)(t), m >>> (r - 1));",
        "fn(i < n << s, (h > k)`t`, m >>> (r - 1));",
        "fn(i < n << s, (f, h >> k) >>> (r - 1));",
        "fn(i < n << s in (h > k) * t, m >>> (r - 1));",
        // controls: a shift glued to the pair ends the region whatever stands in it
        "x = i < (n << (s >>> 1)) >>> (r - 1);",
        "fn(i < n << s, (h > k) >> t, m >>> (r - 1));",
        "fn(i < n << s, (h > k) << t, m >>> (r - 1));",
    ]);
    assert_prints_and_reads_back(&[
        (
            "fn(i < n << s, h >> k >>> (r - 1));",
            "fn(i < n << s, (h >> k) >>> (r - 1));",
        ),
        (
            "fn(i < n << s, h >> k & 1, m >>> (r - 1));",
            "fn(i < n << s, (h >> k) & 1, m >>> (r - 1));",
        ),
        (
            "fn(i < n << s, h >> k ^ 1, m >>> (r - 1));",
            "fn(i < n << s, (h >> k) ^ 1, m >>> (r - 1));",
        ),
        (
            "fn(i < n << ((s >> 1)), h >>> (r - 1));",
            "fn(i < n << (s >> 1), h >>> (r - 1));",
        ),
        // an operator word's operand pair, which the operator behind it does not reach
        (
            "fn(i < n << s, await (h > k) & t, m >>> (r - 1));",
            "fn(i < n << s, (await (h > k)) & t, m >>> (r - 1));",
        ),
        (
            "fn(i < n << s, ((h) >> k) >>> (r - 1));",
            "fn(i < n << s, (h >> k) >>> (r - 1));",
        ),
    ]);
    // a pair the chain does not need stands beside the kept one: printed or not, the line
    // reads back
    for source in [
        "fn(i < n << s, ((h > k) * 2), m >>> (r - 1));",
        "fn(i < n << s, ((h > k), t) * 2, m >>> (r - 1));",
    ] {
        let printed = tsv_ts::format(source).expect(source);
        assert_reads_as_itself(&[printed.trim_end()]);
    }
    // stripped, so its `>` counts as a close: most would print as text tsc rejects
    for source in [
        "fn(i < n << s, (t >>> (u - 1)), h >>> (r - 1));",
        "fn(i < n << s, (t > 1), h >>> (r - 1));",
        "fn(i < n << s, (t >>> (u - 1)) ?.5 : 1, h >>> (r - 1));",
        "x = i < n << s, (t >>> (u - 1)) || h >>> (r - 1);",
        "fn(i < n << s, (t >>> (u - 1)) && h, k >>> (r - 1));",
        "fn(i < n << s, (t >>> (u - 1)) >= h, k >>> (r - 1));",
        "fn(i < n << s, (t >>> (u - 1) * h), k >>> (r - 1));",
        "fn(i < n << s, (t), h >>> (u - 1)) * 2;",
        "fn(i < n << s in (t >>> (u - 1)) & h, k >>> (r - 1));",
        "fn(i < n << s, t in (h >>> (u - 1)) ^ h, k >>> (r - 1));",
    ] {
        assert!(!accepts(source), "{source}");
    }
}

/// The operands whose `<` is claimed by an arm of its own: a paren shell heading the region,
/// a name with the `<<` past a line break, a literal and an instantiation.
#[test]
fn a_shift_behind_any_region_operand_is_the_operator() {
    assert_reads_as_itself(&[
        "x = i < (n & m) << 2 || h >>> (32 - r);",
        "x = i < typeof n << 2 || h >>> (32 - r);",
        "x = i < n.k << 2 || h >>> (32 - r);",
        // controls: a literal behind the `<` is no type name
        "x = i < -1 << 2 || h >>> (32 - r);",
        "x = i < (-1 << 2) >> k || h >>> (32 - r);",
    ]);
    assert_prints_and_reads_back(&[
        (
            "x = i < n\n<< 1 || h >>> (32 - r);",
            "x = i < n << 1 || h >>> (32 - r);",
        ),
        (
            "x = i < (n) << 1 || h >>> (32 - r);",
            "x = i < n << 1 || h >>> (32 - r);",
        ),
        (
            "x = i < n << /* c */ 1 || h >>> (32 - r);",
            "x = i < n << /* c */ 1 || h >>> (32 - r);",
        ),
        (
            "x = i < -1 << 2 >> k > (t, u);",
            "x = (i < (-1 << 2) >> k) > (t, u);",
        ),
        (
            "x = i < A<B> << 2 || h >>> (32 - r);",
            "x = i < (A<B>) << 2 || h >>> (32 - r);",
        ),
        // an operand past a bar
        (
            "x = i < a | b << 2 || h >>> (32 - r);",
            "x = (i < a) | (b << 2) || h >>> (32 - r);",
        ),
    ]);
}

/// A shell holding a `&`, a `|` or a `<` of its own prints ahead of a `<<`, so names behind it
/// are no list in the source or in the output. The printer writes that shell itself around the
/// first of two shifts. One holding a parameter list to tsc keeps the claim with names behind
/// it, as tsc rejects those, and so does one around a type assertion, which the printer strips.
#[test]
fn a_kept_shell_ahead_of_a_shift_takes_no_list() {
    assert_reads_as_itself(&[
        "fn(i < (n & m) << s, h >>> (32 - r));",
        "fn(i < (n | (m - 1)) << s, k, h >>> (32 - r));",
        "fn(i < (n | (a, b)) << s, h >>> (32 - r));",
        "fn(i < (n < m) << s, h >>> (32 - r));",
        "fn(i < (A<B>) << s, h >>> (32 - r));",
        "fn(i < (n << 1) << s, h >>> (32 - r));",
        "fn(i < (<A>b << c) << s, h >>> (32 - r));",
        "fn(i < (<A>b | c) << s, h >>> (32 - r));",
        "fn(i < (a, b) << 1, h >>> (32 - r));",
        "fn(i < (a = b) << 1, h >>> (32 - r));",
    ]);
    for source in [
        "fn(i < (a, b) << s, h >>> (32 - r));",
        "fn(i < (a, b | c) << s, h >>> (32 - r));",
        "fn(i < (a = b | c) << s, h >>> (32 - r));",
        "fn(i < (a ? b | c : d) << s, h >>> (32 - r));",
        // stripped: the operator stands in a comment, or in a bracket of the operand
        "fn(i < (n /* & */) << s, h >>> (32 - r));",
        "fn(i < (import(a | b)) << s, h >>> (32 - r));",
        "fn(i < (n[a | b]) << s, h >>> (32 - r));",
        "fn(i < ({ a: b | c }) << s, h >>> (32 - r));",
        // stripped: the `<` is a type assertion's
        "fn(i < (<A>b) << s, h >>> (32 - r));",
        "fn(i < (<A>(b | c)) << s, h >>> (32 - r));",
        "fn(i < (/* c */ <A>(<B>b)) << s, h >>> (32 - r));",
        "fn(i < (<A><B>b) << s, h >>> (32 - r));",
        // a call's parens, no shell
        "fn(i < import(a | b) << s, h >>> (32 - r));",
    ] {
        assert!(!accepts(source), "{source}");
    }
}

/// The one type that opens with a `<` keeps its list, at every close a nest puts it ahead of.
#[test]
fn a_generic_function_type_behind_a_shift_keeps_the_list() {
    assert_reads_as_itself(&[
        "f<a<<T>(x: T) => T>>(y);",
        "f<a<b<<T>(x: T) => T>>>(y);",
        "f<a<b<<T, U>(x: T) => U>>>(y);",
        "f<a<b<<T extends V<W>>(x: T) => T>>>(y);",
        "f<a<b<<T = V>(x: T) => T>>>(y);",
        "f<a<b<<const T>(x: T) => T>>>(y);",
        "f<a<b<c<<T>(x: T) => g<T>>>>>(y);",
        "f<A | a<b<<T>(x: T) => T>>>(y);",
    ]);
}

/// A shell the printer strips is looked through: bare, each tail is the names alone tsc
/// carries to the `>`.
#[test]
fn a_stripped_shell_behind_a_shift_keeps_the_claim() {
    for source in [
        "fn(i < n << (s), h >>> (r - 1));",
        "fn(i < n << ((s)), k, h >>> (r - 1));",
        "x = i < n << (s) >>> (r - 1);",
        "fn(i < (n) << s, h >>> (r - 1));",
        "fn(i < n << s in (m), h >>> (r - 1));",
        "fn(i < n << s as (T), h >>> (r - 1));",
        "fn(i < n << s satisfies (T), h >>> (r - 1));",
        "fn(i < n << await (s), h >>> (r - 1));",
        "function* g() { fn(i < n << s, yield (t), h >>> (r - 1)); }",
        // no call behind such a word where it is a name: stripped, the `(` stands behind the word
        "fn(i < n << s, (as)(t), h >>> (r - 1));",
        "fn(i < n << (as)(t), h >>> (r - 1));",
        "fn(i < n << s, (h) >>> (r - 1));",
    ] {
        assert!(!accepts(source), "{source}");
    }
}

/// A list closed by a single `<` is graded, and a body that is no type reads as the
/// comparisons and the shift: the call, the arithmetic pair and the unary each refuse it,
/// at each level of a nest.
#[test]
fn a_list_closed_into_a_shift_is_graded() {
    for source in [
        "x = f < A < g(C) >> `t`;",
        "x = f < A < g(C) >> (t, u);",
        "x = f < A < (C * D) >> `t`;",
        "x = f < A < -C >> `t`;",
        "x = f < A < B < g(C) >>> `t`;",
        "x = f < A < c.d() >> (t);",
    ] {
        assert!(accepts(source), "{source}");
    }
    // a type body keeps the list
    for source in ["f<A<C>>`t`;", "f<A<B<C>>>(x);", "f<A<C | D>>(x);"] {
        assert!(accepts(source), "{source}");
    }
}

/// A nest of shift-closed lists far past the depth limit is graded level by level up to the
/// limit, past which the claim stands and the type parse refuses the depth: deep enough here
/// that a grade with no bound would run out of stack first.
#[test]
fn a_deep_nest_of_shift_closed_lists_ends_at_the_depth_limit() {
    let depth = 64 * tsv_lang::NESTING_LIMIT as usize;
    let source = format!("f<{}C{}>(x);", "A<".repeat(depth), ">".repeat(depth));
    assert!(!accepts(&source));
    // a comparison-shaped nest: the claim past the limit is what the depth error reports
    let depth = tsv_lang::NESTING_LIMIT as usize + 44;
    let source = format!(
        "x = f < {}g(C) {} `t`;",
        "A < ".repeat(depth),
        ">".repeat(depth + 1)
    );
    let error = tsv_ts::__private::parse(&source).expect_err("too deep");
    assert!(
        error.to_string().contains("depth limit"),
        "refused by the depth limit: {error}"
    );
}

/// The scope the grade keeps to inside the region: a list inside a bracket of it is the
/// bracketed-head family, whose body the type parse grades, and the printer's reading of the
/// pair around the chain keeps to that scope too.
#[test]
fn a_list_inside_a_bracket_keeps_the_region_reading() {
    let source = "x = f < A[B < C[!d] >>> (t, u)] > (u);";
    let printed = "x = (f < A[B < C[!d] >>> (t, u)]) > u;\n";
    assert_eq!(tsv_ts::format(source).ok().as_deref(), Some(printed));
}
