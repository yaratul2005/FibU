//! Hardware layer — sync, auto-detection, capabilities, free-hand.
//!
//! Detection is std-only and honest: platform, architecture, CPU core
//! count, host name, and environment-reported CPU model. Anything the
//! standard library cannot see (RAM size, GPU model, camera devices)
//! is reported as a capability with an explicit status instead of a
//! guessed value.
//!
//! Hardware sync: a snapshot (inventory + capability states + a DNA
//! fingerprint of the whole snapshot) persisted to fibu-hardware.txt,
//! so the mind can notice when the machine underneath it changes.
//!
//! Free-hand mode: direct access to any driver or hardware tool on the
//! machine (pnputil, devcon, systeminfo, lsusb, ... pick your OS). It
//! is OFF by default, must be explicitly enabled, every execution is
//! logged to the error/sustain log by the caller, and commands time
//! out after 30 seconds. Free-hand is power with a paper trail.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------- auto-detection ----------

#[derive(Debug, Clone)]
pub struct SystemInfo {
    pub os: String,
    pub arch: String,
    pub cpu_cores: usize,
    pub cpu_model: String,
    pub host: String,
    pub env_keys: usize,
}

pub fn detect() -> SystemInfo {
    let cpu_model = std::env::var("PROCESSOR_IDENTIFIER")
        .or_else(|_| std::env::var("HOSTTYPE"))
        .unwrap_or_else(|_| "not reported by environment".to_string());
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "unknown-host".to_string());
    SystemInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        cpu_cores: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        cpu_model,
        host,
        env_keys: std::env::vars().count(),
    }
}

impl SystemInfo {
    pub fn describe(&self) -> String {
        format!("{} / {} · {} cpu core(s) · {} · host {} · {} env vars", self.os, self.arch, self.cpu_cores, self.cpu_model, self.host, self.env_keys)
    }
    /// DNA fingerprint of the detected inventory (change detector).
    pub fn fingerprint(&self) -> String {
        crate::dna::fingerprint_of(&format!("{} {} {} {} {}", self.os, self.arch, self.cpu_cores, self.cpu_model, self.host))
    }
}

// ---------- capabilities framework ----------

#[derive(Debug, Clone, PartialEq)]
pub enum CapStatus { Available, Degraded, Unavailable }

impl CapStatus {
    pub fn as_str(&self) -> &'static str {
        match self { Self::Available => "AVAILABLE", Self::Degraded => "DEGRADED", Self::Unavailable => "UNAVAILABLE" }
    }
}

#[derive(Debug, Clone)]
pub struct Capability {
    pub id: &'static str,
    pub name: &'static str,
    pub status: CapStatus,
    pub detail: String,
}

fn on_path(program: &str) -> bool {
    let exts: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat", ""] } else { &[""] };
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            for ext in exts {
                if dir.join(format!("{program}{ext}")).exists() { return true; }
            }
        }
    }
    false
}

fn serial_ports() -> Vec<String> {
    let mut out = Vec::new();
    if cfg!(windows) {
        for i in 1..=16 {
            // Existence probe is unreliable for COM ports in std-only Rust;
            // report the scan range instead of inventing devices.
            let _ = i;
        }
    } else if let Ok(entries) = fs::read_dir("/dev") {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("ttyUSB") || name.starts_with("ttyACM") || name.starts_with("ttyS") { out.push(name); }
        }
    }
    out
}

/// Probe every registered capability against the live machine.
pub fn capabilities(info: &SystemInfo) -> Vec<Capability> {
    let gpu_req = std::env::var("FIBU_GPU").unwrap_or_else(|_| "cpu".to_string());
    let ports = serial_ports();
    vec![
        Capability { id: "HW-CPU", name: "cpu compute", status: CapStatus::Available, detail: format!("{} core(s), {}", info.cpu_cores, info.arch) },
        Capability { id: "HW-FS", name: "filesystem state", status: CapStatus::Available, detail: "state files readable/writable (checked by hardware check)".into() },
        Capability { id: "HW-GPU", name: "gpu acceleration", status: if gpu_req.eq_ignore_ascii_case("wgpu") { CapStatus::Degraded } else { CapStatus::Unavailable }, detail: crate::gpu::status() },
        Capability { id: "HW-CAM", name: "camera / nebula eye capture", status: CapStatus::Unavailable, detail: "no capture backend in this build; synthetic + file sources (fibu eye)".into() },
        Capability { id: "HW-MIC", name: "microphone capture", status: CapStatus::Unavailable, detail: "no capture backend in this build; WAV file analysis (fibu hear)".into() },
        Capability { id: "HW-NET", name: "network egress", status: CapStatus::Degraded, detail: "research uses curl for registered HTTPS text sources (fibu harness research)".into() },
        Capability { id: "HW-SER", name: "serial ports", status: if ports.is_empty() { CapStatus::Degraded } else { CapStatus::Available }, detail: if ports.is_empty() { "no ttyUSB/ttyACM devices found (Windows COM scan needs free-hand)".into() } else { ports.join(", ") } },
        Capability { id: "HW-TOOL", name: "rust toolchain", status: if on_path("cargo") { CapStatus::Available } else { CapStatus::Degraded }, detail: if on_path("cargo") { "cargo on PATH".into() } else { "cargo not on PATH (FibU dev machines may need the GNU toolchain path)".into() } },
        Capability { id: "HW-FREE", name: "free-hand driver access", status: CapStatus::Degraded, detail: "guarded exec framework present; enable with: fibu hardware freehand enable".into() },
    ]
}

pub fn capability_report(info: &SystemInfo) -> String {
    let mut out = vec![format!("detected: {}", info.describe()), "capabilities:".to_string()];
    for c in capabilities(info) {
        out.push(format!("  {:<8} {:<12} {} — {}", c.id, c.status.as_str(), c.name, c.detail));
    }
    out.join("\n")
}

// ---------- hardware sync ----------

#[derive(Debug, Clone, Default)]
pub struct SyncSnapshot {
    pub fingerprint: String,
    pub synced_unix: u64,
    pub summary: String,
}

pub fn sync(path: &str, info: &SystemInfo) -> SyncSnapshot {
    let caps = capabilities(info);
    let avail = caps.iter().filter(|c| c.status == CapStatus::Available).count();
    let summary = format!("{} | capabilities {}/{} available", info.describe(), avail, caps.len());
    let snap = SyncSnapshot { fingerprint: info.fingerprint(), synced_unix: crate::self_state::now_unix(), summary: summary.clone() };
    let body = format!("fingerprint={}\nsynced_unix={}\nsummary={}\n", snap.fingerprint, snap.synced_unix, snap.summary.replace('\n', " "));
    let _ = fs::write(path, body);
    snap
}

pub fn load_snapshot(path: &str) -> Option<SyncSnapshot> {
    if !Path::new(path).exists() { return None; }
    let mut snap = SyncSnapshot::default();
    for line in fs::read_to_string(path).unwrap_or_default().lines() {
        let mut parts = line.splitn(2, '=');
        if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
            match k {
                "fingerprint" => snap.fingerprint = v.to_string(),
                "synced_unix" => snap.synced_unix = v.parse().unwrap_or(0),
                "summary" => snap.summary = v.to_string(),
                _ => {}
            }
        }
    }
    Some(snap)
}

/// Drift check: has the machine changed since the last sync?
pub fn drift(path: &str, info: &SystemInfo) -> String {
    match load_snapshot(path) {
        None => "no sync snapshot yet — run: fibu hardware sync".to_string(),
        Some(s) if s.fingerprint == info.fingerprint() => format!("in sync (fingerprint {}, synced unix {})", s.fingerprint, s.synced_unix),
        Some(s) => format!("DRIFT: machine changed since sync (was {}, now {}) — run: fibu hardware sync", s.fingerprint, info.fingerprint()),
    }
}

// ---------- free-hand mode ----------

#[derive(Debug, Clone)]
pub struct FreeHand { pub enabled: bool, path: String }

impl FreeHand {
    pub fn load(path: &str) -> Self {
        let enabled = fs::read_to_string(path).map(|s| s.trim() == "enabled").unwrap_or(false);
        Self { enabled, path: path.to_string() }
    }
    pub fn set(&mut self, enabled: bool) {
        self.enabled = enabled;
        let _ = fs::write(&self.path, if enabled { "enabled" } else { "disabled" });
    }
}

#[derive(Debug)]
pub struct ExecOutcome { pub code: Option<i32>, pub stdout: String, pub stderr: String, pub timed_out: bool }

/// Run any program with arguments (driver tools included), 30 s cap.
/// This is the free-hand primitive: powerful, explicit, and logged by
/// the caller. No shell interpolation — program + argv only.
pub fn exec_freehand(argv: &[String]) -> Result<ExecOutcome, String> {
    exec_with_timeout(argv, Duration::from_secs(30))
}

/// Runs argv and kills the started process if it outlives `limit`.
/// Processes that it started itself are not tracked.
fn exec_with_timeout(argv: &[String], limit: Duration) -> Result<ExecOutcome, String> {
    if argv.is_empty() { return Err("no command given".into()); }
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("cannot start {}: {e}", argv[0]))?;
    let out_rx = drain(child.stdout.take());
    let err_rx = drain(child.stderr.take());
    let deadline = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? { break Some(status); }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    // A grandchild can keep a pipe open, so never wait on output forever.
    let text = |rx: mpsc::Receiver<Vec<u8>>, max: usize| -> String {
        let bytes = rx.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
        String::from_utf8_lossy(&bytes).chars().take(max).collect()
    };
    let timed_out = status.is_none();
    let mut stderr = text(err_rx, 2000);
    if timed_out { stderr.push_str("timed out, process killed (see problem P053)"); }
    Ok(ExecOutcome { code: status.and_then(|s| s.code()), stdout: text(out_rx, 4000), stderr, timed_out })
}

fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = pipe { let _ = pipe.read_to_end(&mut buf); }
        let _ = tx.send(buf);
    });
    rx
}

/// Append one line to the free-hand audit log.
pub fn audit(path: &str, entry: &str) -> std::io::Result<()> {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut file = fs::OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{secs}|{}", entry.escape_debug())
}

// ---------- issue check framework ----------

#[derive(Debug, Clone)]
pub struct Issue { pub level: &'static str, pub id: String, pub message: String }

/// Framework checks that do not need other subsystems' internals.
/// `extra` lets the caller append subsystem checks (galaxy verify etc).
pub fn base_checks(cfg: &crate::config::Config, info: &SystemInfo) -> Vec<Issue> {
    let mut out: Vec<Issue> = Vec::new();
    let mut push = |level: &'static str, id: &str, message: String| out.push(Issue { level, id: id.to_string(), message });

    // State directory writable?
    let probe = Path::new(&cfg.memory_path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let probe_file = if probe.as_os_str().is_empty() { Path::new("fibu-hw-probe.tmp").to_path_buf() } else { probe.join("fibu-hw-probe.tmp") };
    match fs::write(&probe_file, b"ok") {
        Ok(()) => { let _ = fs::remove_file(&probe_file); push("PASS", "HW-CHECK-FS", "state directory is writable".into()); }
        Err(e) => push("FAIL", "P050", format!("state directory not writable: {e}")),
    }
    if info.cpu_cores >= 2 { push("PASS", "HW-CHECK-CPU", format!("{} cores for parallel work", info.cpu_cores)); }
    else { push("WARN", "HW-CHECK-CPU", "single-core machine: expect slow builds".into()); }
    if on_path("cargo") { push("PASS", "HW-CHECK-TOOL", "cargo found on PATH".into()); }
    else { push("WARN", "P051", "cargo not on PATH — builds need the toolchain bin dir added".into()); }
    let _ = BTreeMap::<String, String>::new(); // (kept for future env diffing)
    out
}

pub fn issue_report(issues: &[Issue]) -> String {
    if issues.is_empty() { return "hardware check: no issues".to_string(); }
    issues.iter().map(|i| format!("  {:<5} {:<14} {}", i.level, i.id, i.message)).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_finds_cores_and_fingerprint_is_stable() {
        let info = detect();
        assert!(info.cpu_cores >= 1);
        assert_eq!(info.fingerprint(), info.fingerprint());
        assert!(!capabilities(&info).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn timeout_kills_the_process() {
        let start = std::time::Instant::now();
        let out = exec_with_timeout(&["sleep".into(), "10".into()], std::time::Duration::from_millis(100)).unwrap();
        assert!(out.timed_out);
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn audit_appends_one_line_per_entry() {
        let p = std::env::temp_dir().join(format!("fibu-audit-test-{}.log", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let path = p.to_str().unwrap();
        audit(path, "start a\nb").unwrap();
        audit(path, "exit 0").unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap().lines().count(), 2);
    }

    #[test]
    fn freehand_defaults_off_and_toggles() {
        let p = std::env::temp_dir().join(format!("fibu-freehand-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let path = p.to_str().unwrap().to_string();
        let mut fh = FreeHand::load(&path);
        assert!(!fh.enabled);
        fh.set(true);
        assert!(FreeHand::load(&path).enabled);
    }

    #[test]
    fn sync_snapshot_roundtrips() {
        let p = std::env::temp_dir().join(format!("fibu-hw-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let info = detect();
        let snap = sync(p.to_str().unwrap(), &info);
        let loaded = load_snapshot(p.to_str().unwrap()).unwrap();
        assert_eq!(loaded.fingerprint, snap.fingerprint);
    }
}
