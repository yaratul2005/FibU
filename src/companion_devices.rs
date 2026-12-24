//! Local speech and camera adapters. Captured audio and frames are never stored.
use crate::binary;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub(super) fn decode(s: &str) -> Result<String, String> {
    if !s.is_ascii() {
        return Err("invalid device message".into());
    }
    String::from_utf8(binary::hex_to_bytes(s)?).map_err(|e| e.to_string())
}
fn response(line: &str) -> Result<&str, String> {
    let line = line.trim();
    if let Some(e) = line.strip_prefix("ERR|") {
        return Err(decode(e).unwrap_or_else(|_| "device error".into()));
    }
    Ok(line)
}
fn read_line(reader: &mut BufReader<ChildStdout>) -> Result<String, String> {
    let mut line = String::new();
    if reader.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
        return Err("device helper exited".into());
    }
    Ok(response(&line)?.to_string())
}
#[cfg(any(windows, test))]
fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = ((c[0] as u32) << 16)
            | ((c.get(1).copied().unwrap_or(0) as u32) << 8)
            | c.get(2).copied().unwrap_or(0) as u32;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if c.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
#[cfg(windows)]
fn speech_command(mode: &str, language: Option<&str>) -> Command {
    use std::os::windows::process::CommandExt;
    let utf16: Vec<u8> = include_str!("../assets/companion_speech.ps1")
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-EncodedCommand",
        &base64(&utf16),
    ])
    .env("FIBU_COMPANION_MODE", mode)
    .creation_flags(0x08000000);
    if let Some(lang) = language {
        cmd.env("FIBU_SPEECH_CULTURE", lang);
    } else {
        cmd.env_remove("FIBU_SPEECH_CULTURE");
    }
    cmd
}
#[cfg(not(windows))]
fn speech_command(_: &str, _: Option<&str>) -> Command {
    Command::new("unsupported-windows-speech")
}

pub(super) fn devices() -> Result<Vec<String>, String> {
    if !cfg!(windows) {
        return Err("voice input currently requires Windows Desktop Speech".into());
    }
    let output = speech_command("devices", None)
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut list = Vec::new();
    for line in text.lines() {
        let line = response(line)?;
        if let Some(s) = line.strip_prefix("DEVICE|") {
            list.push(decode(s)?);
        }
    }
    if !text.lines().any(|s| s.trim() == "DONE") {
        return Err("speech device helper failed".into());
    }
    Ok(list)
}
pub(super) struct Voice {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}
impl Voice {
    pub(super) fn start(language: Option<&str>) -> Result<Self, String> {
        if !cfg!(windows) {
            return Err("voice input currently requires Windows Desktop Speech; use companion chat for text".into());
        }
        let mut child = speech_command("voice", language)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| e.to_string())?;
        let input = child.stdin.take().ok_or("missing speech input")?;
        let mut output = BufReader::new(child.stdout.take().ok_or("missing speech output")?);
        match read_line(&mut output) {
            Ok(s) if s == "READY" => Ok(Self {
                child,
                input,
                output,
            }),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                Err(result
                    .err()
                    .unwrap_or_else(|| "speech helper failed to start".into()))
            }
        }
    }
    fn request(&mut self, request: &str) -> Result<String, String> {
        writeln!(self.input, "{request}")
            .and_then(|_| self.input.flush())
            .map_err(|e| e.to_string())?;
        read_line(&mut self.output)
    }
    pub(super) fn speak(&mut self, text: &str) -> Result<(), String> {
        let reply = self.request(&format!("SPEAK|{}", binary::bytes_to_hex(text.as_bytes())))?;
        if reply == "DONE" {
            Ok(())
        } else {
            Err("unexpected speech response".into())
        }
    }
    pub(super) fn listen(&mut self) -> Result<Option<(String, f64)>, String> {
        let reply = self.request("LISTEN")?;
        if reply == "SILENCE" {
            return Ok(None);
        }
        let f: Vec<_> = reply.split('|').collect();
        if f.len() != 3 || f[0] != "HEARD" {
            return Err("unexpected recognition response".into());
        }
        let confidence = f[1].parse().map_err(|_| "invalid confidence")?;
        Ok(Some((decode(f[2])?, confidence)))
    }
}
impl Drop for Voice {
    fn drop(&mut self) {
        let _ = writeln!(self.input, "QUIT");
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
#[derive(Clone, Debug, Default)]
pub(super) struct Observation {
    pub faces: usize,
    pub brightness: u8,
    pub motion: u8,
}
fn observation(line: &str) -> Option<Observation> {
    let f: Vec<_> = line.trim().split('|').collect();
    if f.len() != 4 || f[0] != "OBS" {
        return None;
    }
    let (faces, brightness, motion) = (f[1].parse().ok()?, f[2].parse().ok()?, f[3].parse().ok()?);
    if brightness > 100 || motion > 100 {
        return None;
    }
    Some(Observation {
        faces,
        brightness,
        motion,
    })
}
#[derive(Clone, Default)]
struct CameraState {
    observation: Option<(Observation, Instant)>,
    error: Option<String>,
}
pub(super) struct Camera {
    child: Child,
    state: Arc<Mutex<CameraState>>,
    reader: Option<JoinHandle<()>>,
}
impl Camera {
    pub(super) fn start(python: &str, index: u32) -> Result<Self, String> {
        let mut child = Command::new(python)
            .args([
                "-u",
                "-c",
                include_str!("../assets/companion_camera.py"),
                &index.to_string(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("cannot start camera helper: {e}"))?;
        let mut output = BufReader::new(child.stdout.take().ok_or("missing camera output")?);
        match read_line(&mut output) {
            Ok(s) if s == "READY" => (),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(result
                    .err()
                    .unwrap_or_else(|| "camera helper failed".into()));
            }
        }
        let state = Arc::new(Mutex::new(CameraState::default()));
        let shared = Arc::clone(&state);
        let reader = thread::spawn(move || loop {
            match read_line(&mut output) {
                Ok(line) => {
                    if let Some(obs) = observation(&line) {
                        if let Ok(mut s) = shared.lock() {
                            s.observation = Some((obs, Instant::now()));
                        }
                    }
                }
                Err(e) => {
                    if let Ok(mut s) = shared.lock() {
                        s.error = Some(e);
                    }
                    break;
                }
            }
        });
        Ok(Self {
            child,
            state,
            reader: Some(reader),
        })
    }
    pub(super) fn latest(&self) -> Result<Option<Observation>, String> {
        let s = self.state.lock().map_err(|_| "camera state unavailable")?;
        if let Some(e) = &s.error {
            return Err(e.clone());
        }
        Ok(s.observation
            .as_ref()
            .filter(|(_, t)| t.elapsed() < Duration::from_secs(5))
            .map(|(o, _)| o.clone()))
    }
}
impl Drop for Camera {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(t) = self.reader.take() {
            let _ = t.join();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protocols_are_decoded() {
        assert_eq!(base64(b"hello"), "aGVsbG8=");
        assert_eq!(decode("e0a6ac").unwrap(), "ব");
        assert!(response("ERR|6661696c").is_err());
        assert_eq!(observation("OBS|2|65|14").unwrap().faces, 2);
        assert!(observation("OBS|2|101|0").is_none());
    }
}
