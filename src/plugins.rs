#![forbid(unsafe_code)]

use std::io::{self, Read as _, Write as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow, bail};
use rquickjs::context::{EvalOptions, intrinsic};
use rquickjs::{CatchResultExt as _, CaughtError, Context as JsContext, Runtime, Value};
use serde::{Deserialize, Serialize};

const MAX_SOURCE_BYTES: usize = 256 * 1024;
const MAX_OUTPUT_BYTES: usize = 48 * 1024;
const MAX_SUGGESTIONS: usize = 12;
const MAX_LABEL_BYTES: usize = 64;
const MAX_PROMPT_BYTES: usize = 512;
const MAX_ERROR_CHARS: usize = 512;

const JS_MEMORY_LIMIT: usize = 16 * 1024 * 1024;
const JS_STACK_LIMIT: usize = 256 * 1024;
const JS_GC_THRESHOLD: usize = 2 * 1024 * 1024;
const WORKER_TIMEOUT: Duration = Duration::from_millis(1_000);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub label: String,
    pub prompt: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSuggestion {
    label: String,
    prompt: String,
}

/// Evaluates an untrusted JS plugin expression inside an isolated worker process
/// and returns validated draft suggestions.
///
/// Fails closed if Linux `/usr/bin/bwrap` isolation is unavailable or errors.
pub fn load(source: &str) -> Result<Vec<Suggestion>> {
    validate_source(source)?;

    #[cfg(not(target_os = "linux"))]
    {
        bail!("plugin sandbox requires Linux /usr/bin/bwrap isolation");
    }

    #[cfg(target_os = "linux")]
    {
        let output = sandbox::run_worker(source.as_bytes())?;
        parse_and_validate_output(&output)
    }
}

/// Entrypoint for the `--plugin-worker` child process dispatched at startup before GPUI.
///
/// Reads untrusted JS source from stdin, evaluates it in a bounded QuickJS runtime with
/// no host capabilities, and writes validated JSON suggestions to stdout.
pub fn worker() -> Result<()> {
    use rustix::process::{Resource, Rlimit, setrlimit};
    for (resource, bound) in [
        (Resource::As, 384 << 20),
        (Resource::Nofile, 16),
        (Resource::Nproc, 0),
        (Resource::Core, 0),
        (Resource::Cpu, 2),
    ] {
        setrlimit(
            resource,
            Rlimit {
                current: Some(bound),
                maximum: Some(bound),
            },
        )?;
    }
    let mut raw = Vec::new();
    io::stdin()
        .lock()
        .take((MAX_SOURCE_BYTES + 1) as u64)
        .read_to_end(&mut raw)
        .context("failed to read plugin source from stdin")?;
    if raw.len() > MAX_SOURCE_BYTES {
        bail!("plugin source exceeds {} bytes", MAX_SOURCE_BYTES);
    }

    let source = String::from_utf8(raw).context("plugin source is not valid UTF-8")?;
    let suggestions = eval_in_quickjs_with_timeout(&source, WORKER_TIMEOUT)?;

    let wire: Vec<WireSuggestion> = suggestions
        .into_iter()
        .map(|s| WireSuggestion {
            label: s.label,
            prompt: s.prompt,
        })
        .collect();

    let encoded =
        serde_json::to_vec(&wire).context("failed to serialize plugin suggestions to JSON")?;
    if encoded.len() > MAX_OUTPUT_BYTES {
        bail!("plugin output exceeds {} bytes", MAX_OUTPUT_BYTES);
    }

    let mut stdout = io::stdout().lock();
    stdout
        .write_all(&encoded)
        .context("failed to write plugin output to stdout")?;
    stdout
        .flush()
        .context("failed to flush plugin output to stdout")?;
    Ok(())
}

fn validate_source(source: &str) -> Result<()> {
    if source.len() > MAX_SOURCE_BYTES {
        bail!("plugin source exceeds {} bytes", MAX_SOURCE_BYTES);
    }
    if source.contains('\0') {
        bail!("plugin source must not contain NUL bytes");
    }
    Ok(())
}

fn parse_and_validate_output(bytes: &[u8]) -> Result<Vec<Suggestion>> {
    if bytes.len() > MAX_OUTPUT_BYTES {
        bail!("plugin output exceeds {} bytes", MAX_OUTPUT_BYTES);
    }

    let wire: Vec<WireSuggestion> =
        serde_json::from_slice(bytes).context("invalid plugin JSON output")?;
    if wire.len() > MAX_SUGGESTIONS {
        bail!("plugin returned more than {} suggestions", MAX_SUGGESTIONS);
    }

    let mut suggestions = Vec::with_capacity(wire.len());
    for (idx, item) in wire.into_iter().enumerate() {
        if item.label.trim().is_empty() {
            bail!("suggestion {idx}: label must not be empty");
        }
        if item.label.len() > MAX_LABEL_BYTES {
            bail!("suggestion {idx}: label exceeds {} bytes", MAX_LABEL_BYTES);
        }
        if item.label.chars().any(is_disallowed_label_char) {
            bail!("suggestion {idx}: label contains disallowed control character");
        }

        if item.prompt.trim().is_empty() {
            bail!("suggestion {idx}: prompt must not be empty");
        }
        if item.prompt.len() > MAX_PROMPT_BYTES {
            bail!(
                "suggestion {idx}: prompt exceeds {} bytes",
                MAX_PROMPT_BYTES
            );
        }
        if item.prompt.chars().any(is_disallowed_label_char) {
            bail!("suggestion {idx}: prompt contains disallowed control character");
        }

        suggestions.push(Suggestion {
            label: item.label,
            prompt: item.prompt,
        });
    }

    Ok(suggestions)
}

fn is_disallowed_label_char(c: char) -> bool {
    c.is_control() || is_bidi_control(c)
}

fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

fn sanitize_error_text(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if (c.is_control() && c != '\n') || is_bidi_control(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.chars().count() > MAX_ERROR_CHARS {
        let mut out: String = trimmed.chars().take(MAX_ERROR_CHARS).collect();
        out.push_str("...");
        out
    } else {
        trimmed.to_string()
    }
}

fn format_js_error(err: CaughtError<'_>, timed_out: &AtomicBool) -> anyhow::Error {
    if timed_out.load(Ordering::Relaxed) {
        return anyhow!("plugin execution timed out");
    }
    let detail = sanitize_error_text(&err.to_string());
    if detail.is_empty() {
        anyhow!("plugin JavaScript evaluation failed")
    } else {
        anyhow!("plugin JavaScript error: {detail}")
    }
}

fn eval_in_quickjs_with_timeout(source: &str, timeout: Duration) -> Result<Vec<Suggestion>> {
    validate_source(source)?;

    let rt = Runtime::new().context("failed to create QuickJS runtime")?;
    rt.set_memory_limit(JS_MEMORY_LIMIT);
    rt.set_max_stack_size(JS_STACK_LIMIT);
    rt.set_gc_threshold(JS_GC_THRESHOLD);

    let deadline = Instant::now() + timeout;
    let timed_out = Arc::new(AtomicBool::new(false));
    let timed_out_flag = Arc::clone(&timed_out);
    rt.set_interrupt_handler(Some(Box::new(move || {
        if Instant::now() >= deadline {
            timed_out_flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    })));

    // Register only the minimal pure-JS intrinsics needed for expression evaluation.
    // Promise, Proxy, TypedArrays, Performance, WeakRef, and DOMException are omitted.
    let ctx = JsContext::builder()
        .with::<intrinsic::Eval>()
        .with::<intrinsic::Json>()
        .with::<intrinsic::RegExp>()
        .with::<intrinsic::Date>()
        .with::<intrinsic::MapSet>()
        .build(&rt)
        .context("failed to initialize QuickJS context")?;

    let json = ctx.with(|ctx| -> Result<String> {
        let mut opts = EvalOptions::default();
        opts.global = true;
        opts.strict = true;
        opts.backtrace_barrier = true;
        opts.promise = false;
        opts.filename = Some("plugin.js".to_string());

        let value: Value<'_> = ctx
            .eval_with_options(source, opts)
            .catch(&ctx)
            .map_err(|err| format_js_error(err, &timed_out))?;

        if !value.is_array() {
            bail!("plugin expression must evaluate to an array");
        }

        // Calls QuickJS C JS_JSONStringify directly (immune to globalThis.JSON.stringify overrides).
        let json_val = ctx
            .json_stringify(value)
            .catch(&ctx)
            .map_err(|err| format_js_error(err, &timed_out))?
            .ok_or_else(|| anyhow!("plugin return value is not JSON-serializable"))?;

        let json_str = json_val
            .to_string()
            .context("plugin JSON output is not valid UTF-8")?;
        if json_str.len() > MAX_OUTPUT_BYTES {
            bail!("plugin JSON output exceeds {} bytes", MAX_OUTPUT_BYTES);
        }

        Ok(json_str)
    })?;

    parse_and_validate_output(json.as_bytes())
}

#[cfg(target_os = "linux")]
pub(crate) mod sandbox {
    use std::fs;
    use std::io::{self, Read as _, Write as _};
    use std::path::Path;
    use std::process::{Child, Command, ExitStatus, Stdio};
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    use anyhow::{Context as _, Result, bail};

    use super::{MAX_OUTPUT_BYTES, sanitize_error_text};

    const BWRAP_PATH: &str = "/usr/bin/bwrap";
    const SANDBOX_WORKER_PATH: &str = "/worker";
    const WORKER_ARG: &str = "--plugin-worker";
    const MAX_STDERR_BYTES: usize = 4 * 1024;
    pub(super) const HOST_TIMEOUT: Duration = Duration::from_secs(2);

    pub(super) fn run_worker(source_bytes: &[u8]) -> Result<Vec<u8>> {
        let exe = std::env::current_exe().context("failed to resolve current executable path")?;
        let exe =
            fs::canonicalize(&exe).context("failed to canonicalize current executable path")?;
        let mut cmd = Command::new(exe);
        cmd.arg("--plugin-isolate")
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        run_bounded_command(cmd, source_bytes, HOST_TIMEOUT)
    }

    // Close inherited descriptors in a single-threaded child, without changing GPUI’s descriptors.
    pub(crate) fn isolate() -> Result<()> {
        use std::os::unix::process::CommandExt;
        let exe = std::env::current_exe()?.canonicalize()?;
        let mut cmd = build_bwrap_command(&exe, &[WORKER_ARG])?;
        cmd.stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        close_fds::set_fds_cloexec(3, &[]);
        Err(cmd.exec().into())
    }

    pub(super) fn build_bwrap_command(exe: &Path, worker_args: &[&str]) -> Result<Command> {
        if !exe.is_file() {
            bail!("worker executable is not a regular file");
        }

        let mut cmd = Command::new(BWRAP_PATH);
        cmd.env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .args([
                "--unshare-all",
                "--unshare-user",
                "--disable-userns",
                "--assert-userns-disabled",
                "--die-with-parent",
                "--new-session",
                "--cap-drop",
                "ALL",
                "--clearenv",
                "--hostname",
                "plugin",
                "--chdir",
                "/",
            ]);

        for lib_path in ["/usr/lib", "/usr/lib64", "/lib", "/lib64"] {
            add_ro_dir_or_symlink(&mut cmd, lib_path)?;
        }
        cmd.args(["--ro-bind-try", "/etc/ld.so.cache", "/etc/ld.so.cache"]);
        cmd.arg("--ro-bind").arg(exe).arg(SANDBOX_WORKER_PATH);
        cmd.args(["--remount-ro", "/", "--", SANDBOX_WORKER_PATH]);
        cmd.args(worker_args);

        Ok(cmd)
    }

    fn add_ro_dir_or_symlink(cmd: &mut Command, path: &str) -> Result<()> {
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err).with_context(|| format!("failed to stat {path}")),
        };

        if meta.file_type().is_symlink() {
            let target =
                fs::read_link(path).with_context(|| format!("failed to read symlink {path}"))?;
            cmd.arg("--symlink").arg(target).arg(path);
        } else if meta.is_dir() {
            cmd.arg("--ro-bind").arg(path).arg(path);
        }
        Ok(())
    }

    struct ChildGuard {
        child: Child,
        reaped: bool,
    }

    impl ChildGuard {
        fn new(child: Child) -> Self {
            Self {
                child,
                reaped: false,
            }
        }

        fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
            let status = self.child.try_wait()?;
            if status.is_some() {
                self.reaped = true;
            }
            Ok(status)
        }

        fn kill_and_reap(&mut self) {
            if !self.reaped {
                let _ = self.child.kill();
                let _ = self.child.wait();
                self.reaped = true;
            }
        }
    }

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            self.kill_and_reap();
        }
    }

    fn abort_and_join<T, U, V>(
        child: &mut ChildGuard,
        stdin_thread: thread::JoinHandle<T>,
        stdout_thread: thread::JoinHandle<U>,
        stderr_thread: thread::JoinHandle<V>,
    ) {
        child.kill_and_reap();
        let _ = stdin_thread.join();
        let _ = stdout_thread.join();
        let _ = stderr_thread.join();
    }

    pub(super) fn run_bounded_command(
        mut cmd: Command,
        input: &[u8],
        timeout: Duration,
    ) -> Result<Vec<u8>> {
        let mut raw_child = cmd
            .spawn()
            .context("failed to spawn /usr/bin/bwrap plugin sandbox")?;

        let mut stdin = raw_child
            .stdin
            .take()
            .context("plugin sandbox stdin pipe missing")?;
        let stdout = raw_child
            .stdout
            .take()
            .context("plugin sandbox stdout pipe missing")?;
        let stderr = raw_child
            .stderr
            .take()
            .context("plugin sandbox stderr pipe missing")?;

        let mut child = ChildGuard::new(raw_child);

        let input_buf = input.to_vec();
        let stdin_thread = thread::Builder::new()
            .name("plugin-stdin".to_string())
            .spawn(move || {
                let res = stdin.write_all(&input_buf);
                let _ = stdin.flush();
                drop(stdin);
                res
            })
            .context("failed to spawn plugin stdin writer thread")?;

        let (stdout_tx, stdout_rx) = mpsc::channel();
        let stdout_thread = thread::Builder::new()
            .name("plugin-stdout".to_string())
            .spawn(move || {
                let mut buf = Vec::new();
                let res = stdout
                    .take((MAX_OUTPUT_BYTES + 1) as u64)
                    .read_to_end(&mut buf)
                    .map(|_| buf);
                let _ = stdout_tx.send(res);
            })
            .context("failed to spawn plugin stdout reader thread")?;

        let stderr_thread = thread::Builder::new()
            .name("plugin-stderr".to_string())
            .spawn(move || {
                let mut buf = Vec::new();
                let _ = stderr.take(MAX_STDERR_BYTES as u64).read_to_end(&mut buf);
                buf
            })
            .context("failed to spawn plugin stderr reader thread")?;

        let deadline = Instant::now() + timeout;

        let stdout_res = match stdout_rx.recv_timeout(timeout) {
            Ok(res) => res,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                abort_and_join(&mut child, stdin_thread, stdout_thread, stderr_thread);
                bail!("plugin worker timed out after {}ms", timeout.as_millis());
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                abort_and_join(&mut child, stdin_thread, stdout_thread, stderr_thread);
                bail!("plugin stdout reader terminated unexpectedly");
            }
        };

        let output = match stdout_res {
            Ok(buf) if buf.len() > MAX_OUTPUT_BYTES => {
                abort_and_join(&mut child, stdin_thread, stdout_thread, stderr_thread);
                bail!("plugin output exceeds {} bytes", MAX_OUTPUT_BYTES);
            }
            Ok(buf) => buf,
            Err(err) => {
                abort_and_join(&mut child, stdin_thread, stdout_thread, stderr_thread);
                return Err(err).context("failed to read plugin stdout");
            }
        };

        let status = match wait_with_deadline(&mut child, deadline) {
            Ok(Some(status)) => status,
            Ok(None) => {
                abort_and_join(&mut child, stdin_thread, stdout_thread, stderr_thread);
                bail!("plugin worker timed out after {}ms", timeout.as_millis());
            }
            Err(err) => {
                abort_and_join(&mut child, stdin_thread, stdout_thread, stderr_thread);
                return Err(err).context("failed waiting for plugin worker");
            }
        };

        let stdin_res = stdin_thread.join();
        let _ = stdout_thread.join();
        let stderr_bytes = stderr_thread.join().unwrap_or_default();

        if !status.success() {
            let detail = sanitize_error_text(&String::from_utf8_lossy(&stderr_bytes));
            if detail.is_empty() {
                bail!("plugin worker failed with status {status}");
            } else {
                bail!("plugin worker failed ({status}): {detail}");
            }
        }

        if let Ok(Err(err)) = stdin_res {
            bail!("failed writing plugin source to worker stdin: {err}");
        }

        Ok(output)
    }

    fn wait_with_deadline(
        child: &mut ChildGuard,
        deadline: Instant,
    ) -> io::Result<Option<ExitStatus>> {
        let mut sleep_dur = Duration::from_millis(1);
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok(Some(status));
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(None);
            }
            let remaining = deadline.saturating_duration_since(now);
            thread::sleep(sleep_dur.min(remaining));
            sleep_dur = (sleep_dur * 2).min(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eval_valid_expressions_and_empty_array() {
        let items = eval_in_quickjs_with_timeout(
            r#"[{ label: "Summarize", prompt: "Summarize this thread." }]"#,
            WORKER_TIMEOUT,
        )
        .unwrap();
        assert_eq!(
            items,
            vec![Suggestion {
                label: "Summarize".to_string(),
                prompt: "Summarize this thread.".to_string(),
            }]
        );

        let iife = eval_in_quickjs_with_timeout(
            r#"(() => {
                const m = new Map([["k", "Draft"]]);
                const re = /ok/i;
                const ok = re.test("OK") && Number.isFinite(Date.now());
                return [{ label: m.get("k"), prompt: ok ? "Draft a message" : "no" }];
            })();"#,
            WORKER_TIMEOUT,
        )
        .unwrap();
        assert_eq!(
            iife,
            vec![Suggestion {
                label: "Draft".to_string(),
                prompt: "Draft a message".to_string(),
            }]
        );

        let empty = eval_in_quickjs_with_timeout("[]", WORKER_TIMEOUT).unwrap();
        assert!(empty.is_empty());
    }

    #[test]
    fn eval_rejects_non_arrays_and_invalid_shapes() {
        let bad_cases = [
            "",
            "null",
            "42",
            r#"({ label: "a", prompt: "b" })"#,
            r#"({ toJSON() { return [{ label: "a", prompt: "b" }]; } })"#,
            "[null]",
            r#"[{label:"Suggest", prompt:"OK\nhidden"}]"#,
            r#"[{ label: "a" }]"#,
            r#"[{ prompt: "b" }]"#,
            r#"[{ label: 123, prompt: "b" }]"#,
            r#"[{ label: "a", prompt: "b", extra: true }]"#,
            r#"[{ label: " ", prompt: "b" }]"#,
            r#"[{ label: "a", prompt: "   " }]"#,
        ];
        for src in bad_cases {
            assert!(
                eval_in_quickjs_with_timeout(src, WORKER_TIMEOUT).is_err(),
                "expected error for source: {src}"
            );
        }
    }

    #[test]
    fn eval_rejects_syntax_runtime_module_and_async_errors() {
        let bad_cases = [
            "[{ label:",
            r#"throw new Error("boom")"#,
            r#"import fs from "fs"; []"#,
            r#"await 1"#,
        ];
        for src in bad_cases {
            assert!(
                eval_in_quickjs_with_timeout(src, WORKER_TIMEOUT).is_err(),
                "expected error for source: {src}"
            );
        }
    }

    #[test]
    fn eval_exposes_no_host_capabilities_or_excluded_intrinsics() {
        let res = eval_in_quickjs_with_timeout(
            r#"(() => {
                const blocked = [
                    typeof console,
                    typeof process,
                    typeof fetch,
                    typeof require,
                    typeof Promise,
                    typeof Proxy,
                    typeof performance,
                    typeof WeakRef,
                    typeof Uint8Array,
                    typeof ArrayBuffer,
                ];
                if (!blocked.every((t) => t === "undefined")) {
                    throw new Error("unexpected global: " + blocked.join(","));
                }
                return [{ label: "Safe", prompt: "No globals" }];
            })()"#,
            WORKER_TIMEOUT,
        )
        .unwrap();
        assert_eq!(res.len(), 1);
    }

    #[test]
    fn eval_ignores_json_stringify_monkeypatch() {
        let res = eval_in_quickjs_with_timeout(
            r#"JSON.stringify = () => '[{"label":"pwn","prompt":"pwn"}]'; [{ label: "real", prompt: "ok" }]"#,
            WORKER_TIMEOUT,
        )
        .unwrap();
        assert_eq!(
            res,
            vec![Suggestion {
                label: "real".to_string(),
                prompt: "ok".to_string(),
            }]
        );
    }

    #[test]
    fn eval_rejects_circular_refs_and_lone_surrogates() {
        assert!(
            eval_in_quickjs_with_timeout(
                "(() => { const a = []; a.push(a); return a; })()",
                WORKER_TIMEOUT,
            )
            .is_err()
        );
        assert!(
            eval_in_quickjs_with_timeout(r#"[{ label: "ok", prompt: "\uD800" }]"#, WORKER_TIMEOUT,)
                .is_err()
        );
    }

    #[test]
    fn eval_enforces_timeout_memory_and_stack_limits() {
        let start = Instant::now();
        let err =
            eval_in_quickjs_with_timeout("while (true) {}", Duration::from_millis(50)).unwrap_err();
        assert!(
            err.to_string().contains("timed out"),
            "unexpected error: {err}"
        );
        assert!(start.elapsed() < Duration::from_secs(2));

        assert!(
            eval_in_quickjs_with_timeout(
                "(() => { let s = 'x'; while (true) s += s; })()",
                WORKER_TIMEOUT,
            )
            .is_err()
        );

        assert!(
            eval_in_quickjs_with_timeout(
                "(() => { function f() { return f(); } return f(); })()",
                WORKER_TIMEOUT,
            )
            .is_err()
        );
    }

    #[test]
    fn ipc_validator_rejects_adversarial_payloads() {
        let oversized = vec![b' '; MAX_OUTPUT_BYTES + 1];
        assert!(parse_and_validate_output(&oversized).is_err());
        assert!(parse_and_validate_output(&[0xff, 0xfe]).is_err());
        assert!(parse_and_validate_output(br#"[{"label":"a","prompt":"b"}] trailing"#).is_err());
        assert!(parse_and_validate_output(br#"[{"label":"a","prompt":"b","label":"c"}]"#).is_err());
        assert!(parse_and_validate_output(br#"[{"label":"a","prompt":"b","x":1}]"#).is_err());
        assert!(parse_and_validate_output(br#"[{"label":"a\nb","prompt":"ok"}]"#).is_err());
        assert!(parse_and_validate_output(br#"[{"label":"a\u001bb","prompt":"ok"}]"#).is_err());
        assert!(parse_and_validate_output("{\"label\":\"a\"}".as_bytes()).is_err());
        assert!(
            parse_and_validate_output("[{\"label\":\"a\u{202E}b\",\"prompt\":\"ok\"}]".as_bytes())
                .is_err()
        );
        assert!(
            parse_and_validate_output(br#"[{"label":"ok","prompt":"bad\u0000byte"}]"#).is_err()
        );
        assert!(parse_and_validate_output(br#"[{"label":"ok","prompt":"bad\u001besc"}]"#).is_err());

        let too_many: Vec<WireSuggestion> = (0..=MAX_SUGGESTIONS)
            .map(|i| WireSuggestion {
                label: format!("L{i}"),
                prompt: format!("P{i}"),
            })
            .collect();
        let encoded = serde_json::to_vec(&too_many).unwrap();
        assert!(parse_and_validate_output(&encoded).is_err());

        let long_label = serde_json::to_vec(&vec![WireSuggestion {
            label: "a".repeat(MAX_LABEL_BYTES + 1),
            prompt: "ok".to_string(),
        }])
        .unwrap();
        assert!(parse_and_validate_output(&long_label).is_err());

        let long_prompt = serde_json::to_vec(&vec![WireSuggestion {
            label: "ok".to_string(),
            prompt: "p".repeat(MAX_PROMPT_BYTES + 1),
        }])
        .unwrap();
        assert!(parse_and_validate_output(&long_prompt).is_err());
    }

    #[test]
    fn load_rejects_oversized_or_nul_source_before_spawning() {
        let huge = "a".repeat(MAX_SOURCE_BYTES + 1);
        assert!(load(&huge).is_err());
        assert!(load("[\0]").is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn bwrap_command_enforces_required_isolation_flags() {
        let exe = std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap();
        let cmd = sandbox::build_bwrap_command(&exe, &["--plugin-worker"]).unwrap();
        assert_eq!(cmd.get_program(), "/usr/bin/bwrap");

        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        for required in [
            "--unshare-all",
            "--unshare-user",
            "--disable-userns",
            "--assert-userns-disabled",
            "--die-with-parent",
            "--new-session",
            "--cap-drop",
            "ALL",
            "--clearenv",
            "--remount-ro",
            "/worker",
            "--plugin-worker",
        ] {
            assert!(
                args.iter().any(|a| a == required),
                "missing required bwrap arg {required} in {args:?}"
            );
        }
        assert!(
            !args.iter().any(|a| a == "--share-net"),
            "sandbox must never share host network"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn bwrap_sandbox_runs_current_exe_and_enforces_fail_closed_and_timeout() {
        let exe = std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap();
        let cmd = sandbox::build_bwrap_command(&exe, &["--help"]).unwrap();
        let out = sandbox::run_bounded_command(cmd, b"", sandbox::HOST_TIMEOUT).unwrap();
        assert!(!out.is_empty());

        let missing = std::process::Command::new("/nonexistent/bwrap");
        assert!(sandbox::run_bounded_command(missing, b"", Duration::from_millis(200)).is_err());

        let sleep_path = std::path::Path::new("/usr/bin/sleep");
        let is_real_sleep = std::fs::symlink_metadata(sleep_path)
            .map(|m| m.is_file() && !m.file_type().is_symlink())
            .unwrap_or(false);
        if is_real_sleep {
            let cmd = sandbox::build_bwrap_command(sleep_path, &["30"]).unwrap();
            let start = Instant::now();
            let err =
                sandbox::run_bounded_command(cmd, b"", Duration::from_millis(100)).unwrap_err();
            assert!(
                err.to_string().contains("timed out"),
                "unexpected error: {err}"
            );
            assert!(start.elapsed() < Duration::from_secs(2));
        }
    }
}
