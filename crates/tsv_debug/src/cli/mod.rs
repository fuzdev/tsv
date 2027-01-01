pub mod commands;

use argh::FromArgs;
#[cfg(feature = "_internal_comment_check")]
use commands::blank_audit::BlankAuditCommand;
#[cfg(feature = "_internal_comment_check")]
use commands::comment_audit::CommentAuditCommand;
#[cfg(feature = "_internal_comment_check")]
use commands::gap_audit::GapAuditCommand;
#[cfg(feature = "_internal_comment_check")]
use commands::ignore_audit::IgnoreAuditCommand;
#[cfg(feature = "_internal_swallow_check")]
use commands::swallow_audit::SwallowAuditCommand;
use commands::tsc_conformance::TscConformanceCommand;
use commands::width_audit::WidthAuditCommand;
use commands::{
    arena_stats::ArenaStatsCommand, ast_census::AstCensusCommand,
    ast_demand_census::AstDemandCensusCommand, ast_diff::AstDiffCommand,
    authoring_audit::AuthoringAuditCommand, binding_audit::BindingAuditCommand,
    buffer_sizes::BufferSizesCommand, build_fanout_audit::BuildFanoutAuditCommand,
    build_visit_census::BuildVisitCensusCommand, canonical_compile::CanonicalCompileCommand,
    canonical_parse::CanonicalParseCommand, canonicalize_audit::CanonicalizeAuditCommand,
    census_audit::CensusAuditCommand, check::CheckCommand, compare::CompareCommand,
    compile_compare::CompileCompareCommand,
    compile_conformance_audit::CompileConformanceAuditCommand,
    compile_corpus_compare::CompileCorpusCompareCommand,
    compile_fixture_init::CompileFixtureInitCommand,
    compile_fixtures_validate::CompileFixturesValidateCommand, compile_fuzz::CompileFuzzCommand,
    compile_parity::CompileParityCommand, compile_profile::CompileProfileCommand,
    conformance_audit::ConformanceAuditCommand, erase_comment_census::EraseCommentCensusCommand,
    fabrication_audit::FabricationAuditCommand, fixture_init::FixtureInitCommand,
    fixtures_audit::FixturesAuditCommand, fixtures_update::FixturesUpdateCommand,
    fixtures_update_formatted::FixturesUpdateFormattedCommand,
    fixtures_update_parsed::FixturesUpdateParsedCommand,
    fixtures_validate::FixturesValidateCommand, format_prettier::FormatPrettierCommand,
    fuzz::FuzzCommand, imports::ImportsCommand,
    imports_fixtures_update::ImportsFixturesUpdateCommand,
    imports_fixtures_validate::ImportsFixturesValidateCommand, json_profile::JsonProfileCommand,
    lex_diff::LexDiffCommand, line_width::LineWidthCommand, loc_wires::LocWiresCommand,
    metrics::MetricsCommand, neutrality_audit::NeutralityAuditCommand,
    paren_audit::ParenAuditCommand, profile::ProfileCommand, razor_audit::RazorAuditCommand,
    render_audit::RenderAuditCommand, render_compare::RenderCompareCommand,
    roundtrip_audit::RoundtripAuditCommand, scan_audit::ScanAuditCommand,
    schema_audit::SchemaAuditCommand, strip::StripCommand,
    strip_fixtures_validate::StripFixturesValidateCommand, tape::TapeCommand,
    test262::Test262Command, ts_fixture_audit::TsFixtureAuditCommand, type_sizes::TypeSizesCommand,
    variant_audit::VariantAuditCommand,
};

/// A command failure, carrying the process exit code up to the single exit
/// point in `main`.
///
/// Commands print their own diagnostics where the failure happens; this only
/// carries the resulting code, so exit policy lives in one place instead of the
/// scattered `std::process::exit` calls it replaces. The codes are a stable
/// contract: success is `Ok(())` (exit `0`), `Failed` is exit `1` (a reported
/// error), and `TaskPanic` is exit `2` (a spawned task panicked while joining —
/// a distinct failure class).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliError {
    /// A failure the command already reported — exit code 1. Also carries the
    /// `compile_compare` "real difference found" outcome (a reported non-match).
    Failed,
    /// A spawned task panicked while being joined — exit code 2.
    TaskPanic,
    /// A hard error distinct from a reported difference — exit code 2. Used by
    /// `compile_compare` for compile/canonicalize failures and the still-unimplemented
    /// tsv side, so its `0` parity / `1` diff / `2` error contract stays intact.
    Errored,
}

impl CliError {
    /// The process exit code for this failure.
    #[must_use]
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Failed => 1,
            Self::TaskPanic | Self::Errored => 2,
        }
    }
}

/// tsv_debug — internal debugging tools (fixtures, comparisons, conformance).
#[derive(FromArgs, Debug)]
pub struct TopLevel {
    #[argh(subcommand)]
    pub nested: Subcommand,
}

#[derive(FromArgs, Debug)]
#[argh(subcommand)]
pub enum Subcommand {
    Check(CheckCommand),
    ArenaStats(ArenaStatsCommand),
    AstCensus(AstCensusCommand),
    AstDemandCensus(AstDemandCensusCommand),
    AuthoringAudit(AuthoringAuditCommand),
    BindingAudit(BindingAuditCommand),
    BufferSizes(BufferSizesCommand),
    BuildFanoutAudit(BuildFanoutAuditCommand),
    BuildVisitCensus(BuildVisitCensusCommand),
    // Requires the `_internal_comment_check` feature so default builds keep the comment ledger's
    // registration + record hooks compiled out (production-shaped profiles); the
    // `comments:audit` task passes it.
    #[cfg(feature = "_internal_comment_check")]
    CommentAudit(CommentAuditCommand),
    // Same `_internal_comment_check` gate as `CommentAudit` — it drives the same ledger; the
    // `gaps:audit` task passes the feature.
    #[cfg(feature = "_internal_comment_check")]
    GapAudit(GapAuditCommand),
    // Same `_internal_comment_check` gate — the blank-injection audit drives the ledger for its
    // ledger-clean invariant; the `blanks:audit` task passes the feature.
    #[cfg(feature = "_internal_comment_check")]
    BlankAudit(BlankAuditCommand),
    // Same `_internal_comment_check` gate — the ignore-directive audit drives the ledger via
    // `pristine_format`; the `ignore:audit` task passes the feature.
    #[cfg(feature = "_internal_comment_check")]
    IgnoreAudit(IgnoreAuditCommand),
    // The fourth ratchet audit, grouped with the three above — but ungated: it formats each
    // seed as authored and compares blank runs, so it drives neither the ledger nor any other
    // instrumentation seam.
    FabricationAudit(FabricationAuditCommand),
    // The comment census — also a pristine-format ratchet and also ungated: its whole design
    // is lexing comment trivia off raw text, independent of the ledger and the parser's
    // comment carrying.
    CensusAudit(CensusAuditCommand),
    Compare(CompareCommand),
    ConformanceAudit(ConformanceAuditCommand),
    AstDiff(AstDiffCommand),
    LineWidth(LineWidthCommand),
    LocWires(LocWiresCommand),
    CanonicalParse(CanonicalParseCommand),
    CanonicalCompile(CanonicalCompileCommand),
    CanonicalizeAudit(CanonicalizeAuditCommand),
    CompileCompare(CompileCompareCommand),
    CompileConformanceAudit(CompileConformanceAuditCommand),
    CompileCorpusCompare(CompileCorpusCompareCommand),
    CompileFixtureInit(CompileFixtureInitCommand),
    CompileFuzz(CompileFuzzCommand),
    CompileParity(CompileParityCommand),
    CompileFixturesValidate(CompileFixturesValidateCommand),
    CompileProfile(CompileProfileCommand),
    EraseCommentCensus(EraseCommentCensusCommand),
    FormatPrettier(FormatPrettierCommand),
    Fuzz(FuzzCommand),
    FixtureInit(FixtureInitCommand),
    FixturesUpdate(FixturesUpdateCommand),
    FixturesUpdateParsed(FixturesUpdateParsedCommand),
    FixturesUpdateFormatted(FixturesUpdateFormattedCommand),
    FixturesValidate(FixturesValidateCommand),
    FixturesAudit(FixturesAuditCommand),
    Imports(ImportsCommand),
    ImportsFixturesUpdate(ImportsFixturesUpdateCommand),
    ImportsFixturesValidate(ImportsFixturesValidateCommand),
    Profile(ProfileCommand),
    JsonProfile(JsonProfileCommand),
    LexDiff(LexDiffCommand),
    Metrics(MetricsCommand),
    NeutralityAudit(NeutralityAuditCommand),
    ParenAudit(ParenAuditCommand),
    RazorAudit(RazorAuditCommand),
    RenderAudit(RenderAuditCommand),
    RenderCompare(RenderCompareCommand),
    RoundtripAudit(RoundtripAuditCommand),
    ScanAudit(ScanAuditCommand),
    SchemaAudit(SchemaAuditCommand),
    Strip(StripCommand),
    StripFixturesValidate(StripFixturesValidateCommand),
    Tape(TapeCommand),
    // Requires the `_internal_swallow_check` feature so default builds keep the
    // render-time swallow instrumentation compiled out (production-shaped
    // profiles); the `swallow:audit` task passes it.
    #[cfg(feature = "_internal_swallow_check")]
    SwallowAudit(SwallowAuditCommand),
    Test262(Test262Command),
    TscConformance(TscConformanceCommand),
    TsFixtureAudit(TsFixtureAuditCommand),
    TypeSizes(TypeSizesCommand),
    VariantAudit(VariantAuditCommand),
    // Requires the `_internal_verbatim_check` feature, whose switch it formats by.
    #[cfg(feature = "_internal_verbatim_check")]
    VerbatimAudit(commands::verbatim_audit::VerbatimAuditCommand),
    WidthAudit(WidthAuditCommand),
}

impl TopLevel {
    /// Dispatch the selected subcommand, threading its exit decision up to `main`.
    ///
    /// # Errors
    ///
    /// Returns the subcommand's [`CliError`] when it fails; `main` maps it to the
    /// process exit code.
    pub fn run(self) -> Result<(), CliError> {
        match self.nested {
            Subcommand::Check(c) => c.run(),
            Subcommand::ArenaStats(c) => c.run(),
            Subcommand::AstCensus(c) => c.run(),
            Subcommand::AstDemandCensus(c) => c.run(),
            Subcommand::AuthoringAudit(c) => c.run(),
            Subcommand::BindingAudit(c) => c.run(),
            Subcommand::BufferSizes(c) => c.run(),
            Subcommand::BuildFanoutAudit(c) => c.run(),
            Subcommand::BuildVisitCensus(c) => c.run(),
            #[cfg(feature = "_internal_comment_check")]
            Subcommand::CommentAudit(c) => c.run(),
            #[cfg(feature = "_internal_comment_check")]
            Subcommand::GapAudit(c) => c.run(),
            #[cfg(feature = "_internal_comment_check")]
            Subcommand::BlankAudit(c) => c.run(),
            #[cfg(feature = "_internal_comment_check")]
            Subcommand::IgnoreAudit(c) => c.run(),
            Subcommand::FabricationAudit(c) => c.run(),
            Subcommand::CensusAudit(c) => c.run(),
            Subcommand::Compare(c) => c.run(),
            Subcommand::ConformanceAudit(c) => c.run(),
            Subcommand::AstDiff(c) => c.run(),
            Subcommand::LineWidth(c) => c.run(),
            Subcommand::LocWires(c) => c.run(),
            Subcommand::CanonicalParse(c) => c.run(),
            Subcommand::CanonicalCompile(c) => c.run(),
            Subcommand::CanonicalizeAudit(c) => c.run(),
            Subcommand::CompileCompare(c) => c.run(),
            Subcommand::CompileConformanceAudit(c) => c.run(),
            Subcommand::CompileCorpusCompare(c) => c.run(),
            Subcommand::CompileFixtureInit(c) => c.run(),
            Subcommand::CompileFuzz(c) => c.run(),
            Subcommand::CompileParity(c) => c.run(),
            Subcommand::CompileFixturesValidate(c) => c.run(),
            Subcommand::CompileProfile(c) => c.run(),
            Subcommand::EraseCommentCensus(c) => c.run(),
            Subcommand::FormatPrettier(c) => c.run(),
            Subcommand::Fuzz(c) => c.run(),
            Subcommand::FixtureInit(c) => c.run(),
            Subcommand::FixturesUpdate(c) => c.run(),
            Subcommand::FixturesUpdateParsed(c) => c.run(),
            Subcommand::FixturesUpdateFormatted(c) => c.run(),
            Subcommand::FixturesValidate(c) => c.run(),
            Subcommand::FixturesAudit(c) => c.run(),
            Subcommand::Profile(c) => c.run(),
            Subcommand::JsonProfile(c) => c.run(),
            Subcommand::LexDiff(c) => c.run(),
            Subcommand::Metrics(c) => c.run(),
            Subcommand::NeutralityAudit(c) => c.run(),
            Subcommand::ParenAudit(c) => c.run(),
            Subcommand::RazorAudit(c) => c.run(),
            Subcommand::RenderAudit(c) => c.run(),
            Subcommand::RenderCompare(c) => c.run(),
            Subcommand::RoundtripAudit(c) => c.run(),
            Subcommand::ScanAudit(c) => c.run(),
            Subcommand::SchemaAudit(c) => c.run(),
            Subcommand::Imports(c) => c.run(),
            Subcommand::ImportsFixturesUpdate(c) => c.run(),
            Subcommand::ImportsFixturesValidate(c) => c.run(),
            Subcommand::Strip(c) => c.run(),
            Subcommand::StripFixturesValidate(c) => c.run(),
            Subcommand::Tape(c) => c.run(),
            #[cfg(feature = "_internal_swallow_check")]
            Subcommand::SwallowAudit(c) => c.run(),
            Subcommand::Test262(c) => c.run(),
            Subcommand::TscConformance(c) => c.run(),
            Subcommand::TsFixtureAudit(c) => c.run(),
            Subcommand::TypeSizes(c) => c.run(),
            Subcommand::VariantAudit(c) => c.run(),
            #[cfg(feature = "_internal_verbatim_check")]
            Subcommand::VerbatimAudit(c) => c.run(),
            Subcommand::WidthAudit(c) => c.run(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CliError;

    #[test]
    fn exit_codes_are_stable() {
        // The exit-code contract `main` maps to a process code: 1 for a reported
        // failure/difference, 2 for a spawned-task panic or a hard error. Pinned so
        // the refactor can't drift it.
        assert_eq!(CliError::Failed.exit_code(), 1);
        assert_eq!(CliError::TaskPanic.exit_code(), 2);
        assert_eq!(CliError::Errored.exit_code(), 2);
    }
}
