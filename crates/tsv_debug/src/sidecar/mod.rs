//! The oracle sidecar for JS tool access
//!
//! Provides access to prettier, Svelte's parser and compiler (including the
//! render-key oracle), the acorn-typescript parser, and Svelte's CSS parser
//! (`parseCss`) via a lazily-spawned pool of Node processes, each running
//! `crates/tsv_debug/sidecar/sidecar.ts` in place under `node --permission`.
//! No process starts until one of these functions is first called.
//!
//! The sidecar runs from the source tree this crate was built from, so a
//! `tsv_debug` binary needs that tree's `crates/tsv_debug/sidecar` with its
//! packages installed (`npm ci --prefix crates/tsv_debug/sidecar`), and a real
//! Node first on `PATH`.
//!
//! # Example
//!
//! ```ignore
//! use tsv_debug::sidecar::{self, PrettierParser};
//!
//! // The pool is spawned lazily on first call
//! let formatted = sidecar::run_prettier("<div>hi</div>", PrettierParser::Parser("svelte")).await?;
//! let ast = sidecar::parse_svelte("<div>hi</div>").await?;
//! ```

mod actor;
mod error;
mod protocol;

pub use error::SidecarError;

/// The sidecar's source. Re-exported so `render_browser` can assert its
/// browser-render block-tag set still mirrors the sidecar's.
#[cfg(test)]
pub(crate) use actor::SIDECAR_SCRIPT;

use actor::SidecarActor;
use serde_json::Value;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::{OnceCell, RwLock, oneshot};

/// One healable pool slot. The actor is respawned **in place** when a dispatch
/// finds its event loop gone (see [`call_tool`]), so a transient death can't
/// permanently poison the slot's share of the round-robin.
struct ActorSlot {
    actor: RwLock<SidecarActor>,
}

/// Global lazy-initialized sidecar actor pool
static SIDECAR_POOL: OnceCell<Vec<ActorSlot>> = OnceCell::const_new();

/// Requested pool size, read once when the pool is first spawned
static POOL_SIZE: AtomicUsize = AtomicUsize::new(1);

/// Round-robin dispatch counter
static NEXT_ACTOR: AtomicUsize = AtomicUsize::new(0);

/// Pool size for bulk workloads, given the caller's task concurrency: a few
/// sidecars well below the task count. Each sidecar queues many in-flight
/// requests (the JS side processes them serially — the pool is the only
/// parallelism), and beyond ~3 processes extra sidecars just pay their own
/// module-load cost and memory without improving wall time.
pub fn bulk_pool_size(concurrency: usize) -> usize {
    (concurrency / 4).clamp(1, 4)
}

/// Set the sidecar pool size (number of Node processes).
///
/// Each sidecar is a single-threaded JS process, so a workload that issues many
/// concurrent calls (fixture validation) is wall-clock-bound on one process;
/// a small pool spreads the JS work across cores. Each process pays its own
/// module-load cost on first use and holds its own memory, so this only pays
/// off for bulk workloads — single-shot commands should leave the default of 1.
///
/// Must be called before the first sidecar call; once the pool is spawned the
/// size is fixed and later calls have no effect.
pub fn set_pool_size(n: usize) {
    POOL_SIZE.store(n.max(1), Ordering::Relaxed);
}

/// Prepare for a bulk workload: derive a task concurrency from the machine's
/// parallelism, size the sidecar pool accordingly (this must happen before the
/// first sidecar call), and return that concurrency so the caller can size its
/// `buffer_unordered` / `buffered` stream. Centralizes the size-pool-then-fan-out
/// ordering that every bulk command needs.
pub fn init_bulk_pool() -> usize {
    let concurrency = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    set_pool_size(bulk_pool_size(concurrency));
    concurrency
}

/// Get a pool slot, spawning the pool on first use.
///
/// Requests dispatch round-robin: each actor queues concurrent requests
/// (pending-map + per-request oneshot; the JS side processes them serially),
/// so distribution by call count is enough to spread load.
async fn get_slot() -> Result<&'static ActorSlot, SidecarError> {
    let pool = SIDECAR_POOL
        .get_or_try_init(|| async {
            (0..POOL_SIZE.load(Ordering::Relaxed))
                .map(|_| {
                    Ok(ActorSlot {
                        actor: RwLock::new(SidecarActor::spawn()?),
                    })
                })
                .collect::<Result<Vec<_>, SidecarError>>()
        })
        .await?;
    let i = NEXT_ACTOR.fetch_add(1, Ordering::Relaxed) % pool.len();
    Ok(&pool[i])
}

/// Dispatch a tool call to the pool, healing a dead slot in place.
///
/// Healing is **dispatch-level only**: a request that an actor's queue never
/// accepted has provably not reached a sidecar, so completing the dispatch on
/// a fresh actor cannot re-run (and thus cannot mask) failed work. A request
/// that WAS delivered and then failed — crash, timeout, tool error, empty
/// output — fails hard to its caller, deliberately without retry, so a flaky
/// oracle stays loud; the respawn only benefits future calls.
async fn call_tool(
    tool: &str,
    content: &str,
    options: Option<Value>,
) -> Result<Value, SidecarError> {
    let slot = get_slot().await?;

    // Fast path: dispatch on the slot's live actor.
    {
        let actor = slot.actor.read().await;
        if let Some(rx) = actor.dispatch(tool, content, options.as_ref()).await {
            return await_response(rx).await;
        }
    }

    // The actor's event loop is gone (a prior crash/timeout/shutdown killed
    // it). Respawn the slot in place — unless another caller already did while
    // we waited for the write lock — then complete THIS dispatch on the fresh
    // actor (safe: the request never left, see above).
    let mut actor = slot.actor.write().await;
    if actor.is_closed() {
        eprintln!("[sidecar] respawning dead sidecar actor");
        *actor = SidecarActor::spawn()?;
    }
    match actor.dispatch(tool, content, options.as_ref()).await {
        Some(rx) => await_response(rx).await,
        // The fresh actor died before accepting a request — hard error.
        None => Err(SidecarError::ActorShutdown),
    }
}

/// Await a dispatched request's response; a dropped sender means the actor's
/// event loop vanished without failing its pending map (e.g. a panic).
async fn await_response(
    rx: oneshot::Receiver<Result<Value, SidecarError>>,
) -> Result<Value, SidecarError> {
    rx.await.map_err(|_| SidecarError::ActorShutdown)?
}

/// Specifies how prettier should determine the parser
#[derive(Debug, Clone, Copy)]
pub enum PrettierParser<'a> {
    /// Explicit parser name (e.g., "svelte", "typescript", "css")
    Parser(&'a str),
    /// Infer parser from filepath extension (e.g., "foo.svelte", "bar.ts")
    Filepath(&'a str),
}

/// Target runtime for [`svelte_compile`]: which output the Svelte compiler emits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvelteGenerate {
    /// Server-side rendering output (the default).
    Server,
    /// Client-side output.
    Client,
}

impl PrettierParser<'static> {
    /// Prettier's parser for how a source is read: `babel` for JS, which reads
    /// `f(a < b, c > (d))` as two comparisons where `typescript` reads a type argument list.
    #[must_use]
    pub const fn for_reading(reading: tsv_cli::cli::input::SourceReading) -> Self {
        use tsv_cli::cli::input::ParserType;
        use tsv_ts::Dialect;
        Self::Parser(match (reading.parser, reading.reading.dialect) {
            (ParserType::TypeScript, Dialect::Js) => "babel",
            (parser, _) => parser.name(),
        })
    }
}

impl SvelteGenerate {
    /// The `generate` value the Svelte compiler expects.
    pub(crate) fn name(self) -> &'static str {
        match self {
            SvelteGenerate::Server => "server",
            SvelteGenerate::Client => "client",
        }
    }
}

impl std::str::FromStr for SvelteGenerate {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "server" => Ok(SvelteGenerate::Server),
            "client" => Ok(SvelteGenerate::Client),
            _ => Err(format!(
                "Unknown target: '{s}'. Valid targets: server, client"
            )),
        }
    }
}

/// A warning emitted by the Svelte compiler, projected to the fields the oracle
/// needs. `start`/`end` are `{ line, column, character }` objects when the
/// warning is tied to a source position, otherwise absent.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SvelteCompileWarning {
    /// Warning category code (e.g. `css_unused_selector`).
    pub code: String,
    /// Human-readable message.
    pub message: String,
    /// Start location, when the warning is positional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Value>,
    /// End location, when the warning is positional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<Value>,
}

/// The normalized product of a Svelte `compile()` — the deterministic compile
/// oracle's output.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SvelteCompileOutput {
    /// Generated JS.
    pub js: String,
    /// Generated CSS, or `None` when the component has no styles.
    pub css: Option<String>,
    /// Compiler warnings.
    #[serde(default)]
    pub warnings: Vec<SvelteCompileWarning>,
}

/// Compile Svelte source with the official Svelte compiler (the deterministic
/// compile oracle).
///
/// Runs a runes-only, external-CSS compile with a fixed CSS scoping hash and a
/// constant filename, so identical `source` produces byte-identical output
/// across calls. `generate` selects the server or client runtime; `dev` toggles
/// development output.
///
/// # Errors
/// Returns an error if the sidecar is not available or the Svelte compiler rejects the
/// source (a compile error surfaces as [`SidecarError::ToolError`]).
pub async fn svelte_compile(
    source: &str,
    generate: SvelteGenerate,
    dev: bool,
) -> Result<SvelteCompileOutput, SidecarError> {
    let options = serde_json::json!({ "generate": generate.name(), "dev": dev });
    let result = call_tool("svelte-compile", source, Some(options)).await?;
    serde_json::from_value(result).map_err(SidecarError::ResponseParse)
}

/// Run prettier on content
///
/// # Arguments
/// * `content` - The code to format
/// * `parser` - How to determine the parser (explicit name or infer from filepath)
///
/// # Errors
/// Returns an error if the sidecar is not available, formatting fails, or prettier
/// returns empty output for non-empty input (the under-load miss — see below).
pub async fn run_prettier(
    content: &str,
    parser: PrettierParser<'_>,
) -> Result<String, SidecarError> {
    let options = match parser {
        PrettierParser::Parser(p) => serde_json::json!({ "parser": p }),
        PrettierParser::Filepath(f) => serde_json::json!({ "filepath": f }),
    };

    let result = call_tool("prettier", content, Some(options)).await?;

    let output = result
        .as_str()
        .map(ToString::to_string)
        .ok_or(SidecarError::MissingOutput)?;

    // A (semantically) empty format of non-empty input is a prettier
    // malfunction — the documented under-load miss — never a real result.
    // Surface it as a hard, accurately-named error instead of returning
    // fake-empty output that downstream consumers (fixture validation, corpus
    // comparison) would treat as truth. Deliberately NO retry: a flaky oracle
    // must stay loud. Mirrors the corpus compare's own guard
    // (`benches/js/corpus_compare_format.ts`).
    if output.trim().is_empty() && !content.trim().is_empty() {
        return Err(SidecarError::EmptyOutput);
    }

    Ok(output)
}

/// Parse Svelte source code using the official Svelte compiler
///
/// # Arguments
/// * `source` - The Svelte source code
///
/// # Returns
/// AST as a JSON Value (caller serializes with desired formatting)
///
/// # Errors
/// Returns an error if the sidecar is not available or parsing fails.
pub async fn parse_svelte(source: &str) -> Result<Value, SidecarError> {
    call_tool("svelte-parse", source, None).await
}

/// The browser-visible render key of Svelte source — the authoritative
/// render-equivalence oracle behind the fixture render-equivalence check.
///
/// Svelte 5 bakes render-time whitespace trimming into the server template at
/// *compile* time but leaves inter-node whitespace runs for the *browser* to
/// collapse, so two authorings that render identically can compile to server JS
/// that differs only in collapsible whitespace. The key reduces the compiled
/// output to its browser-visible render (baked template text, holes for `${…}`,
/// HTML comments stripped, whitespace runs collapsed), so equal keys prove equal
/// renders — and a `<script>`/`<style>` reformatting that leaves the template
/// unchanged yields the same key. See the sidecar's `svelteRenderKey`.
///
/// `compile` runs the full semantic ANALYZER, so it is far stricter than
/// [`parse_svelte`]: it rejects inputs the parser accepts — a TS feature needing a
/// preprocessor, experimental `await`, an illegal default export, a `bind:` to an
/// undeclared or non-assignable target, invalid node placement. Those errors are
/// unrelated to rendering (and `runes: false` does not avoid them). Such a
/// rejection returns [`SidecarError::ToolError`]; the render-equivalence check treats
/// it as "compile unavailable" and falls back to the template-only
/// `render_browser` model.
///
/// # Errors
/// Returns an error if the sidecar is not available, the compiler rejects the input, or its
/// output can't be read as JS tokens.
pub async fn svelte_render_key(source: &str) -> Result<String, SidecarError> {
    let result = call_tool("svelte-render-key", source, None).await?;
    result
        .as_str()
        .map(ToString::to_string)
        .ok_or(SidecarError::MissingOutput)
}

/// Parse TypeScript with acorn against an explicit goal symbol.
///
/// `Goal::Module` (the default) mirrors Svelte's
/// always-module parse; `Goal::Script` parses a standalone script (acorn
/// `sourceType: 'script'`) — sloppy unless its own `"use strict"` prologue says
/// otherwise, so it accepts `await` as an identifier, `with`, and the legacy
/// literals, and rejects `import`/`export`/`import.meta` — matching tsv's own
/// `Goal::Script` parse for standalone-script fixtures everywhere but a TypeScript
/// namespace body, whose `import`/`export` tsv keeps (a cataloged divergence).
pub async fn parse_typescript_with_goal(
    source: &str,
    goal: tsv_ts::Goal,
) -> Result<Value, SidecarError> {
    let options = serde_json::json!({ "sourceType": goal.source_type() });
    call_tool("acorn-typescript-parse", source, Some(options)).await
}

/// Parse JS with acorn at `goal`, or with acorn-typescript where acorn refuses the source:
/// tsv takes type annotations in a JS file, which acorn does not.
///
/// # Errors
/// Returns an error if the sidecar is not available or both parsers refuse the source.
pub async fn parse_js_with_goal(source: &str, goal: tsv_ts::Goal) -> Result<Value, SidecarError> {
    let options = serde_json::json!({ "sourceType": goal.source_type(), "dialect": "js" });
    call_tool("acorn-typescript-parse", source, Some(options)).await
}

/// Parse CSS source code using Svelte's `parseCss`
///
/// # Arguments
/// * `source` - The CSS source code
///
/// # Returns
/// AST as a JSON Value (caller serializes with desired formatting)
///
/// # Errors
/// Returns an error if the sidecar is not available or parsing fails.
pub async fn parse_css(source: &str) -> Result<Value, SidecarError> {
    call_tool("css-parse", source, None).await
}

/// Parse `content` with the canonical external parser for how it is read: Svelte, `parseCss`,
/// acorn-typescript for TypeScript, and [`parse_js_with_goal`] for JS. The single dispatch
/// point, so callers keyed on a path or a parser don't re-spell the match.
///
/// The goal and the dialect reach acorn only: Svelte `<script>` is hard-wired to a module in
/// the language its `lang` names, and CSS has neither, so both ignore them, mirroring
/// `crate::format_source::format_source`. No goal named is the module goal.
///
/// # Errors
/// Returns an error if the sidecar is not available or parsing fails.
pub async fn parse_by_type(
    content: &str,
    reading: impl Into<tsv_cli::cli::input::SourceReading>,
) -> Result<Value, SidecarError> {
    use tsv_cli::cli::input::ParserType;
    use tsv_ts::Dialect;
    let reading = reading.into();
    let goal = reading.reading.goal.unwrap_or_default();
    match (reading.parser, reading.reading.dialect) {
        (ParserType::Svelte, _) => parse_svelte(content).await,
        (ParserType::TypeScript, Dialect::Js) => parse_js_with_goal(content, goal).await,
        (ParserType::TypeScript, _) => parse_typescript_with_goal(content, goal).await,
        (ParserType::Css, _) => parse_css(content).await,
    }
}

/// Version information from the sidecar
#[derive(Debug, Clone)]
pub struct VersionInfo {
    /// Node version (`process.versions.node`)
    pub node: String,
    /// The Node executable that answered (`process.execPath`)
    pub node_path: String,
    /// prettier version
    pub prettier: String,
    /// prettier-plugin-svelte version
    pub prettier_plugin_svelte: String,
    /// svelte compiler version
    pub svelte: String,
    /// acorn parser version
    pub acorn: String,
    /// @sveltejs/acorn-typescript version
    pub acorn_typescript: String,
}

/// Check that the sidecar is available and return version info
///
/// This spawns the sidecar if not already running, making it useful for
/// verifying the environment is correctly set up.
///
/// # Errors
/// Returns an error if Node or the sidecar's packages are not installed, or the
/// sidecar fails to start.
pub async fn check() -> Result<VersionInfo, SidecarError> {
    let result = call_tool("__version_info", "", None).await?;

    let info = result.as_object().ok_or(SidecarError::MissingOutput)?;
    let deps = info
        .get("dependencies")
        .and_then(|d| d.as_object())
        .ok_or(SidecarError::MissingOutput)?;

    let get_str = |obj: &serde_json::Map<String, Value>, key: &str| {
        obj.get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("?")
            .to_string()
    };

    Ok(VersionInfo {
        node: get_str(info, "runtime"),
        node_path: get_str(info, "exec_path"),
        prettier: get_str(deps, "prettier"),
        prettier_plugin_svelte: get_str(deps, "prettier-plugin-svelte"),
        svelte: get_str(deps, "svelte"),
        acorn: get_str(deps, "acorn"),
        acorn_typescript: get_str(deps, "@sveltejs/acorn-typescript"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tsv_cli::cli::input::{NamedParser, SourceReading};

    /// prettier reads a JS path with babel, whatever its goal, and the rest by tsv's own name.
    #[test]
    fn a_js_reading_is_babels() {
        for (path, parser) in [
            ("a.js", "babel"),
            ("a.mjs", "babel"),
            ("a.CJS", "babel"),
            ("a.svelte.js", "babel"),
            ("a.ts", "typescript"),
            ("a.svelte.ts", "typescript"),
            ("a.svelte", "svelte"),
            ("a.css", "css"),
        ] {
            assert!(
                matches!(
                    PrettierParser::for_reading(SourceReading::from_path(path)),
                    PrettierParser::Parser(name) if name == parser
                ),
                "{path}"
            );
        }
        for (named, parser) in [
            (NamedParser::Js, "babel"),
            (NamedParser::TypeScript, "typescript"),
        ] {
            assert!(
                matches!(
                    PrettierParser::for_reading(named.into()),
                    PrettierParser::Parser(name) if name == parser
                ),
                "{named:?}"
            );
        }
    }

    /// Test all sidecar tools in a single test to avoid race conditions
    /// with the shared static actor across multiple tokio runtimes.
    #[tokio::test]
    async fn test_sidecar_tools() {
        // Test check (version info)
        let result = check().await;
        assert!(result.is_ok(), "check failed: {result:?}");
        let info = result.unwrap();
        assert!(!info.node.is_empty());
        assert!(!info.node_path.is_empty());
        assert!(!info.prettier.is_empty());

        // Test prettier
        let result = run_prettier("<div>hello</div>", PrettierParser::Parser("svelte")).await;
        assert!(result.is_ok(), "prettier failed: {result:?}");
        assert_eq!(result.unwrap(), "<div>hello</div>\n");

        // Test svelte parser
        let result = parse_svelte("<div>hello</div>").await;
        assert!(result.is_ok(), "parse_svelte failed: {result:?}");
        let ast = result.unwrap();
        assert_eq!(ast.get("type").and_then(|v| v.as_str()), Some("Root"));

        // Test typescript parser
        let result = parse_typescript_with_goal("const x: number = 1;", tsv_ts::Goal::Module).await;
        assert!(
            result.is_ok(),
            "parse_typescript_with_goal failed: {result:?}"
        );
        let ast = result.unwrap();
        assert_eq!(ast.get("type").and_then(|v| v.as_str()), Some("Program"));

        // A JS source is acorn's, where a `<` compares, and acorn-typescript's where acorn
        // refuses it. Two arguments in JS, one in TypeScript.
        for (path, source, arguments) in [
            ("a.js", "f(a < b, c > (d));", 2),
            ("a.ts", "f(a < b, c > (d));", 1),
            ("a.js", "f(a as T);", 1),
        ] {
            let reading = SourceReading::from_path(path);
            let ast = parse_by_type(source, reading).await.expect("parses");
            assert_eq!(
                ast["body"][0]["expression"]["arguments"]
                    .as_array()
                    .map(Vec::len),
                Some(arguments),
                "{path}: {source}"
            );
        }

        // Test CSS parser
        let result = parse_css(".a { color: red; }").await;
        assert!(result.is_ok(), "parse_css failed: {result:?}");
        let ast = result.unwrap();
        assert_eq!(
            ast.get("type").and_then(|v| v.as_str()),
            Some("StyleSheetFile")
        );

        // Test the Svelte compile oracle: a tiny runes component with a <style>.
        const COMPONENT: &str = "<script>let { name } = $props();</script>\n<h1>{name}</h1>\n<style>h1 { color: red; }</style>\n";
        let result = svelte_compile(COMPONENT, SvelteGenerate::Server, false).await;
        assert!(result.is_ok(), "svelte_compile failed: {result:?}");
        let compiled = result.unwrap();
        assert!(
            compiled.js.contains("$$renderer"),
            "server compile should emit SSR output: {}",
            compiled.js
        );
        // The component has a <style>, so the fixed scoping hash must appear in the CSS.
        let css = compiled
            .css
            .as_deref()
            .expect("component has a <style>, so css must be present");
        assert!(
            css.contains("svelte-tsvhash"),
            "css must carry the deterministic scoping class: {css}"
        );

        // Determinism: a second identical compile must be byte-identical.
        let again = svelte_compile(COMPONENT, SvelteGenerate::Server, false)
            .await
            .expect("second svelte_compile failed");
        assert_eq!(compiled.js, again.js, "compile js must be deterministic");
        assert_eq!(compiled.css, again.css, "compile css must be deterministic");

        // Canonicalize the oracle's server JS (the parity substrate): the result
        // must be idempotent, and stable across two oracle calls (the compile
        // oracle is deterministic, so its canonical form is too).
        let canonical =
            tsv_svelte_compile::canonicalize_js(&compiled.js).expect("canonicalize oracle js");
        let recanonical = tsv_svelte_compile::canonicalize_js(&canonical).expect("re-canonicalize");
        assert_eq!(canonical, recanonical, "canonicalize_js must be idempotent");
        let from_again =
            tsv_svelte_compile::canonicalize_js(&again.js).expect("canonicalize second compile");
        assert_eq!(
            canonical, from_again,
            "canonical form must be stable across deterministic oracle calls"
        );

        // Test svelte-render-key — the render-equivalence oracle. The key is the
        // browser-visible render, so render-equivalent authorings share a key
        // while a real content difference does not.
        let flowed = svelte_render_key("<small>a b</small>").await;
        assert!(flowed.is_ok(), "svelte-render-key failed: {flowed:?}");
        let flowed = flowed.unwrap();
        assert!(!flowed.is_empty(), "svelte-render-key produced no output");
        // Block-style boundary whitespace (Svelte trims it at compile) AND a
        // collapsed inter-node run (the browser collapses `a    b` → `a b`) are
        // both render-equivalent to the flowed form.
        let block = svelte_render_key("<small>\n\ta    b\n</small>")
            .await
            .unwrap();
        assert_eq!(
            block, flowed,
            "boundary + collapsible whitespace must share a render key (render-equivalent)"
        );
        // A `<script>` reformatting that leaves the template unchanged shares the key
        // (the key is template-only; script logic is not collected).
        let scripted_a =
            svelte_render_key("<script>\n\tlet x = \"a\";\n</script>\n<small>a b</small>")
                .await
                .unwrap();
        let scripted_b = svelte_render_key("<script>let x = 'a'</script>\n<small>a b</small>")
            .await
            .unwrap();
        assert_eq!(
            scripted_a, scripted_b,
            "a script-only reformatting must not change the render key"
        );
        // A rendered-content difference (`a b` vs `ab`) is NOT render-equivalent.
        let glued = svelte_render_key("<small>ab</small>").await.unwrap();
        assert_ne!(
            glued, flowed,
            "a rendered-content difference must produce a different render key"
        );
        // A quote or a backtick in a regex, or in a comment inside a hole, opens nothing. Read
        // as an opening, it hides the template after it, so the rendered space deleted here
        // would go unseen, or it turns the script after it into template text, so requoting
        // would read as a change.
        for script in [
            r#"const f = (s) => s.replace(/"/g, '');"#,
            r#"const f = (s) => `x${s.replace(/[\\"]/g, '')}y`;"#,
            "const f = (s) => /`/.test(s);",
            "const f = (s) => `x${/* it's */ s}y`;",
        ] {
            let key = async |quote: &str, template: &str| {
                let source =
                    format!("<script>{script} const q = {quote}q{quote};</script>{template}");
                svelte_render_key(&source).await.unwrap()
            };
            let spaced = key("'", "<b>a</b> <b>c</b>").await;
            assert!(spaced.contains("a c"), "{script}: {spaced}");
            assert_eq!(spaced, key("\"", "<b>a</b> <b>c</b>").await, "{script}");
            assert_ne!(spaced, key("'", "<b>a</b><b>c</b>").await, "{script}");
        }
        // Nested literals and holes: each literal's text stands where the literal closes.
        assert_eq!(
            svelte_render_key("<p>{`a${`b${i}`}c`}</p>").await.unwrap(),
            r#"["text:b\u0001\u0001a\u0001c\u0001","text:\u0001"]"#
        );
        // A `/` after an anonymous `async function` expression divides.
        assert_eq!(
            svelte_render_key(
                "<script lang=\"ts\"></script><b>{x + async function () {}! / 2} c</b>"
            )
            .await
            .unwrap(),
            r#"["text:\u0001 c"]"#
        );
        // Svelte prints TS it doesn't erase, so this component's compiled output isn't JS. It
        // still has a key, and the key still tells a rendered space from none.
        let class = "<script lang=\"ts\">abstract class A { abstract a: number; }</script>";
        let typed = svelte_render_key(&format!("{class}<b>a</b> <b>c</b>"))
            .await
            .unwrap();
        let typed_glued = svelte_render_key(&format!("{class}<b>a</b><b>c</b>"))
            .await
            .unwrap();
        assert_ne!(typed, typed_glued);

        // Pool heal: kill the pooled actor's event loop, then verify the next
        // call finds the dead slot, respawns it in place, and completes the
        // dispatch on the fresh actor. This is the guard against the
        // poisoned-pool failure mode (a dead actor permanently failing its
        // round-robin share). Runs inside this single test because the pool is
        // a process-global static shared across the test binary.
        let slot = get_slot().await.expect("pool must be initialized");
        slot.actor.read().await.shutdown_and_wait().await;
        assert!(
            slot.actor.read().await.is_closed(),
            "actor must be dead before the heal is exercised"
        );
        let result = run_prettier("<div>healed</div>", PrettierParser::Parser("svelte")).await;
        assert!(result.is_ok(), "heal respawn failed: {result:?}");
        assert_eq!(result.unwrap(), "<div>healed</div>\n");
        assert!(
            !slot.actor.read().await.is_closed(),
            "slot must hold a live actor after the heal"
        );
    }

    #[test]
    fn bulk_pool_size_floor_knee_and_ceiling() {
        // Always at least 1, even for degenerate concurrency.
        assert_eq!(bulk_pool_size(0), 1);
        assert_eq!(bulk_pool_size(1), 1);
        // Below the first knee (concurrency/4 < 1) still maps to a single sidecar.
        assert_eq!(bulk_pool_size(3), 1);
        assert_eq!(bulk_pool_size(4), 1);
        assert_eq!(bulk_pool_size(7), 1);
        // Each step of 4 concurrent tasks adds one sidecar.
        assert_eq!(bulk_pool_size(8), 2);
        assert_eq!(bulk_pool_size(12), 3);
        assert_eq!(bulk_pool_size(16), 4);
        // Capped at 4 — extra sidecars only pay module-load cost past the knee.
        assert_eq!(bulk_pool_size(20), 4);
        assert_eq!(bulk_pool_size(128), 4);
    }
}
