use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub model_path: Option<String>,
    pub memory_path: String,
    pub self_path: String,
    pub rules_path: String,
    pub data_path: String,
    pub galaxy_path: String,
    pub harness_path: String,
    pub void_path: String,
    pub universe_path: String,
    pub hardware_path: String,
    pub errors_path: String,
    pub life_path: String,
    pub auto_path: String,
    pub forge_path: String,
}

impl Config {
    pub fn load(model_arg: Option<String>) -> Self {
        let model_path = model_arg.or_else(|| env::var("FIBU_MODEL").ok());
        let memory_path = env::var("FIBU_MEMORY").unwrap_or_else(|_| "fibu-memory.txt".to_string());
        let self_path = env::var("FIBU_SELF").unwrap_or_else(|_| "fibu-self.txt".to_string());
        let rules_path = env::var("FIBU_RULES").unwrap_or_else(|_| "fibu-rules.txt".to_string());
        let data_path = env::var("FIBU_DATA").unwrap_or_else(|_| "fibu-data.txt".to_string());
        let galaxy_path = env::var("FIBU_GALAXY").unwrap_or_else(|_| "fibu-galaxy.txt".to_string());
        let harness_path = env::var("FIBU_HARNESS").unwrap_or_else(|_| "fibu-harness.txt".to_string());
        let void_path = env::var("FIBU_VOID").unwrap_or_else(|_| "fibu-void.txt".to_string());
        let universe_path = env::var("FIBU_UNIVERSE").unwrap_or_else(|_| "fibu-universe.txt".to_string());
        let hardware_path = env::var("FIBU_HARDWARE").unwrap_or_else(|_| "fibu-hardware.txt".to_string());
        let errors_path = env::var("FIBU_ERRORS").unwrap_or_else(|_| "fibu-errors.txt".to_string());
        let life_path = env::var("FIBU_LIFE").unwrap_or_else(|_| "fibu-life.txt".to_string());
        let auto_path = env::var("FIBU_AUTO").unwrap_or_else(|_| "fibu-auto.txt".to_string());
        let forge_path = env::var("FIBU_FORGE").unwrap_or_else(|_| "fibu-forge".to_string());
        Self { model_path, memory_path, self_path, rules_path, data_path, galaxy_path, harness_path, void_path, errors_path, universe_path, hardware_path, life_path, auto_path, forge_path }
    }
}
