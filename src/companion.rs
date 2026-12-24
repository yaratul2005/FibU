//! An owner-controlled, turn-taking voice and camera session.
#[path = "companion_devices.rs"]
mod devices;
#[path = "companion_dialogue.rs"]
mod dialogue;

use crate::config::Config;
use devices::{decode, Camera, Voice};
use dialogue::{Action, Dialogue, Owner};
use std::{
    fs,
    io::{self, BufRead, Write},
    path::PathBuf,
    time::{Duration, Instant},
};

struct OwnerLock(fs::File);
impl OwnerLock {
    fn acquire() -> Result<Self, String> {
        let mut path = dialogue::owner_path().into_os_string();
        path.push(".lock");
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(PathBuf::from(path))
            .map_err(|e| e.to_string())?;
        file.try_lock()
            .map_err(|_| "another owner session is editing these details")?;
        Ok(Self(file))
    }
}
impl Drop for OwnerLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

struct Options {
    internet: bool,
    camera: Option<u32>,
    python: String,
    language: Option<String>,
    idle: u64,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            internet: false,
            camera: None,
            python: "python".into(),
            language: None,
            idle: 45,
        }
    }
}
impl Options {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut o = Self::default();
        let mut i = 0;
        while i < args.len() {
            if args[i] == "--internet" {
                o.internet = true;
                i += 1;
                continue;
            }
            let value = args.get(i + 1).ok_or("missing companion option value")?;
            match args[i].as_str() {
                "--camera" => o.camera = Some(value.parse().map_err(|_| "camera must be a nonnegative index")?),
                "--python" => o.python = value.clone(),
                "--language" => o.language = Some(value.clone()),
                "--idle-seconds" => {
                    o.idle = value.parse().map_err(|_| "invalid idle interval")?;
                    if !(15..=3600).contains(&o.idle) { return Err("idle interval must be 15..3600 seconds".into()); }
                }
                _ => return Err("usage: companion start|chat [--internet] [--camera N] [--python PATH] [--language CULTURE] [--idle-seconds N]".into()),
            }
            i += 2;
        }
        Ok(o)
    }
}
fn display(voice: &mut Option<Voice>, text: &str) -> Result<(), String> {
    println!("FibU: {text}");
    if let Some(v) = voice {
        let spoken = if let Some((body, _)) = text.split_once(" Source: ") {
            body.to_string()
        } else if let Some((body, _)) = text.split_once(" উৎস: ") {
            body.to_string()
        } else {
            text.to_string()
        };
        v.speak(&spoken)?;
    }
    Ok(())
}
fn session(cfg: &Config, args: &[String], spoken: bool) -> Result<(), String> {
    let options = Options::parse(args)?;
    let _lock = OwnerLock::acquire()?;
    let mut dialogue = Dialogue::new(options.internet)?;
    dialogue.bengali = options
        .language
        .as_deref()
        .is_some_and(|language| language.starts_with("bn"));
    println!(
        "Owner session · microphone {} · camera {} · internet {}",
        if spoken { "on during listening" } else { "off" },
        if options.camera.is_some() {
            "enabled"
        } else {
            "off"
        },
        if options.internet {
            "enabled (public search terms sent to Wikipedia)"
        } else {
            "off"
        }
    );
    let mut voice = if spoken {
        Some(Voice::start(options.language.as_deref())?)
    } else {
        None
    };
    let mut camera = options
        .camera
        .map(|index| Camera::start(&options.python, index))
        .transpose()?;
    display(&mut voice, &dialogue.greeting())?;
    let mut last_activity = Instant::now();
    let mut face_present = false;
    let stdin = io::stdin();
    loop {
        let input = if let Some(v) = &mut voice {
            println!("Listening...");
            match v.listen()? {
                Some((text, confidence)) if confidence >= 0.60 => {
                    println!("You: {text}");
                    Some(text)
                }
                Some((_, _)) => {
                    display(
                        &mut voice,
                        "I did not catch that clearly. Please say it again.",
                    )?;
                    last_activity = Instant::now();
                    None
                }
                None => None,
            }
        } else {
            print!("You: ");
            io::stdout().flush().map_err(|e| e.to_string())?;
            let mut line = String::new();
            if stdin
                .lock()
                .read_line(&mut line)
                .map_err(|e| e.to_string())?
                == 0
            {
                break;
            }
            Some(line)
        };
        let observation = match camera.as_ref().map(Camera::latest).transpose() {
            Ok(o) => o.flatten(),
            Err(e) => {
                eprintln!("Camera stopped: {e}");
                camera = None;
                None
            }
        };
        if let Some(input) = input {
            if input.trim().is_empty() {
                continue;
            }
            last_activity = Instant::now();
            let action = match dialogue.turn(&input, observation.as_ref(), cfg) {
                Ok(a) => a,
                Err(e) => {
                    display(&mut voice, &format!("I could not save that detail: {e}"))?;
                    continue;
                }
            };
            crate::neuro::observe(cfg, &input, "owner-dialogue", 0.35);
            match action {
                Action::Reply(text) => display(&mut voice, &text)?,
                Action::Stop(text) => {
                    display(&mut voice, &text)?;
                    break;
                }
                Action::Camera(on) => {
                    face_present = false;
                    if on {
                        if camera.is_none() {
                            if let Some(index) = options.camera {
                                match Camera::start(&options.python, index) {
                                    Ok(c) => camera = Some(c),
                                    Err(e) => {
                                        display(
                                            &mut voice,
                                            &format!("I could not start the camera: {e}"),
                                        )?;
                                        continue;
                                    }
                                }
                            } else {
                                display(
                                    &mut voice,
                                    "Start a session with a camera index to enable the camera.",
                                )?;
                                continue;
                            }
                        }
                        display(&mut voice, "Camera on.")?;
                    } else {
                        camera = None;
                        display(&mut voice, "Camera off.")?;
                    }
                }
            }
            last_activity = Instant::now();
        } else if spoken && observation.as_ref().is_some_and(|o| o.faces > 0) && !face_present {
            face_present = true;
            display(&mut voice, "I can see a face in the camera view.")?;
            last_activity = Instant::now();
        } else if spoken && last_activity.elapsed() >= Duration::from_secs(options.idle) {
            if let Some(text) = dialogue.explore(cfg) {
                display(&mut voice, &text)?;
            }
            last_activity = Instant::now();
        }
        if observation.as_ref().is_some_and(|o| o.faces == 0) {
            face_present = false;
        }
    }
    Ok(())
}
pub fn command(cfg: &Config, args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("start") => session(cfg, &args[1..], true),
        Some("chat") => session(cfg, &args[1..], false),
        Some("serve") => serve(cfg, &args[1..]),
        Some("devices") => {
            let list = devices::devices()?;
            if list.is_empty() {
                println!("No Windows Desktop Speech recognizers are installed.");
            } else {
                for item in list {
                    println!("{item}");
                }
            }
            println!("Camera indices are selected with --camera N. OpenCV is required.");
            Ok(())
        }
        Some("owner") => match args.get(1).map(String::as_str) {
            Some("list") => {
                println!("{}", Owner::load()?.describe());
                Ok(())
            }
            Some("forget") => {
                let _lock = OwnerLock::acquire()?;
                let mut owner = Owner::load()?;
                owner.clear()?;
                println!("Owner details cleared.");
                Ok(())
            }
            _ => Err("usage: companion owner list|forget".into()),
        },
        _ => Err("usage: companion start|chat|serve|devices|owner".into()),
    }
}

fn serve(cfg: &Config, args: &[String]) -> Result<(), String> {
    let options = Options::parse(args)?;
    let _lock = OwnerLock::acquire()?;
    let mut dialogue = Dialogue::new(options.internet)?;
    let mut stdout = io::stdout().lock();
    writeln!(
        stdout,
        "GREETING|{}",
        crate::binary::bytes_to_hex(dialogue.greeting().as_bytes())
    )
    .and_then(|_| stdout.flush())
    .map_err(|e| e.to_string())?;
    for line in io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line == "TICK" {
            if let Some(text) = dialogue.explore(cfg) {
                writeln!(
                    stdout,
                    "IDLE|{}",
                    crate::binary::bytes_to_hex(text.as_bytes())
                )
            } else {
                writeln!(stdout, "IDLE|")
            }
            .and_then(|_| stdout.flush())
            .map_err(|e| e.to_string())?;
            continue;
        }
        let fields: Vec<_> = line.splitn(5, '|').collect();
        if fields.len() != 5 || fields[0] != "USER" {
            writeln!(stdout, "ERR|{}", crate::binary::bytes_to_hex(b"protocol"))
                .and_then(|_| stdout.flush())
                .map_err(|e| e.to_string())?;
            continue;
        }
        let (faces, brightness, motion) = (
            fields[1].parse::<usize>(),
            fields[2].parse::<u8>(),
            fields[3].parse::<u8>(),
        );
        let observation = if fields[1] == "-" {
            None
        } else {
            match (faces, brightness, motion) {
                (Ok(faces), Ok(brightness), Ok(motion)) if brightness <= 100 && motion <= 100 => {
                    Some(devices::Observation {
                        faces,
                        brightness,
                        motion,
                    })
                }
                _ => {
                    writeln!(
                        stdout,
                        "ERR|{}",
                        crate::binary::bytes_to_hex(b"observation")
                    )
                    .and_then(|_| stdout.flush())
                    .map_err(|e| e.to_string())?;
                    continue;
                }
            }
        };
        let text = match decode(fields[4]) {
            Ok(text) => text,
            Err(_) => {
                writeln!(stdout, "ERR|{}", crate::binary::bytes_to_hex(b"text"))
                    .and_then(|_| stdout.flush())
                    .map_err(|e| e.to_string())?;
                continue;
            }
        };
        let action = dialogue.turn(&text, observation.as_ref(), cfg);
        crate::neuro::observe(
            cfg,
            &text,
            if action.is_ok() {
                "owner-dialogue"
            } else {
                "owner-error"
            },
            if action.is_ok() { 0.35 } else { 0.9 },
        );
        match action {
            Ok(Action::Reply(text)) => writeln!(
                stdout,
                "REPLY|{}",
                crate::binary::bytes_to_hex(text.as_bytes())
            ),
            Ok(Action::Camera(on)) => writeln!(
                stdout,
                "REPLY|{}",
                crate::binary::bytes_to_hex(
                    if on { "Camera on." } else { "Camera off." }.as_bytes()
                )
            ),
            Ok(Action::Stop(text)) => {
                writeln!(
                    stdout,
                    "STOP|{}",
                    crate::binary::bytes_to_hex(text.as_bytes())
                )
                .map_err(|e| e.to_string())?;
                stdout.flush().map_err(|e| e.to_string())?;
                break;
            }
            Err(error) => writeln!(
                stdout,
                "ERR|{}",
                crate::binary::bytes_to_hex(error.as_bytes())
            ),
        }
        .and_then(|_| stdout.flush())
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn options_are_explicit() {
        let o = Options::parse(&[]).unwrap();
        assert!(!o.internet && o.camera.is_none());
        let o = Options::parse(&["--internet".into(), "--camera".into(), "0".into()]).unwrap();
        assert!(o.internet && o.camera == Some(0));
        assert!(Options::parse(&["--camera".into(), "-1".into()]).is_err());
    }
}
