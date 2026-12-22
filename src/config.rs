use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub model_path: Option<String>,
    pub memory_path: String,
    pub self_path: String,
}

impl Config {
    pub fn load(model_arg: Option<String>) -> Self {
        let model_path = model_arg.or_else(|| env::var("FIBU_MODEL").ok());
        let memory_path = env::var("FIBU_MEMORY").unwrap_or_else(|_| "fibu-memory.txt".to_string());
        let self_path = env::var("FIBU_SELF").unwrap_or_else(|_| "fibu-self.txt".to_string());
        Self { model_path, memory_path, self_path }
    }
}
