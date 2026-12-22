use std::fs;
use std::path::Path;

#[derive(Debug, Default)]
pub struct Memory {
    pub entries: Vec<String>,
    path: String,
}

impl Memory {
    pub fn load(path: &str) -> Self {
        let entries = if Path::new(path).exists() {
            fs::read_to_string(path).unwrap_or_default().lines().map(|s| s.to_string()).filter(|s| !s.trim().is_empty()).collect()
        } else { Vec::new() };
        Self { entries, path: path.to_string() }
    }
    pub fn remember(&mut self, text: &str) {
        let text = text.trim().to_string();
        if text.is_empty() || self.entries.contains(&text) { return; }
        self.entries.push(text);
        self.save();
    }
    pub fn forget_all(&mut self) { self.entries.clear(); self.save(); }
    pub fn context(&self, limit: usize) -> String {
        self.entries.iter().rev().take(limit).rev().cloned().collect::<Vec<_>>().join(" | ")
    }
    fn save(&self) { let _ = fs::write(&self.path, self.entries.join("\n")); }
}
