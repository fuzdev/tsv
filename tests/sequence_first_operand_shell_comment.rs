//! A comment in a pair the author wrote around a sequence's first operand, at the spellings no
//! fixture holds: a blank line written ahead of the comment, or of the operand, takes these
//! same shapes two passes to settle. The claimed shapes are fixtures
//! (`clause_sequence_paren_jsdoc_cast_prettier_divergence`,
//! `cast_first_operand_shell_comment_prettier_divergence`).

/// Asserts that `source` prints as `expected`, a fixed point.
fn prints(source: &str, expected: &str) {
    let once = tsv_ts::format(source).expect("the case parses");
    assert_eq!(once, expected, "{source:?}");
    let twice = tsv_ts::format(&once).expect("the output reparses");
    assert_eq!(twice, once, "{source:?} must settle in one pass");
}

/// In a `for` header a `/** @type {T} */` comment stays inside the sequence's pair, where it
/// casts nothing: below a member that is the first operand, and ahead of a line comment inside
/// an operand that prints a pair of its own.
#[test]
fn a_jsdoc_type_stays_inside_a_for_header_sequence() {
    prints(
        "for (let i = ((/** @type {A} */\na).b, c // t\n); ; ) {}\n",
        "for (\n\tlet i =\n\t\t(\n\t\t\t/** @type {A} */ a.b, c // t\n\t\t);\n\t;\n) {}\n",
    );
    prints(
        "for (let i = ((/** @type {A} */\n// d\na = b), c // t\n); ; ) {}\n",
        "for (\n\tlet i =\n\t\t(\n\t\t\t(/** @type {A} */\n\t\t\t// d\n\t\t\ta = b),\n\t\t\tc // t\n\t\t);\n\t;\n) {}\n",
    );
}

/// Under `as`, a block in the outer of two pairs around the first operand leads the sequence's
/// own pair, as it does with one pair and no comment ahead of it.
#[test]
fn a_block_between_two_operand_pairs_leads_a_cast_sequence() {
    prints(
        "x = ((/* c */ (a)), b) as A;\n",
        "x = /* c */ (a, b) as A;\n",
    );
}

/// The sequence's shell stays for the comment behind its last operand alone, and the comment on
/// its leading edge leads the call the cast is the callee of, once.
#[test]
fn a_callee_claims_the_comment_of_a_sequence_in_a_kept_shell() {
    let once = tsv_ts::format("(((// k\na), (b // t\n)) as T)();\n").expect("the case parses");
    assert_eq!(once, "// k\n(\n\t(a, b) as T // t\n)();\n");
}
