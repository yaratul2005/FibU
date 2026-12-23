//! Console modes and nonblocking key input for the terminal universe.
use std::io::IsTerminal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Key {
    Quit,
    In,
    Out,
    Left,
    Right,
    Pause,
    Refresh,
    Universe,
}
fn ascii(c: u8) -> Option<Key> {
    match c {
        b'q' | b'Q' | 3 => Some(Key::Quit),
        b'+' | b'=' | b'\r' | b'\n' => Some(Key::In),
        b'-' | b'\x08' => Some(Key::Out),
        b'a' | b'A' => Some(Key::Left),
        b'd' | b'D' => Some(Key::Right),
        b' ' => Some(Key::Pause),
        b'r' | b'R' => Some(Key::Refresh),
        b'0' | b'u' | b'U' => Some(Key::Universe),
        _ => None,
    }
}

#[cfg(windows)]
mod imp {
    use super::{ascii, IsTerminal, Key};
    use std::io::{self, Write};
    type Handle = isize;
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Coord {
        x: i16,
        y: i16,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        left: i16,
        top: i16,
        right: i16,
        bottom: i16,
    }
    #[repr(C)]
    #[derive(Default)]
    struct Screen {
        size: Coord,
        cursor: Coord,
        attributes: u16,
        window: Rect,
        maximum: Coord,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeyRecord {
        down: i32,
        repeat: u16,
        vk: u16,
        scan: u16,
        unicode: u16,
        control: u32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    union Event {
        key: KeyRecord,
        padding: [u32; 4],
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Input {
        event_type: u16,
        event: Event,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(which: u32) -> Handle;
        fn GetConsoleMode(handle: Handle, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: Handle, mode: u32) -> i32;
        fn GetConsoleScreenBufferInfo(handle: Handle, info: *mut Screen) -> i32;
        fn PeekConsoleInputW(handle: Handle, input: *mut Input, len: u32, read: *mut u32) -> i32;
        fn ReadConsoleInputW(handle: Handle, input: *mut Input, len: u32, read: *mut u32) -> i32;
    }
    pub(crate) struct Console {
        input: Handle,
        output: Handle,
        input_mode: u32,
        output_mode: u32,
    }
    impl Console {
        pub(crate) fn open() -> Result<Self, String> {
            if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                return Err("not an interactive console".into());
            }
            unsafe {
                let input = GetStdHandle((-10i32) as u32);
                let output = GetStdHandle((-11i32) as u32);
                let (mut im, mut om) = (0, 0);
                if GetConsoleMode(input, &mut im) == 0 || GetConsoleMode(output, &mut om) == 0 {
                    return Err("cannot read console modes".into());
                }
                if SetConsoleMode(output, om | 0x0001 | 0x0004) == 0 {
                    return Err("this console does not support virtual terminal output".into());
                }
                if SetConsoleMode(input, (im & !(0x0001 | 0x0002 | 0x0004 | 0x0040)) | 0x0080) == 0
                {
                    SetConsoleMode(output, om);
                    return Err("cannot enable console keyboard input".into());
                }
                Ok(Self {
                    input,
                    output,
                    input_mode: im,
                    output_mode: om,
                })
            }
        }
        pub(crate) fn size(&self) -> (usize, usize) {
            let mut s = Screen::default();
            unsafe {
                if GetConsoleScreenBufferInfo(self.output, &mut s) != 0 {
                    return (
                        (s.window.right - s.window.left + 1).max(1) as usize,
                        (s.window.bottom - s.window.top + 1).max(1) as usize,
                    );
                }
            }
            (100, 32)
        }
        pub(crate) fn keys(&self) -> Vec<Key> {
            let mut keys = Vec::new();
            unsafe {
                loop {
                    let mut input = Input {
                        event_type: 0,
                        event: Event { padding: [0; 4] },
                    };
                    let mut read = 0;
                    if PeekConsoleInputW(self.input, &mut input, 1, &mut read) == 0 || read == 0 {
                        break;
                    }
                    if ReadConsoleInputW(self.input, &mut input, 1, &mut read) == 0 || read == 0 {
                        break;
                    }
                    if input.event_type != 1 {
                        continue;
                    }
                    let k = input.event.key;
                    if k.down == 0 {
                        continue;
                    }
                    let key = match k.vk {
                        0x25 | 0x26 => Some(Key::Left),
                        0x27 | 0x28 => Some(Key::Right),
                        0x1b => Some(Key::Out),
                        _ if k.unicode <= 127 => ascii(k.unicode as u8),
                        _ => None,
                    };
                    if let Some(key) = key {
                        for _ in 0..k.repeat.min(20) {
                            keys.push(key);
                        }
                    }
                }
            }
            keys
        }
    }
    impl Drop for Console {
        fn drop(&mut self) {
            let _ = io::stdout().write_all(b"\x1b[0m\x1b[?7h\x1b[?25h\x1b[?1049l");
            let _ = io::stdout().flush();
            unsafe {
                SetConsoleMode(self.input, self.input_mode);
                SetConsoleMode(self.output, self.output_mode);
            }
        }
    }
}

#[cfg(unix)]
mod imp {
    use super::{ascii, IsTerminal, Key};
    use std::{
        cell::RefCell,
        io::{self, Read, Write},
        process::{Command, Stdio},
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };
    pub(crate) struct Console {
        saved: String,
        input: mpsc::Receiver<u8>,
        escape: RefCell<Option<(u8, Instant)>>,
    }
    impl Console {
        pub(crate) fn open() -> Result<Self, String> {
            if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                return Err("not an interactive terminal".into());
            }
            let saved = Command::new("stty")
                .arg("-g")
                .stdin(Stdio::inherit())
                .output()
                .map_err(|e| e.to_string())?;
            if !saved.status.success() {
                return Err("cannot read terminal mode".into());
            }
            let saved = String::from_utf8_lossy(&saved.stdout).trim().to_string();
            let status = Command::new("stty")
                .args(["raw", "-echo"])
                .stdin(Stdio::inherit())
                .status()
                .map_err(|e| e.to_string())?;
            if !status.success() {
                return Err("cannot enable raw terminal input".into());
            }
            let (tx, input) = mpsc::channel();
            thread::spawn(move || {
                let mut stdin = io::stdin().lock();
                let mut buf = [0; 1];
                while stdin.read_exact(&mut buf).is_ok() {
                    if tx.send(buf[0]).is_err() {
                        break;
                    }
                }
            });
            Ok(Self {
                saved,
                input,
                escape: RefCell::new(None),
            })
        }
        pub(crate) fn size(&self) -> (usize, usize) {
            let out = Command::new("stty")
                .arg("size")
                .stdin(Stdio::inherit())
                .output();
            if let Ok(out) = out {
                let s = String::from_utf8_lossy(&out.stdout);
                let n: Vec<usize> = s
                    .split_whitespace()
                    .filter_map(|v| v.parse().ok())
                    .collect();
                if n.len() == 2 {
                    return (n[1], n[0]);
                }
            }
            (100, 32)
        }
        pub(crate) fn keys(&self) -> Vec<Key> {
            let mut keys = Vec::new();
            let mut escape = self.escape.borrow_mut();
            for b in self.input.try_iter() {
                match *escape {
                    Some((1, _)) if b == b'[' || b == b'O' => {
                        *escape = Some((2, Instant::now()));
                    }
                    Some((2, _)) => {
                        *escape = None;
                        match b {
                            b'A' | b'D' => keys.push(Key::Left),
                            b'B' | b'C' => keys.push(Key::Right),
                            _ => (),
                        }
                    }
                    previous => {
                        if previous.is_some() {
                            keys.push(Key::Out);
                        }
                        *escape = None;
                        if b == 27 {
                            *escape = Some((1, Instant::now()));
                        } else if let Some(key) = ascii(b) {
                            keys.push(key);
                        }
                    }
                }
            }
            if escape.is_some_and(|(_, t)| t.elapsed() > Duration::from_millis(80)) {
                if escape.is_some_and(|(state, _)| state == 1) {
                    keys.push(Key::Out);
                }
                *escape = None;
            }
            keys
        }
    }
    impl Drop for Console {
        fn drop(&mut self) {
            let _ = io::stdout().write_all(b"\x1b[0m\x1b[?7h\x1b[?25h\x1b[?1049l");
            let _ = io::stdout().flush();
            let _ = Command::new("stty")
                .arg(&self.saved)
                .stdin(Stdio::inherit())
                .status();
        }
    }
}
#[cfg(any(windows, unix))]
pub(crate) use imp::Console;
#[cfg(not(any(windows, unix)))]
pub(crate) struct Console;
#[cfg(not(any(windows, unix)))]
impl Console {
    pub(crate) fn open() -> Result<Self, String> {
        Err("interactive console unsupported".into())
    }
    pub(crate) fn size(&self) -> (usize, usize) {
        (100, 32)
    }
    pub(crate) fn keys(&self) -> Vec<Key> {
        vec![]
    }
}
