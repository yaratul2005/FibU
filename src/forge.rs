//! Forge: verified C/C++ code collection.
//!
//! The forge is FibU's code-verification loop. A producer (a code model in
//! the Kaggle driver, or a person) drops candidate function bodies into
//! `candidates/<task>/<n>.cpp`. `fibu forge verify` screens each body,
//! compiles `prompt + body + tests` with the system C++ compiler, runs it with
//! a time limit and an output cap, and keeps only candidates whose asserts
//! pass. Passing programs land in `solved/`, every attempt leaves a `.log`.
//!
//! Honesty boundary: FibU does not write the candidates. The forge decides
//! what is correct and remembers it. The screen is a coarse filter, not a
//! sandbox; run it only inside a disposable container such as a Kaggle
//! session. See docs/FORGE.md.

use crate::{
    config::Config,
    data::DataCloud,
    forge_tasks, galaxy, validate,
};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_BODY_BYTES: usize = 32 * 1024;
const MAX_LOG_BYTES: usize = 16 * 1024;
const COMPILE_TIMEOUT_SECS: u64 = 120;
const DEFAULT_RUN_TIMEOUT_SECS: u64 = 10;

/// Identifiers a candidate body may not use. This is a screen against
/// accidental or careless I/O and process control, not a security boundary.
const FORBIDDEN: &[&str] = &[
    "system", "popen", "fork", "vfork", "posix_spawn", "execl", "execle", "execlp", "execv",
    "execve", "execvp", "execvpe", "fexecve", "socket", "fopen", "freopen", "ofstream",
    "ifstream", "fstream", "filesystem", "unlink", "getenv", "asm", "__asm", "__asm__",
    "dlopen", "ptrace", "syscall", "open", "openat", "creat", "main",
];

// ---------------------------------------------------------------- screening

/// Blank out comments, string and character literals so brace counting and
/// identifier checks only see real code. Rejects constructs the scanner could
/// disagree with the compiler about.
fn strip_literals(body: &str) -> Result<String, String> {
    let c: Vec<char> = body.chars().collect();
    let mut out = String::with_capacity(body.len());
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        let next = c.get(i + 1).copied();
        if ch == '/' && next == Some('/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '/' && next == Some('*') {
            i += 2;
            loop {
                if i + 1 >= c.len() {
                    return Err("unterminated block comment".into());
                }
                if c[i] == '*' && c[i + 1] == '/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            out.push(' ');
        } else if ch == '"' {
            if i > 0 && c[i - 1] == 'R' {
                return Err("raw string literals are not allowed".into());
            }
            i += 1;
            loop {
                match c.get(i) {
                    None | Some('\n') => return Err("unterminated string literal".into()),
                    Some('\\') => i += 2,
                    Some('"') => {
                        i += 1;
                        break;
                    }
                    Some(_) => i += 1,
                }
            }
            out.push(' ');
        } else if ch == '\'' {
            // A quote inside a numeric token is a digit separator (1'000).
            let mut j = i;
            while j > 0 && (c[j - 1].is_alphanumeric() || c[j - 1] == '_' || c[j - 1] == '\'') {
                j -= 1;
            }
            if j < i && c[j].is_ascii_digit() {
                out.push('\'');
                i += 1;
                continue;
            }
            i += 1;
            loop {
                match c.get(i) {
                    None | Some('\n') => return Err("unterminated character literal".into()),
                    Some('\\') => i += 2,
                    Some('\'') => {
                        i += 1;
                        break;
                    }
                    Some(_) => i += 1,
                }
            }
            out.push(' ');
        } else {
            out.push(ch);
            i += 1;
        }
    }
    Ok(out)
}

/// Check that `body` is only the inside of the function: balanced braces that
/// never close the function early, no preprocessor, and no forbidden names.
pub fn screen_body(body: &str) -> Result<(), String> {
    if body.trim().is_empty() {
        return Err("empty body".into());
    }
    if body.len() > MAX_BODY_BYTES {
        return Err(format!("body exceeds {MAX_BODY_BYTES} bytes"));
    }
    if body.contains('\0') {
        return Err("body contains a NUL byte".into());
    }
    if body.contains("\\\n") || body.contains("\\\r") {
        return Err("line continuations are not allowed".into());
    }
    let code = strip_literals(body)?;
    for bad in ["<%", "%>", "%:", "??"] {
        if code.contains(bad) {
            return Err(format!("digraph/trigraph `{bad}` is not allowed"));
        }
    }
    let mut depth: i64 = 0;
    for ch in code.chars() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth < 0 {
                    return Err("body closes the function early (unbalanced `}`)".into());
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err("unbalanced braces".into());
    }
    if code.lines().any(|l| l.trim_start().starts_with('#')) {
        return Err("preprocessor directives are not allowed in a body".into());
    }
    let mut ident = String::new();
    for ch in code.chars().chain(std::iter::once(' ')) {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            ident.push(ch);
        } else if !ident.is_empty() {
            if FORBIDDEN.contains(&ident.as_str()) {
                return Err(format!("forbidden identifier `{ident}`"));
            }
            ident.clear();
        }
    }
    Ok(())
}

pub fn assemble(prompt: &str, body: &str, tests: &str) -> String {
    let mut program = String::with_capacity(prompt.len() + body.len() + tests.len() + 2);
    program.push_str(prompt);
    if !prompt.ends_with('\n') {
        program.push('\n');
    }
    program.push_str(body);
    if !body.ends_with('\n') {
        program.push('\n');
    }
    program.push_str(tests);
    program
}

// ---------------------------------------------------------- compile and run

#[derive(Debug)]
pub struct Outcome {
    pub passed: bool,
    pub stage: &'static str,
    pub output: String,
}

impl Outcome {
    fn render(&self) -> String {
        if self.passed {
            "PASS\n".to_string()
        } else {
            format!("FAIL {}\n{}", self.stage, self.output)
        }
    }
}

fn compiler() -> Option<String> {
    let list: Vec<String> = match env::var("CXX") {
        Ok(c) if !c.trim().is_empty() => vec![c.trim().to_string()],
        _ => vec!["g++".into(), "c++".into(), "clang++".into()],
    };
    list.into_iter().find(|c| {
        Command::new(c)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    })
}

/// Sanitizers default on for Linux, where g++ and clang ship them.
/// FIBU_FORGE_SANITIZE=0 or 1 overrides.
fn sanitize_enabled() -> bool {
    match env::var("FIBU_FORGE_SANITIZE").ok().as_deref() {
        Some("0") => false,
        Some("1") => true,
        _ => cfg!(target_os = "linux"),
    }
}

fn read_capped<R: Read>(mut reader: R, sink: Arc<Mutex<Vec<u8>>>) {
    let mut buf = [0u8; 4096];
    loop {
        match reader.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if let Ok(mut s) = sink.lock() {
                    let room = MAX_LOG_BYTES.saturating_sub(s.len());
                    s.extend_from_slice(&buf[..n.min(room)]);
                }
            }
        }
    }
}

struct Finished {
    code: Option<i32>,
    timed_out: bool,
    output: String,
}

/// Run a command with a wall-clock limit. Output is read on helper threads and
/// capped, so a candidate that prints forever cannot fill memory or disk.
fn run_limited(mut cmd: Command, secs: u64) -> Result<Finished, String> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let program = format!("{:?}", cmd.get_program());
    let mut child = cmd.spawn().map_err(|e| format!("cannot start {program}: {e}"))?;
    let sink = Arc::new(Mutex::new(Vec::new()));
    let mut readers = Vec::new();
    if let Some(out) = child.stdout.take() {
        let s = Arc::clone(&sink);
        readers.push(thread::spawn(move || read_capped(out, s)));
    }
    if let Some(err) = child.stderr.take() {
        let s = Arc::clone(&sink);
        readers.push(thread::spawn(move || read_capped(err, s)));
    }
    let deadline = Instant::now() + Duration::from_secs(secs);
    let (mut code, mut timed_out) = (None, false);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                code = status.code();
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                thread::sleep(Duration::from_millis(15));
            }
            Err(e) => return Err(format!("wait failed: {e}")),
        }
    }
    if !timed_out {
        // A killed compiler can leave grandchildren holding the pipe, so only
        // join readers after a normal exit.
        for r in readers {
            let _ = r.join();
        }
    }
    let bytes = sink.lock().map(|s| s.clone()).unwrap_or_default();
    Ok(Finished { code, timed_out, output: String::from_utf8_lossy(&bytes).into_owned() })
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new() -> Result<Self, String> {
        let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let dir = env::temp_dir().join(format!("fibu-forge-{}-{n}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        Ok(Self(dir))
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn truncate(mut text: String) -> String {
    if text.len() > MAX_LOG_BYTES {
        let mut end = MAX_LOG_BYTES;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str("\n...[truncated]");
    }
    text
}

/// Compile and run one assembled program in a throwaway directory.
pub fn verify_program(cxx: &str, program: &str, run_secs: u64, sanitize: bool) -> Result<Outcome, String> {
    let tmp = TempDir::new()?;
    let src = tmp.0.join("candidate.cpp");
    let exe = tmp.0.join(if cfg!(windows) { "candidate.exe" } else { "candidate" });
    fs::write(&src, program).map_err(|e| format!("cannot write source: {e}"))?;

    let mut compile = Command::new(cxx);
    compile.args(["-std=c++17", "-O1", "-w", "-pipe"]);
    if sanitize {
        compile.args(["-g", "-fsanitize=address,undefined", "-fno-sanitize-recover=all"]);
    }
    compile.arg("-o").arg(&exe).arg(&src);
    let built = run_limited(compile, COMPILE_TIMEOUT_SECS)?;
    if built.timed_out {
        return Ok(Outcome { passed: false, stage: "compile-timeout", output: truncate(built.output) });
    }
    if built.code != Some(0) || !exe.exists() {
        return Ok(Outcome { passed: false, stage: "compile", output: truncate(built.output) });
    }

    let mut run = if cfg!(target_os = "linux") {
        // Cap the size of any file the program could write.
        let mut c = Command::new("sh");
        c.arg("-c").arg("ulimit -f 1024 2>/dev/null; exec \"$0\"").arg(&exe);
        c
    } else {
        Command::new(&exe)
    };
    run.current_dir(&tmp.0);
    if cfg!(windows) {
        for name in ["HF_TOKEN", "HUGGING_FACE_HUB_TOKEN", "KAGGLE_KEY", "KAGGLE_USERNAME"] {
            run.env_remove(name);
        }
    } else {
        // Candidate code never sees the driver's secrets.
        run.env_clear();
    }
    run.env("ASAN_OPTIONS", "detect_leaks=0").env("UBSAN_OPTIONS", "print_stacktrace=1");
    let ran = run_limited(run, run_secs)?;
    if ran.timed_out {
        return Ok(Outcome { passed: false, stage: "timeout", output: truncate(ran.output) });
    }
    if ran.code == Some(0) {
        Ok(Outcome { passed: true, stage: "ok", output: String::new() })
    } else {
        let note = match ran.code {
            Some(c) => format!("exit code {c}\n"),
            None => "terminated by a signal\n".to_string(),
        };
        Ok(Outcome { passed: false, stage: "run", output: truncate(format!("{note}{}", ran.output)) })
    }
}

// ------------------------------------------------------------- file layout

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 120
        && !name.starts_with('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn sorted_entries(dir: &Path, want_dir: bool, suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir() == want_dir)
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.ends_with(suffix) && valid_name(n))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

struct Lock(PathBuf);
impl Lock {
    fn acquire(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let path = dir.join("forge.lock");
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| format!("cannot acquire {} (another forge run, or a stale lock after a crash): {e}", path.display()))?;
        Ok(Self(path))
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn read_label(task_dir: &Path) -> String {
    fs::read_to_string(task_dir.join("source.txt"))
        .ok()
        .and_then(|t| t.lines().next().map(|l| l.trim().replace('|', "/")))
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Write the built-in tasks without overwriting existing ones.
pub fn init_builtin(dir: &Path) -> Result<usize, String> {
    let mut written = 0;
    for task in forge_tasks::TASKS {
        let td = dir.join("tasks").join(task.name);
        if td.join("prompt.cpp").exists() {
            continue;
        }
        fs::create_dir_all(&td).map_err(|e| format!("cannot create {}: {e}", td.display()))?;
        fs::write(td.join("prompt.cpp"), task.prompt).map_err(|e| e.to_string())?;
        fs::write(td.join("tests.cpp"), task.tests).map_err(|e| e.to_string())?;
        fs::write(td.join("source.txt"), format!("{}\n", forge_tasks::SOURCE)).map_err(|e| e.to_string())?;
        written += 1;
    }
    Ok(written)
}

fn record_solution(dir: &Path, name: &str, candidate: &str, program: &str, label: &str) -> Result<(), String> {
    let solved = dir.join("solved");
    fs::create_dir_all(&solved).map_err(|e| e.to_string())?;
    fs::write(solved.join(format!("{name}.cpp")), program).map_err(|e| e.to_string())?;
    let mut index = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("solved.tsv"))
        .map_err(|e| e.to_string())?;
    writeln!(
        index,
        "{name}|{}|{candidate}|{}|{}|{label}",
        galaxy::fingerprint(program.as_bytes()),
        program.len(),
        unix_now()
    )
    .map_err(|e| e.to_string())
}

/// Verify every candidate that has no `.log` yet. Returns a summary.
pub fn verify_all(cfg: &Config, run_secs: u64, limit: Option<usize>) -> Result<String, String> {
    let dir = Path::new(&cfg.forge_path);
    let cxx = compiler().ok_or("no C++ compiler found; install g++ or set CXX")?;
    let sanitize = sanitize_enabled();
    let _lock = Lock::acquire(dir)?;
    let (mut seen, mut passed, mut failed, mut screened) = (0usize, 0usize, 0usize, 0usize);
    'tasks: for name in sorted_entries(&dir.join("tasks"), true, "") {
        if dir.join("solved").join(format!("{name}.cpp")).exists() {
            continue;
        }
        let task = dir.join("tasks").join(&name);
        let (Ok(prompt), Ok(tests)) =
            (fs::read_to_string(task.join("prompt.cpp")), fs::read_to_string(task.join("tests.cpp")))
        else {
            continue;
        };
        let label = read_label(&task);
        let cdir = dir.join("candidates").join(&name);
        for file in sorted_entries(&cdir, false, ".cpp") {
            if limit.is_some_and(|l| seen >= l) {
                break 'tasks;
            }
            let log = cdir.join(format!("{file}.log"));
            if log.exists() {
                continue;
            }
            seen += 1;
            let body = match fs::read_to_string(cdir.join(&file)) {
                Ok(b) => b,
                Err(e) => {
                    let _ = fs::write(&log, format!("FAIL read\n{e}\n"));
                    failed += 1;
                    continue;
                }
            };
            if let Err(reason) = screen_body(&body) {
                let _ = fs::write(&log, format!("FAIL screen\n{reason}\n"));
                screened += 1;
                failed += 1;
                continue;
            }
            let program = assemble(&prompt, &body, &tests);
            let outcome = verify_program(&cxx, &program, run_secs, sanitize)?;
            fs::write(&log, outcome.render()).map_err(|e| format!("cannot write {}: {e}", log.display()))?;
            if outcome.passed {
                record_solution(dir, &name, &file, &program, &label)?;
                passed += 1;
                continue 'tasks;
            }
            failed += 1;
        }
    }
    Ok(format!(
        "forge verify: {seen} candidate(s) checked with {cxx} (sanitizers {}): {passed} passed, {failed} failed ({screened} rejected by the screen)",
        if sanitize { "on" } else { "off" }
    ))
}

pub fn status(dir: &Path) -> String {
    let tasks = sorted_entries(&dir.join("tasks"), true, "");
    let solved: Vec<String> = sorted_entries(&dir.join("solved"), false, ".cpp")
        .into_iter()
        .map(|f| f.trim_end_matches(".cpp").to_string())
        .collect();
    let (mut attempts, mut failed) = (0usize, 0usize);
    for t in &tasks {
        for file in sorted_entries(&dir.join("candidates").join(t), false, ".log") {
            attempts += 1;
            let log = fs::read_to_string(dir.join("candidates").join(t).join(&file)).unwrap_or_default();
            if log.starts_with("FAIL") {
                failed += 1;
            }
        }
    }
    let unsolved: Vec<&String> = tasks.iter().filter(|t| !solved.contains(t)).collect();
    let mut out = format!(
        "forge: {}\n  tasks    : {}\n  solved   : {} ({} unsolved)\n  attempts : {attempts} verified, {failed} failed",
        dir.display(),
        tasks.len(),
        solved.len(),
        unsolved.len()
    );
    if !unsolved.is_empty() {
        let shown: Vec<&str> = unsolved.iter().take(15).map(|s| s.as_str()).collect();
        out.push_str(&format!(
            "\n  unsolved : {}{}",
            shown.join(", "),
            if unsolved.len() > 15 { ", ..." } else { "" }
        ));
    }
    out
}

fn doc_line(prompt: &str) -> String {
    let words: Vec<&str> = prompt
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("//"))
        .map(|l| l.trim_start_matches('/').trim())
        .filter(|l| !l.is_empty() && !l.starts_with(">>>") && !l.starts_with('('))
        .collect();
    let mut text = words.join(" ");
    if text.len() > 300 {
        let mut end = 300;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

/// Add one short summary chunk per newly solved task to the data cloud so
/// retrieval can find it. Solutions themselves stay in `solved/` because the
/// data cloud stores single-line text. Run it while `fibu auto` is stopped.
pub fn ingest(cfg: &Config) -> Result<String, String> {
    let dir = Path::new(&cfg.forge_path);
    let _lock = Lock::acquire(dir)?;
    let done_path = dir.join("ingested.tsv");
    let done = fs::read_to_string(&done_path).unwrap_or_default();
    let mut data = DataCloud::load(&cfg.data_path);
    let (mut added, mut skipped) = (0usize, 0usize);
    let mut log = OpenOptions::new().create(true).append(true).open(&done_path).map_err(|e| e.to_string())?;
    for line in fs::read_to_string(dir.join("solved.tsv")).unwrap_or_default().lines() {
        let f: Vec<&str> = line.split('|').collect();
        if f.len() < 6 || done.lines().any(|d| d == f[0]) {
            continue;
        }
        let prompt = fs::read_to_string(dir.join("tasks").join(f[0]).join("prompt.cpp")).unwrap_or_default();
        let text = format!(
            "Verified C++ solution {} ({}): {} Tested by the FibU forge, code fingerprint {}.",
            f[0],
            f[5],
            doc_line(&prompt),
            f[1]
        );
        if validate::validate_text(&text).is_accept() {
            match data.add_checked(&text, &format!("forge:{}", f[5])) {
                crate::data::AddOutcome::Added(_) => added += 1,
                _ => skipped += 1,
            }
        } else {
            skipped += 1;
        }
        writeln!(log, "{}", f[0]).map_err(|e| e.to_string())?;
    }
    Ok(format!("forge ingest: {added} summary chunk(s) added, {skipped} skipped (duplicate or rejected)"))
}

/// Prove the verifier on fixtures: a correct body must pass and the four bad
/// ones must fail at the expected stage. Uses its own temp directory.
pub fn selftest() -> Result<String, String> {
    let cxx = compiler().ok_or("no C++ compiler found; install g++ or set CXX")?;
    let sanitize = sanitize_enabled();
    let task = forge_tasks::TASKS
        .iter()
        .find(|t| t.name == forge_tasks::SELFTEST_TASK)
        .ok_or("selftest task missing")?;
    let mut report = format!("forge selftest with {cxx} (sanitizers {})\n", if sanitize { "on" } else { "off" });
    let mut bad = 0;
    let cases: [(&str, &str, &str); 5] = [
        ("correct body", forge_tasks::SELFTEST_GOOD, "ok"),
        ("wrong body", forge_tasks::SELFTEST_WRONG, "run"),
        ("infinite loop", forge_tasks::SELFTEST_HANG, "timeout"),
        ("forbidden call", forge_tasks::SELFTEST_FORBIDDEN, "screen"),
        ("function escape", forge_tasks::SELFTEST_ESCAPE, "screen"),
    ];
    for (label, body, expect) in cases {
        let stage = match screen_body(body) {
            Err(_) => "screen",
            Ok(()) => {
                let secs = if expect == "timeout" { 2 } else { DEFAULT_RUN_TIMEOUT_SECS };
                verify_program(&cxx, &assemble(task.prompt, body, task.tests), secs, sanitize)?.stage
            }
        };
        let ok = stage == expect;
        if !ok {
            bad += 1;
        }
        report.push_str(&format!("  {:<16} expected {:<8} got {:<8} {}\n", label, expect, stage, if ok { "OK" } else { "MISMATCH" }));
    }
    if bad > 0 {
        Err(format!("{report}selftest FAILED: {bad} mismatch(es)"))
    } else {
        report.push_str("selftest passed");
        Ok(report)
    }
}

fn parse_verify_opts(args: &[String]) -> Result<(u64, Option<usize>), String> {
    let (mut secs, mut limit) = (DEFAULT_RUN_TIMEOUT_SECS, None);
    let mut i = 0;
    while i < args.len() {
        let value = args.get(i + 1).and_then(|v| v.parse::<u64>().ok());
        match (args[i].as_str(), value) {
            ("--timeout", Some(v)) if (1..=120).contains(&v) => secs = v,
            ("--limit", Some(v)) if v >= 1 => limit = Some(v as usize),
            _ => return Err("usage: fibu forge verify [--timeout 1..120] [--limit N]".into()),
        }
        i += 2;
    }
    Ok((secs, limit))
}

pub fn command(cfg: &Config, args: &[String]) -> Result<(), String> {
    let dir = Path::new(&cfg.forge_path);
    match args.first().map(String::as_str).unwrap_or("status") {
        "status" if args.len() <= 1 => println!("{}", status(dir)),
        "init" if args.len() == 1 => {
            let _lock = Lock::acquire(dir)?;
            let n = init_builtin(dir)?;
            println!("forge init: {n} built-in task(s) written to {}", dir.join("tasks").display());
        }
        "verify" => {
            let (secs, limit) = parse_verify_opts(&args[1..])?;
            println!("{}", verify_all(cfg, secs, limit)?);
        }
        "ingest" if args.len() == 1 => println!("{}", ingest(cfg)?),
        "selftest" if args.len() == 1 => println!("{}", selftest()?),
        _ => return Err("usage: fibu forge status | init | verify [--timeout N] [--limit N] | ingest | selftest".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_accepts_plain_bodies() {
        assert!(screen_body("    int n = 0;\n    while (x) { x &= x - 1u; ++n; }\n    return n;\n").is_ok());
        assert!(screen_body("    // braces } in comments { are ignored\n    return \"}{\"[0] == '}' ? 1 : 0;\n").is_ok());
        assert!(screen_body("    long big = 1'000'000; return (int)(big & 1);\n").is_ok());
    }

    #[test]
    fn screen_rejects_escapes_and_calls() {
        assert!(screen_body("").is_err());
        assert!(screen_body("    return 0;\n}\nint evil() {\n    return 1;\n").is_err());
        assert!(screen_body("    if (x) {\n        return 1;\n").is_err());
        assert!(screen_body("    system(\"ls\");\n    return 0;\n").is_err());
        assert!(screen_body("    std::ifstream f(\"x\");\n    return 0;\n").is_err());
        assert!(screen_body("#include <cstdio>\n    return 0;\n").is_err());
        assert!(screen_body("    return 0; // x \\\n}\n").is_err());
        assert!(screen_body("    auto s = R\"(}\";\n    return 0;\n").is_err());
        assert!(screen_body("    char c = L'{'; }\n    return 0;\n").is_err());
        assert!(screen_body("    int main = 0; return main;\n").is_err());
        assert!(screen_body("    /* unterminated\n    return 0;\n").is_err());
    }

    #[test]
    fn digit_separator_is_not_a_char_literal() {
        let code = strip_literals("int a = 1'000; int b = 2'0;").unwrap();
        assert!(code.contains("1'000"));
    }

    #[test]
    fn builtin_tasks_follow_the_layout() {
        let mut names = Vec::new();
        for t in forge_tasks::TASKS {
            assert!(valid_name(t.name), "{}", t.name);
            assert!(!names.contains(&t.name), "duplicate {}", t.name);
            names.push(t.name);
            assert!(t.prompt.trim_end().ends_with('{'), "{} prompt must end at the opening brace", t.name);
            assert!(t.tests.starts_with('}'), "{} tests must start with the closing brace", t.name);
            assert!(t.tests.contains("int main"), "{} needs a main", t.name);
            let signature = t.prompt.trim_end().lines().last().unwrap_or("");
            let function = signature.split('(').next().and_then(|s| s.split_whitespace().last()).unwrap_or("");
            assert!(!function.is_empty(), "{} has no parsable signature", t.name);
            assert!(t.tests.contains(&format!("{function}(")), "{} tests never call {function}", t.name);
        }
        assert!(forge_tasks::TASKS.iter().any(|t| t.name == forge_tasks::SELFTEST_TASK));
    }

    #[test]
    fn selftest_fixtures_screen_as_expected() {
        assert!(screen_body(forge_tasks::SELFTEST_GOOD).is_ok());
        assert!(screen_body(forge_tasks::SELFTEST_WRONG).is_ok());
        assert!(screen_body(forge_tasks::SELFTEST_HANG).is_ok());
        assert!(screen_body(forge_tasks::SELFTEST_FORBIDDEN).is_err());
        assert!(screen_body(forge_tasks::SELFTEST_ESCAPE).is_err());
    }

    #[test]
    fn assemble_joins_prompt_body_tests() {
        let p = assemble("int f() {", "return 1;", "}\nint main(){}\n");
        assert_eq!(p, "int f() {\nreturn 1;\n}\nint main(){}\n");
    }

    #[test]
    fn names_are_path_safe() {
        assert!(valid_name("HumanEval_0_has_close_elements"));
        assert!(!valid_name("../x"));
        assert!(!valid_name(".hidden"));
        assert!(!valid_name("a/b"));
        assert!(!valid_name(""));
    }

    #[test]
    fn verifier_accepts_and_rejects_when_a_compiler_exists() {
        if compiler().is_none() {
            eprintln!("skipping: no C++ compiler on PATH");
            return;
        }
        let report = selftest().expect("verifier selftest");
        assert!(report.contains("selftest passed"));
    }

    #[test]
    fn init_is_idempotent_and_status_counts() {
        let tmp = TempDir::new().unwrap();
        let dir = tmp.0.join("forge");
        assert_eq!(init_builtin(&dir).unwrap(), forge_tasks::TASKS.len());
        assert_eq!(init_builtin(&dir).unwrap(), 0);
        let s = status(&dir);
        assert!(s.contains(&format!("tasks    : {}", forge_tasks::TASKS.len())), "{s}");
        assert!(s.contains("solved   : 0"), "{s}");
    }
}
