//! Fixture structure validation: the S* rules for file layout,
//! expected-JSON patterns, and divergence-suffix naming.

use crate::fixtures::{
    AUDIT_SIGNATURE_FILENAME, EXPECTED_SVELTE_ERROR_JSON, ExpectedVariantPin, Fixture,
    FixtureFiles, GOAL_FILENAME, InputType, PRETTIER_NONCONVERGENT_FILENAME,
    PRETTIER_REJECTS_FILENAME, TSV_REJECTS_FILENAME, audit_signature_variant_suffix,
    determine_required_suffix, goal_marker_path, has_prettier_divergence_suffix,
    has_svelte_divergence_suffix, read_file, unformatted_ours_filename,
};

/// The number of S-rules [`validate_fixture_structure`] checks (S1–S24), reported on
/// success.
pub(super) const STRUCTURE_RULE_COUNT: usize = 24;

/// Validate fixture structure and conventions
///
/// Checks:
/// S1:  `input.svelte` exists for every fixture
/// S2:  `expected.json` OR (`expected_ours.json` + `expected_svelte.json`) exists
/// S3:  `expected.json` cannot coexist with `expected_*.json` files
/// S4:  `unformatted_*.svelte` variants differ from `input.svelte`
/// S5:  `prettier_variant_*` variants differ from input file
/// S6:  `output_prettier.svelte` differs from `input.svelte`
/// S7:  `unformatted_ours_*.svelte` variants differ from `input.svelte`
/// S8:  `_prettier_divergence` or `_svelte_prettier_divergence` suffix required when prettier divergence files exist
/// S9:  Prettier divergence dirs with `output_prettier.*` CANNOT have `unformatted_*.svelte` files
/// S10: `prettier_variant_*` files MUST be in prettier divergence dirs (enforced by S8)
/// S11: `unformatted_ours_*` files MUST be in prettier divergence dirs (enforced by S8)
/// S12: `_svelte_divergence` or `_svelte_prettier_divergence` suffix required when `expected_ours.json`/`expected_svelte.json` exist
/// S13: Svelte divergence dirs MUST have BOTH `expected_ours.json` AND `expected_svelte.json`
/// S14: `expected_ours.json` MUST be in svelte divergence dirs
/// S15: `expected_svelte.json` MUST be in svelte divergence dirs
/// S16: Svelte divergence dirs CANNOT have `expected.json`
/// S17: `expected_ours.json` and `expected_svelte.json` must differ as values (key order and
///      the module dialect are tsv's own, so two ASTs that differ only in them are no
///      divergence — `oracle_dialect`)
/// S18: `prettier_nonconvergent.txt` requires a prettier divergence dir and CANNOT
///      coexist with prettier-claim files (`output_prettier.*`, `unformatted_*`,
///      `unformatted_prettier_*`, `prettier_variant_*`, `variant_*`, `divergent_variant_*`,
///      `prettier_intermediate_*`) — prettier has no fixed point, so no
///      prettier-anchored claim is expressible (`unformatted_ours_*` stays allowed:
///      it claims only OUR normalization)
/// S19: `prettier_rejects.txt` — same divergence-dir + claim-file rules as S18
///      (prettier throws, so no prettier-anchored claim is expressible), AND it is
///      mutually exclusive with `prettier_nonconvergent.txt`
/// S20: `tsv_rejects.txt` (tsv over-rejects, canonical accepts) requires the
///      `_svelte_divergence` suffix + `expected_svelte.json` (the canonical AST),
///      forbids `expected.json`/`expected_ours.json` (tsv emits no AST), and is
///      mutually exclusive with every format-claim file, `input_invalid_*`, and the
///      prettier no-oracle markers — handled entirely by `validate_tsv_rejects_structure`
///      (its README is D1's, below)
/// S21: `audit_signature_<suffix>.txt` requires its same-suffix
///      `unformatted_ours_<suffix>` source — the chain it pins is anchored there,
///      so an orphan pins nothing
/// S22: no two `prettier_intermediate*_*` files may hold identical content — each
///      pins one unstable prettier form, so a byte-copy under a second suffix pins
///      nothing its twin does not while reading as a second chain
/// S23: the `goal` marker is only meaningful on a `.ts` / `.svelte.ts` fixture —
///      the Svelte and CSS parse arms take no goal, so a marker there is read by
///      nothing and silently claims a goal the fixture is not graded at; and its
///      content must be `script` or `module`, since the lenient reader grades any
///      other spelling at Module
/// S24: an `expected_<stem>.json` variant parse pin requires its sibling `<stem><ext>`
///      variant — the file whose canonical AST it holds (P4) — and that sibling cannot
///      be an `input_invalid_*` file, whose claim is that neither parser produces one
///
/// The count of rules above is `STRUCTURE_RULE_COUNT`, reported on success.
/// D1 — README.md required for divergences — is deliberately **not** here: it is the
/// one rule that says nothing about the file set, so it must not short-circuit the
/// claim phases. See [`validate_divergence_readme`].
pub(super) fn validate_fixture_structure(
    fixture: &Fixture,
    files: &FixtureFiles,
) -> Result<(), String> {
    let fixture_dir = &fixture.path;

    // Get input type (validates that it's a known type)
    let input_type = fixture.input_type();
    let input_ext = input_type.extension();

    // Get directory name for suffix checks
    let dir_name = fixture_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let is_svelte_divergence_dir = has_svelte_divergence_suffix(dir_name);
    let is_prettier_divergence_dir = has_prettier_divergence_suffix(dir_name);

    // S23: only the TypeScript-family parse arms read the goal — Svelte `<script>`
    // hard-wires Module and CSS has no goal at all — so a marker beside a `.svelte`
    // or `.css` input is inert. It reads as a claim the fixture is graded at Script,
    // which nothing enforces, so reject it rather than ignore it.
    if !matches!(input_type, InputType::TypeScript | InputType::SvelteTs)
        && goal_marker_path(fixture_dir).exists()
    {
        return Err(format!(
            "{GOAL_FILENAME} marker on a {input_ext} fixture.\n\
            The parse goal applies to .ts / .svelte.ts inputs only: Svelte <script> is\n\
            always a module and CSS has no goal, so this marker is read by nothing while\n\
            reading as a goal claim. Either:\n\
            - Delete {GOAL_FILENAME}, or\n\
            - Rebuild the case as a .ts fixture (`fixture_init <dir> --parser typescript\n\
              --goal script --content '<code>' --force`, then remove the old input file)."
        ));
    }
    // S23, the content half: `read_goal_marker` is lenient by design (absent means
    // Module, so every goal-less fixture needs no file), which makes a typo'd marker
    // (`Script`, `scrip`, an empty file) a silent Module regrade — self-catching only
    // where the parse actually differs by goal. Refuse any spelling but the two.
    if let Ok(content) = read_file(&goal_marker_path(fixture_dir))
        && content.trim().parse::<tsv_ts::Goal>().is_err()
    {
        return Err(format!(
            "{GOAL_FILENAME} marker holds {:?}, which names no parse goal.
            The marker selects the acorn `sourceType` the fixture is graded at and must
            read exactly `script` or `module` (the reader is lenient, so anything else
            grades the fixture at Module without saying so).",
            content.trim()
        ));
    }

    // Check expected.json OR (expected_ours.json + expected_svelte.json) exists
    let expected_path = fixture.expected_path();
    let expected_ours_path = fixture.expected_ours_path();
    let expected_svelte_path = fixture.expected_svelte_path();

    let has_expected = expected_path.exists();
    let has_expected_ours = expected_ours_path.exists();
    let has_expected_svelte = expected_svelte_path.exists();

    // S20: a tsv_rejects.txt fixture has a structure unlike every other fixture
    // (canonical AST only, no tsv AST, no formatting claim). Validate it in its own
    // branch and return — bypasses the expected_ours/expected_svelte pairing rules
    // (S13) and the prettier-claim logic below, which don't apply.
    if files.tsv_rejects {
        return validate_tsv_rejects_structure(
            fixture,
            files,
            dir_name,
            has_expected,
            has_expected_ours,
            has_expected_svelte,
        );
    }

    // S12-S16: Svelte divergence suffix rules
    if has_expected_ours || has_expected_svelte {
        // S13: Both files must exist together
        if !has_expected_ours || !has_expected_svelte {
            return Err(
                "Found either expected_ours.json or expected_svelte.json but not both.\n\
                When using the expected_ours.json + expected_svelte.json pattern, both files must exist.\n\
                - expected_ours.json: Our parser's AST (source of truth for our tests)\n\
                - expected_svelte.json: the canonical parser's AST (documents the difference)\n\
                Run: npm run fixtures:update:parsed".to_string()
            );
        }

        // S14/S15: expected_ours.json and expected_svelte.json MUST be in svelte divergence dirs
        if !is_svelte_divergence_dir {
            // Determine correct suffix based on what files exist (must check prettier files too)
            let output_prettier_path = fixture.output_prettier_path();
            let suggested_suffix = determine_required_suffix(
                true, // has_expected_ours (we know this is true)
                true, // has_expected_svelte (we know this is true)
                output_prettier_path.exists(),
                !files.prettier_variant.is_empty(),
                !files.unformatted_ours.is_empty(),
                !files.variant.is_empty(),
                !files.divergent_variant.is_empty(),
            )
            .unwrap_or("_svelte_divergence");

            return Err(format!(
                "expected_ours.json and expected_svelte.json can only exist in directories with '{suggested_suffix}' suffix.\n\
                Found these files in directory '{dir_name}'.\n\
                Rename directory to '{dir_name}{suggested_suffix}'"
            ));
        }

        // S3/S16: expected.json cannot coexist with expected_*.json files
        if has_expected {
            return Err(
                "expected.json cannot coexist with expected_ours.json + expected_svelte.json.\n\
                Use either:\n\
                - expected.json (default: our parser matches the canonical parser)\n\
                - expected_ours.json + expected_svelte.json (our parser intentionally differs)\n\
                Remove expected.json"
                    .to_string(),
            );
        }

        // S17: expected_ours.json and expected_svelte.json must differ as values — key order
        // is tsv's own, and so is the module dialect (the oracle's normalized), so a pair equal
        // but for either is no divergence and the pattern is pointless
        let expected_ours_content = read_file(&expected_ours_path)?;
        let expected_svelte_content = read_file(&expected_svelte_path)?;
        let same = expected_ours_content == expected_svelte_content
            || match (
                crate::json::from_str::<serde_json::Value>(&expected_ours_content),
                crate::json::from_str::<serde_json::Value>(&expected_svelte_content),
            ) {
                (Ok(ours), Ok(mut svelte)) => {
                    crate::oracle_dialect::normalize_oracle_dialect(&mut svelte);
                    ours == svelte
                }
                _ => false,
            };
        if same {
            return Err(
                "expected_ours.json and expected_svelte.json are the same AST (key order aside).\n\
                The divergence pattern is only for when our parser differs from the canonical parser's.\n\
                If the ASTs match, use the standard expected.json pattern instead:\n\
                1. Remove _svelte_divergence suffix from directory name\n\
                2. Delete expected_ours.json and expected_svelte.json\n\
                3. Run: npm run fixtures:update:parsed -- <pattern>"
                    .to_string(),
            );
        }
    } else if is_svelte_divergence_dir {
        // S12-rev: Svelte divergence dir MUST have expected_ours.json + expected_svelte.json
        return Err(format!(
            "Directory '{dir_name}' has '_svelte_divergence' suffix but lacks required files.\n\
            Svelte divergence directories MUST have both:\n\
            - expected_ours.json (our parser's AST)\n\
            - expected_svelte.json (the canonical parser's AST)\n\
            Either add these files or remove the '_svelte_divergence' suffix from the directory name."
        ));
    } else {
        // Standard pattern: expected.json (required)
        if !has_expected {
            return Err("Missing expected.json (required for parser tests).\n\
                Run: npm run fixtures:update:parsed"
                .to_string());
        }
    }

    let input_content = read_file(&fixture.input_path())?;

    // Check output_prettier file (if it exists)
    let output_prettier_path = fixture.output_prettier_path();
    let output_prettier_filename = fixture.output_prettier_filename();
    if output_prettier_path.exists() {
        let output_prettier_content = read_file(&output_prettier_path)?;

        // Must differ from input (no dead files)
        if output_prettier_content == input_content {
            return Err(format!(
                "{output_prettier_filename} is identical to {} (should be deleted if identical).\n\
                {output_prettier_filename} only exists when prettier formats {} differently.",
                fixture.input_file, fixture.input_file
            ));
        }

        // Note: output_prettier validation is handled by validation/phases.rs
        // (see validate_formatter_prettier function)
    }

    // audit_signature.txt is only meaningful alongside output_prettier.*
    // (it captures prettier's chain from there). Reject orphans.
    let audit_signature_path = fixture.audit_signature_path();
    if audit_signature_path.exists() && !output_prettier_path.exists() {
        return Err(format!(
            "{AUDIT_SIGNATURE_FILENAME} exists without {output_prettier_filename}.\n\
            The audit signature pins prettier's multi-pass chain anchored at output_prettier.*\n\
            and only applies when that file exists. Either:\n\
            - Generate {output_prettier_filename} (run: npm run fixtures:update:formatted), or\n\
            - Delete {AUDIT_SIGNATURE_FILENAME} if no longer relevant."
        ));
    }

    // S21: a per-variant signature pins the chain anchored at its same-suffix
    // `unformatted_ours_*` source. Without that source it pins nothing, and the N12
    // check would silently skip it.
    for signature_name in &files.audit_signature_variant {
        let Some(suffix) = audit_signature_variant_suffix(signature_name) else {
            continue;
        };
        let source = unformatted_ours_filename(suffix, input_ext);
        if !fixture_dir.join(&source).exists() {
            return Err(format!(
                "{signature_name} has no {source}.\n\
                A per-variant signature pins prettier's chain anchored at the same-suffix\n\
                unformatted_ours_* source; without it the file pins nothing. Either:\n\
                - Add {source}, or\n\
                - Delete {signature_name} (run: npm run fixtures:update:formatted)."
            ));
        }
    }

    // S24: a variant parse pin names the sibling variant it holds the canonical AST of.
    // Without that file it pins nothing, and P4 would silently skip it. An
    // `input_invalid_*` sibling is no anchor either: the pin claims an AST both parsers
    // produce, and that file's claim is that neither does.
    for ExpectedVariantPin { pin, variant } in &files.expected_variant {
        if variant.starts_with("input_invalid_") || !fixture_dir.join(variant).exists() {
            return Err(format!(
                "{pin} has no {variant} to pin.\n\
                A variant parse pin holds the canonical parser's AST of the same-stem variant\n\
                file (P4); without a parseable one it pins nothing. Either:\n\
                - Add {variant} (a variant both parsers accept), then run:\n\
                  npm run fixtures:update:parsed, or\n\
                - Delete {pin}."
            ));
        }
    }

    // S22: an intermediate pins one unstable prettier form. Two of them holding the
    // same bytes is one claim written twice: the second suffix's chain passes through
    // a form its twin already pins, so nothing is asserted that deleting the copy
    // would lose — while the file count reads as two distinct chains. All three
    // families share the check, since they differ only in where the chain lands.
    let mut intermediate_contents: Vec<(&String, String)> = Vec::new();
    for name in files
        .prettier_intermediate
        .iter()
        .chain(&files.prettier_intermediate_to_variant)
        .chain(&files.prettier_intermediate_to_divergent_variant)
    {
        let content = read_file(&fixture_dir.join(name))?;
        if let Some((twin, _)) = intermediate_contents
            .iter()
            .find(|(_, seen)| *seen == content)
        {
            return Err(format!(
                "{name} is byte-identical to {twin}.\n\
                Each prettier_intermediate*_* file pins ONE unstable prettier form; two copies\n\
                of the same form pin one chain twice, so the second asserts nothing its twin\n\
                does not. Either:\n\
                - Fold the two unformatted_ours_* sources into one variant (their prettier\n\
                  chains are the same chain), or\n\
                - Give one source an authoring prettier's first pass answers differently,\n\
                then run: npm run fixtures:update:formatted"
            ));
        }
        intermediate_contents.push((name, content));
    }

    // S19: the two prettier no-oracle markers make incompatible claims and cannot
    // coexist — prettier either throws on the input or formats it forever without
    // a fixed point, never both.
    if files.prettier_nonconvergent && files.prettier_rejects {
        return Err(format!(
            "{PRETTIER_NONCONVERGENT_FILENAME} and {PRETTIER_REJECTS_FILENAME} cannot coexist.\n\
            They make incompatible claims: non-convergence means prettier formats the input\n\
            forever without a fixed point, while rejection means prettier throws on it.\n\
            Keep exactly one."
        ));
    }

    // S18/S19: a prettier no-oracle marker (prettier_nonconvergent.txt — no fixed
    // point; prettier_rejects.txt — prettier throws) contradicts every
    // prettier-anchored claim file. There is no canonical prettier output to record
    // (output_prettier.*), no stable form to preserve (prettier_variant_*/variant_*/
    // divergent_variant_*), and nothing prettier can normalize a variant to (unformatted_*/
    // unformatted_prettier_*/prettier_intermediate_*). unformatted_ours_* stays
    // allowed: it claims only OUR formatter's normalization.
    if files.prettier_nonconvergent || files.prettier_rejects {
        let marker = if files.prettier_rejects {
            PRETTIER_REJECTS_FILENAME
        } else {
            PRETTIER_NONCONVERGENT_FILENAME
        };
        let mut conflicts = Vec::new();
        if output_prettier_path.exists() {
            conflicts.push(output_prettier_filename.to_string());
        }
        for name in files
            .unformatted
            .iter()
            .chain(&files.unformatted_prettier)
            .chain(&files.prettier_variant)
            .chain(&files.variant)
            .chain(&files.divergent_variant)
            .chain(&files.prettier_intermediate)
            .chain(&files.prettier_intermediate_to_variant)
            .chain(&files.prettier_intermediate_to_divergent_variant)
            .chain(&files.audit_signature_variant)
        {
            conflicts.push(name.clone());
        }
        if !conflicts.is_empty() {
            return Err(format!(
                "{marker} cannot coexist with prettier-claim files.\n\
                The marker asserts prettier cannot serve as an oracle on this input, so no\n\
                prettier-anchored claim (output_prettier.*, prettier_variant_*, variant_*,\n\
                divergent_variant_*, unformatted_*, unformatted_prettier_*, prettier_intermediate_*,\n\
                audit_signature_<suffix>.txt) is expressible.\n\
                Conflicting file(s): {}\n\
                Either delete the marker (if prettier can format input now) or remove the claim files.",
                conflicts.join(", ")
            ));
        }
    }

    // Check unformatted_* variants are not identical to input
    for variant_name in &files.unformatted {
        let variant_path = fixture_dir.join(variant_name);
        let variant_content = read_file(&variant_path)?;

        if variant_content == input_content {
            return Err(format!(
                "unformatted_*{input_ext} variant '{variant_name}' is identical to {} (should be different for testing normalization)",
                fixture.input_file
            ));
        }
    }

    // Check prettier_variant_* variants, collecting contents for the
    // variant_* cross-check below
    let mut prettier_variant_contents: Vec<(String, String)> = Vec::new();
    for variant_name in &files.prettier_variant {
        let variant_path = fixture_dir.join(variant_name);
        let variant_content = read_file(&variant_path)?;

        // Rule 3: Must differ from input
        if variant_content == input_content {
            return Err(format!(
                "prettier_variant_*{input_ext} variant '{variant_name}' is identical to {} (should demonstrate a prettier variant)",
                fixture.input_file
            ));
        }
        prettier_variant_contents.push((variant_name.clone(), variant_content));
    }

    // Check variant_* variants, collecting contents for the divergent_variant_* cross-check
    let mut variant_contents: Vec<(String, String)> = Vec::new();
    for variant_name in &files.variant {
        let variant_path = fixture_dir.join(variant_name);
        let variant_content = read_file(&variant_path)?;

        // Must differ from input
        if variant_content == input_content {
            return Err(format!(
                "variant_*{input_ext} variant '{variant_name}' is identical to {} (should be a distinct stable form)",
                fixture.input_file
            ));
        }

        // Must differ from all prettier_variant_* files
        for (pv_name, pv_content) in &prettier_variant_contents {
            if variant_content == *pv_content {
                return Err(format!(
                    "variant_*{input_ext} variant '{variant_name}' is identical to prettier_variant file '{pv_name}'.\n\
                    variant_* files must have distinct content from prettier_variant_* files.\n\
                    If our formatter normalizes this to input, use prettier_variant_* instead."
                ));
            }
        }
        variant_contents.push((variant_name.clone(), variant_content));
    }

    // Check divergent_variant_* forms (prettier keeps V, ours rewrites V to a third form)
    for tw_name in &files.divergent_variant {
        let tw_path = fixture_dir.join(tw_name);
        let tw_content = read_file(&tw_path)?;

        // Must differ from input (else ours would be collapsing to input — a
        // prettier_variant_*, not a divergent-variant form)
        if tw_content == input_content {
            return Err(format!(
                "divergent_variant_*{input_ext} form '{tw_name}' is identical to {} (a divergent_variant form must be a distinct stable form)",
                fixture.input_file
            ));
        }

        // Must differ from every prettier_variant_* and variant_* file — the three
        // stable forms (input, this V, ours(V)) are what make it divergent_variant; if V
        // coincides with a documented variant, one of the two is misclassified.
        for (pv_name, pv_content) in &prettier_variant_contents {
            if tw_content == *pv_content {
                return Err(format!(
                    "divergent_variant_*{input_ext} form '{tw_name}' is identical to prettier_variant file '{pv_name}'.\n\
                    A divergent_variant_* form must be distinct from prettier_variant_* files."
                ));
            }
        }
        for (v_name, v_content) in &variant_contents {
            if tw_content == *v_content {
                return Err(format!(
                    "divergent_variant_*{input_ext} form '{tw_name}' is identical to variant file '{v_name}'.\n\
                    A divergent_variant_* form must be distinct from variant_* files."
                ));
            }
        }
    }

    // S8: Check directory naming - prettier divergence suffix required when prettier validation should be skipped
    let has_prettier_variant_files = !files.prettier_variant.is_empty();
    let has_variant_files = !files.variant.is_empty();
    let has_divergent_variant_files = !files.divergent_variant.is_empty();
    let has_output_prettier = output_prettier_path.exists();

    // Divergence documentation: files that show what prettier produces
    // (unformatted_ours_* tests OUR formatter, doesn't document prettier's output).
    // divergent_variant_* pins a prettier-stable form our formatter rewrites, so it counts.
    let has_divergence_documentation = has_output_prettier
        || has_prettier_variant_files
        || has_variant_files
        || has_divergent_variant_files;

    let has_prettier_intermediate_files = !files.prettier_intermediate.is_empty();
    let has_prettier_intermediate_to_variant_files =
        !files.prettier_intermediate_to_variant.is_empty();
    let has_prettier_intermediate_to_divergent_variant_files =
        !files.prettier_intermediate_to_divergent_variant.is_empty();

    // Prettier divergence suffix is required when ANY prettier divergence files exist
    let needs_prettier_divergence_suffix = has_output_prettier
        || has_prettier_variant_files
        || has_variant_files
        || has_divergent_variant_files
        || !files.unformatted_ours.is_empty()
        || !files.unformatted_prettier.is_empty()
        || has_prettier_intermediate_files
        || has_prettier_intermediate_to_variant_files
        || has_prettier_intermediate_to_divergent_variant_files
        || files.prettier_nonconvergent
        || files.prettier_rejects;

    if needs_prettier_divergence_suffix && !is_prettier_divergence_dir {
        let mut reasons = Vec::new();
        if has_output_prettier {
            reasons.push(output_prettier_filename.to_string());
        }
        if has_prettier_variant_files {
            reasons.push(format!(
                "{} prettier_variant_*{} file(s)",
                files.prettier_variant.len(),
                input_ext
            ));
        }
        if has_variant_files {
            reasons.push(format!(
                "{} variant_*{} file(s)",
                files.variant.len(),
                input_ext
            ));
        }
        if has_divergent_variant_files {
            reasons.push(format!(
                "{} divergent_variant_*{} file(s)",
                files.divergent_variant.len(),
                input_ext
            ));
        }
        if !files.unformatted_ours.is_empty() {
            reasons.push(format!(
                "{} unformatted_ours_*{} file(s)",
                files.unformatted_ours.len(),
                input_ext
            ));
        }
        if has_prettier_intermediate_files {
            reasons.push(format!(
                "{} prettier_intermediate_*{} file(s)",
                files.prettier_intermediate.len(),
                input_ext
            ));
        }
        if has_prettier_intermediate_to_variant_files {
            reasons.push(format!(
                "{} prettier_intermediate_to_variant_*{} file(s)",
                files.prettier_intermediate_to_variant.len(),
                input_ext
            ));
        }
        if has_prettier_intermediate_to_divergent_variant_files {
            reasons.push(format!(
                "{} prettier_intermediate_to_divergent_variant_*{} file(s)",
                files.prettier_intermediate_to_divergent_variant.len(),
                input_ext
            ));
        }
        if !files.unformatted_prettier.is_empty() {
            reasons.push(format!(
                "{} unformatted_prettier_*{} file(s)",
                files.unformatted_prettier.len(),
                input_ext
            ));
        }
        if files.prettier_nonconvergent {
            reasons.push(PRETTIER_NONCONVERGENT_FILENAME.to_string());
        }
        if files.prettier_rejects {
            reasons.push(PRETTIER_REJECTS_FILENAME.to_string());
        }
        let reason = reasons.join(" and ");

        // Use determine_required_suffix to suggest the correct suffix
        let suggested_suffix = determine_required_suffix(
            has_expected_ours,
            has_expected_svelte,
            has_output_prettier,
            has_prettier_variant_files,
            !files.unformatted_ours.is_empty(),
            has_variant_files,
            has_divergent_variant_files,
        )
        .unwrap_or("_prettier_divergence");

        // Build specific suggestions based on what files are causing the issue
        let base_dir_name = dir_name
            .trim_end_matches("_svelte_divergence")
            .trim_end_matches("_prettier_divergence");

        let mut suggestions = vec![format!(
            "Rename directory to '{base_dir_name}{suggested_suffix}' (keeps prettier validation skipped)"
        )];

        // If the only issue is unformatted_ours_* files, offer the rename alternative
        if !files.unformatted_ours.is_empty() && !has_output_prettier && !has_prettier_variant_files
        {
            let file_renames: Vec<String> = files
                .unformatted_ours
                .iter()
                .map(|f| {
                    let new_name = f.replace("unformatted_ours_", "unformatted_");
                    format!("  {f} → {new_name}")
                })
                .collect();
            suggestions.push(format!(
                "Rename file(s) to enable prettier validation:\n{}",
                file_renames.join("\n")
            ));
        }

        return Err(format!(
            "Directory name must end with '{suggested_suffix}' when prettier validation should be skipped.\n\
            Found {reason} but directory '{dir_name}' lacks the suffix.\n\n\
            Options:\n\
            - {}\n\n\
            The 'unformatted_ours_*' naming skips prettier validation, which requires the divergence suffix.\n\
            Use 'unformatted_*' (without 'ours') if both formatters should validate the file.",
            suggestions.join("\n- ")
        ));
    }

    // S8-rev: Prettier divergence dir MUST document the divergence
    // Acceptable documentation:
    // - output_prettier.* (shows prettier formats input differently)
    // - prettier_variant_*.* (shows prettier's stable variants)
    // - variant_*.* (shows dual-stable forms)
    // - divergent_variant_*.* (shows a prettier-stable form our formatter rewrites to a third form)
    // - unformatted_ours_*.* + README.md (for normalization divergence where prettier(input)==input)
    let readme_path = fixture_dir.join("README.md");
    let has_readme = readme_path.exists();
    let has_unformatted_ours = !files.unformatted_ours.is_empty();

    // unformatted_ours_* + README is acceptable when prettier(input) == input
    // (divergence is about normalization behavior, not formatting the canonical input)
    let has_normalization_divergence_docs = has_unformatted_ours && has_readme;
    // A prettier no-oracle marker + README documents the divergence: either
    // "prettier has no fixed point" (F5) or "prettier rejects this input" (F6).
    // In both cases there is no prettier output file to record.
    let has_no_oracle_docs = (files.prettier_nonconvergent || files.prettier_rejects) && has_readme;
    let has_any_divergence_docs =
        has_divergence_documentation || has_normalization_divergence_docs || has_no_oracle_docs;

    if !has_any_divergence_docs && is_prettier_divergence_dir {
        // For pure _prettier_divergence dirs (not combined with _svelte)
        if !is_svelte_divergence_dir && dir_name.ends_with("_prettier_divergence") {
            return Err(format!(
                "Directory '{dir_name}' claims prettier divergence but lacks documentation.\n\
                The '_prettier_divergence' suffix means we differ from Prettier - that claim must be documented.\n\n\
                Required: Add one of these:\n\
                - {output_prettier_filename} (if prettier formats input differently)\n\
                - prettier_variant_*{input_ext} files (if prettier has stable variants our formatter normalizes)\n\
                - variant_*{input_ext} files (if both formatters keep the form stable)\n\
                - divergent_variant_*{input_ext} files (if prettier keeps the form but our formatter rewrites it to a third stable form)\n\
                - unformatted_ours_*{input_ext} files + README.md (if divergence is about normalization)\n\
                - {PRETTIER_NONCONVERGENT_FILENAME} + README.md (if prettier never reaches a fixed point)\n\
                - {PRETTIER_REJECTS_FILENAME} + README.md (if prettier throws on the input)"
            ));
        }
        // For combined _svelte_prettier_divergence dirs
        if is_svelte_divergence_dir && dir_name.ends_with("_svelte_prettier_divergence") {
            return Err(format!(
                "Directory '{dir_name}' claims both parser AND formatter divergence.\n\
                Parser divergence is documented (expected_ours.json + expected_svelte.json).\n\
                Formatter divergence is NOT documented.\n\n\
                Either:\n\
                - Add {output_prettier_filename} or prettier_variant_*{input_ext} or variant_*{input_ext} or divergent_variant_*{input_ext} to document formatter divergence, OR\n\
                - Add unformatted_ours_*{input_ext} + README.md for normalization divergence, OR\n\
                - Add {PRETTIER_NONCONVERGENT_FILENAME} + README.md if prettier never reaches a fixed point, OR\n\
                - Add {PRETTIER_REJECTS_FILENAME} + README.md if prettier throws on the input, OR\n\
                - Rename to '{}_svelte_divergence' if there's no formatter divergence",
                dir_name.trim_end_matches("_svelte_prettier_divergence")
            ));
        }
    }

    // S9: Prettier divergence directories with output_prettier.* CANNOT have unformatted_* files.
    // There prettier(input) != input, so prettier can never normalize a variant to input —
    // use unformatted_prettier_* (→ output_prettier) or unformatted_ours_* instead.
    // Without output_prettier.*, input is prettier-stable (F3), so unformatted_* is
    // meaningful and N3 validates it.
    if is_prettier_divergence_dir && has_output_prettier && !files.unformatted.is_empty() {
        let renamed_files = files
            .unformatted
            .iter()
            .map(|f| {
                format!(
                    "  {} → {}",
                    f,
                    f.replace("unformatted_", "unformatted_ours_")
                )
            })
            .collect::<Vec<_>>()
            .join("\n");

        return Err(format!(
            "Directory with prettier divergence suffix and {output_prettier_filename} cannot have unformatted_*{input_ext} files.\n\
            Found {} unformatted_*{input_ext} file(s) in directory '{}'.\n\
            Prettier formats input differently here, so it can never normalize these variants to input.\n\
            \n\
            Choose one solution:\n\
            \n\
            Option 1: Rename files to unformatted_ours_*{input_ext} (if only our formatter normalizes them to input)\n\
            {}\n\
            \n\
            Option 2: Rename files to unformatted_prettier_*{input_ext} (if prettier normalizes them to {output_prettier_filename})",
            files.unformatted.len(),
            dir_name,
            renamed_files,
        ));
    }

    // Check unformatted_ours_* variants
    for variant_name in &files.unformatted_ours {
        let variant_path = fixture_dir.join(variant_name);
        let variant_content = read_file(&variant_path)?;

        // Must differ from input
        if variant_content == input_content {
            return Err(format!(
                "unformatted_ours_*{input_ext} variant '{variant_name}' is identical to {} (should be different for testing normalization)",
                fixture.input_file
            ));
        }
    }

    // Check unformatted_prettier_* variants
    // These require output_prettier.* to exist (they normalize to prettier's output)
    if !files.unformatted_prettier.is_empty() && !has_output_prettier {
        return Err(format!(
            "unformatted_prettier_*{input_ext} files require {} to exist.\n\
            Found {} unformatted_prettier_*{input_ext} file(s) but no {}.\n\
            These files test that prettier normalizes to its canonical output.\n\
            Either:\n\
            - Add {} (run: npm run fixtures:update:formatted), OR\n\
            - Remove unformatted_prettier_*{input_ext} files",
            output_prettier_filename,
            files.unformatted_prettier.len(),
            output_prettier_filename,
            output_prettier_filename,
        ));
    }

    for variant_name in &files.unformatted_prettier {
        let variant_path = fixture_dir.join(variant_name);
        let variant_content = read_file(&variant_path)?;

        // Must differ from input
        if variant_content == input_content {
            return Err(format!(
                "unformatted_prettier_*{input_ext} variant '{variant_name}' is identical to {} (should be different for testing normalization)",
                fixture.input_file
            ));
        }
    }

    Ok(())
}

/// D1: the README every divergence owes its reader — reported **without**
/// short-circuiting the claim phases.
///
/// Split out of [`validate_fixture_structure`] deliberately. It is the one rule in the
/// S/D set that says nothing about the fixture's FILE SET, so it cannot make a
/// downstream phase unreadable — and the structure gate is fail-fast, returning before
/// any claim is checked. Left inside it, a missing README **suppressed the claim
/// validation of the very files that made the README necessary**: a
/// `prettier_variant_*` whose N2 claim was false (tsv holds the form stable, so it is a
/// dual-stable `variant_*`) reported only "README.md required", and the wrong marker —
/// a divergence that is not the one that exists — stayed invisible until someone added
/// the README and ran again. The gate still fails on a missing README; what changed is
/// that it no longer hides what else is wrong.
///
/// Both spellings of the rule live here, so the tsv_rejects branch cannot drift: that
/// fixture's whole claim is two live checks ([`super::phases::validate_tsv_rejects`] and
/// its canonical sibling), which the same early return was hiding.
pub(super) fn validate_divergence_readme(
    fixture: &Fixture,
    files: &FixtureFiles,
) -> Option<String> {
    if fixture.path.join("README.md").exists() {
        return None;
    }

    // A tsv_rejects fixture is always a divergence, and its README carries the
    // conformance back-link the audit enforces.
    if files.tsv_rejects {
        return Some(format!(
            "{TSV_REJECTS_FILENAME} fixture requires a README.md documenting the divergence\n\
            (why tsv rejects while the canonical parser accepts), with a back-link to\n\
            docs/conformance_svelte.md."
        ));
    }

    let input_ext = fixture.input_type().extension();
    let output_prettier_filename = fixture.output_prettier_filename();

    // Each divergence kind is listed ONCE — the gate is "did any of them fire", i.e.
    // `!reasons.is_empty()`, so the condition and the line naming it cannot drift apart.
    // Stated as two lists (a disjunction, then a matching `if` per arm) they could, and
    // the way that fails is silent both ways round: a kind added to the disjunction but
    // not the message reports "This fixture has:" and lists nothing, and one added to the
    // message but not the disjunction never reports at all. `bool::then` keeps the arms
    // lazy, so the common no-README, no-divergence fixture formats none of them.
    let reasons: Vec<String> = [
        (fixture.expected_ours_path().exists() && fixture.expected_svelte_path().exists())
            .then(|| "- Parser divergence (expected_ours.json + expected_svelte.json)".to_string()),
        fixture
            .output_prettier_path()
            .exists()
            .then(|| format!("- Formatter divergence ({output_prettier_filename})")),
        (!files.prettier_variant.is_empty())
            .then(|| format!("- Prettier variants (prettier_variant_*{input_ext})")),
        (!files.variant.is_empty())
            .then(|| format!("- Prettier stable variants (variant_*{input_ext})")),
        (!files.divergent_variant.is_empty())
            .then(|| format!("- Divergent-variant forms (divergent_variant_*{input_ext})")),
        (!files.prettier_intermediate.is_empty())
            .then(|| format!("- Prettier intermediate (prettier_intermediate_*{input_ext})")),
        (!files.prettier_intermediate_to_variant.is_empty()).then(|| {
            format!(
                "- Prettier intermediate to variant (prettier_intermediate_to_variant_*{input_ext})"
            )
        }),
        (!files.prettier_intermediate_to_divergent_variant.is_empty()).then(|| {
            format!(
                "- Prettier intermediate to divergent variant (prettier_intermediate_to_divergent_variant_*{input_ext})"
            )
        }),
        files
            .prettier_nonconvergent
            .then(|| format!("- Prettier non-convergence ({PRETTIER_NONCONVERGENT_FILENAME})")),
        files
            .prettier_rejects
            .then(|| format!("- Prettier rejection ({PRETTIER_REJECTS_FILENAME})")),
    ]
    .into_iter()
    .flatten()
    .collect();

    if reasons.is_empty() {
        return None;
    }

    Some(format!(
        "README.md required when quirks/divergences exist.\n\
        This fixture has:\n\
        {}\n\
        README.md should document WHY we differ and provide context.\n\
        See docs/fixture_overview.md for README requirements.",
        reasons.join("\n")
    ))
}

/// S20: structure rules for a `tsv_rejects.txt` fixture — tsv over-rejects an
/// input the canonical parser accepts.
///
/// tsv produces no AST and the fixture makes no formatting claim, so its layout is
/// unlike every other fixture: a `_svelte_divergence` dir with `expected_svelte.json`
/// (the canonical AST) + README + the marker, and nothing else. This validates that
/// shape and is the sole structure check for such fixtures (called before the normal
/// expected_ours/expected_svelte pairing rules, which don't apply).
fn validate_tsv_rejects_structure(
    fixture: &Fixture,
    files: &FixtureFiles,
    dir_name: &str,
    has_expected: bool,
    has_expected_ours: bool,
    has_expected_svelte: bool,
) -> Result<(), String> {
    // Exactly the pure `_svelte_divergence` suffix — not the combined
    // `_svelte_prettier_divergence` (there is no prettier claim here).
    if !dir_name.ends_with("_svelte_divergence") {
        return Err(format!(
            "{TSV_REJECTS_FILENAME} requires the '_svelte_divergence' suffix.\n\
            The marker asserts tsv over-rejects an input the canonical (Svelte/acorn)\n\
            parser accepts. Rename directory '{dir_name}' to end with '_svelte_divergence'."
        ));
    }

    // expected_svelte.json required — the canonical AST is the self-heal oracle.
    if !has_expected_svelte {
        return Err(format!(
            "{TSV_REJECTS_FILENAME} fixture is missing expected_svelte.json (the canonical AST).\n\
            The canonical parser must accept this input; run: npm run fixtures:update:parsed"
        ));
    }

    // A dead-divergence guard: expected_svelte.json holding the parse-failure marker
    // means the canonical parser rejects too — both agree, so this belongs as an
    // input_invalid_* fixture, not a tsv_rejects divergence.
    let expected_svelte_content = read_file(&fixture.expected_svelte_path())?;
    if expected_svelte_content == EXPECTED_SVELTE_ERROR_JSON {
        return Err(format!(
            "{TSV_REJECTS_FILENAME} fixture's expected_svelte.json records a canonical parse failure.\n\
            A tsv_rejects fixture requires the canonical parser to ACCEPT the input (tsv over-rejects).\n\
            If both parsers reject it, convert to an input_invalid_* fixture instead."
        ));
    }

    // expected.json / expected_ours.json forbidden — tsv produces no AST.
    if has_expected || has_expected_ours {
        return Err(format!(
            "{TSV_REJECTS_FILENAME} fixture cannot have expected.json or expected_ours.json.\n\
            tsv rejects this input, so it produces no AST — only expected_svelte.json (the\n\
            canonical parser's AST) is meaningful. Remove the tsv-side expected file(s)."
        ));
    }

    // The README this fixture also owes (D1) is checked by
    // `validate_divergence_readme`, outside this fail-fast gate.

    // Mutually exclusive with the prettier no-oracle markers.
    if files.prettier_rejects || files.prettier_nonconvergent {
        return Err(format!(
            "{TSV_REJECTS_FILENAME} cannot coexist with {PRETTIER_REJECTS_FILENAME} or {PRETTIER_NONCONVERGENT_FILENAME}.\n\
            A tsv-rejects fixture makes no prettier claim; keep only the tsv_rejects marker."
        ));
    }

    // Mutually exclusive with every format-claim file, audit_signature.txt, and
    // input_invalid_* — the fixture makes no formatting claim (tsv can't format its
    // input) and no both-reject claim (the canonical parser accepts it).
    let mut conflicts: Vec<String> = Vec::new();
    if fixture.output_prettier_path().exists() {
        conflicts.push(fixture.output_prettier_filename().to_string());
    }
    if fixture.audit_signature_path().exists() {
        conflicts.push(AUDIT_SIGNATURE_FILENAME.to_string());
    }
    for name in files
        .unformatted
        .iter()
        .chain(&files.unformatted_ours)
        .chain(&files.unformatted_prettier)
        .chain(&files.prettier_variant)
        .chain(&files.variant)
        .chain(&files.divergent_variant)
        .chain(&files.prettier_intermediate)
        .chain(&files.prettier_intermediate_to_variant)
        .chain(&files.prettier_intermediate_to_divergent_variant)
        .chain(&files.input_invalid)
        .chain(&files.audit_signature_variant)
    {
        conflicts.push(name.clone());
    }
    if !conflicts.is_empty() {
        return Err(format!(
            "{TSV_REJECTS_FILENAME} cannot coexist with format-claim or input_invalid_* files.\n\
            tsv rejects this input (no formatting claim), and the canonical parser accepts it\n\
            (not a both-reject input_invalid_* case).\n\
            Conflicting file(s): {}",
            conflicts.join(", ")
        ));
    }

    Ok(())
}
