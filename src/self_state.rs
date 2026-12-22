use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct SelfState {
    pub name: String,
    pub version: String,
    pub exe_path: String,
    pub started_unix: u64,
    pub total_turns: u64,
    pub sessions: u64,
}

impl SelfState {
    pub fn load_or_new(path: &str) -> Self {
        let exe_path = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "fibu".to_string());
        let mut state = Self {
            name: "FibU".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            exe_path,
            started_unix: now_unix(),
            total_turns: 0,
            sessions: 0,
        };
        if Path::new(path).exists() {
            if let Ok(text) = fs::read_to_string(path) {
                for line in text.lines() {
                    let mut parts = line.splitn(2, '=');
                    if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                        match k {
                            "total_turns" => state.total_turns = v.parse().unwrap_or(0),
                            "sessions" => state.sessions = v.parse().unwrap_or(0),
                            _ => {}
                        }
                    }
                }
            }
        }
        state.sessions += 1;
        state
    }

    pub fn save(&self, path: &str) {
        let body = format!("name={}\nversion={}\ntotal_turns={}\nsessions={}\nlast_started_unix={}\n", self.name, self.version, self.total_turns, self.sessions, self.started_unix);
        let _ = fs::write(path, body);
    }

    pub fn describe(&self, memory_count: usize, model_path: &Option<String>) -> String {
        format!(
            "I am {} v{} — a standalone LLM binary.\n  binary : {}\n  session: #{} (started unix {})\n  turns  : {} total\n  memory : {} entr{}\n  model  : {}",
            self.name,
            self.version,
            self.exe_path,
            self.sessions,
            self.started_unix,
            self.total_turns,
            memory_count,
            if memory_count == 1 { "y" } else { "ies" },
            model_path.as_deref().unwrap_or("(none — bootstrap engine)"),
        )
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
