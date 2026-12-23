//! Turn-taking, explicit owner memory, and source-grounded conversation.
use super::devices::Observation;
use crate::{
    binary,
    config::Config,
    cosmos_discovery::{field, number, percent, string_value},
    data::DataCloud,
    research,
};
use std::{env, fs, path::PathBuf};

pub(super) fn owner_path() -> PathBuf {
    env::var_os("FIBU_OWNER")
        .map(PathBuf::from)
        .unwrap_or_else(|| "fibu-owner.txt".into())
}
#[derive(Default)]
pub(super) struct Owner {
    pub name: Option<String>,
    facts: Vec<String>,
}
impl Owner {
    pub(super) fn load() -> Result<Self, String> {
        let path = owner_path();
        let text = match fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut owner = Self::default();
        for line in text.lines() {
            let (kind, encoded) = line.split_once('|').ok_or("invalid owner file")?;
            if !encoded.is_ascii() {
                return Err("invalid owner file".into());
            }
            let value =
                String::from_utf8(binary::hex_to_bytes(encoded)?).map_err(|e| e.to_string())?;
            match kind {
                "N" => owner.name = Some(value),
                "F" => owner.facts.push(value),
                _ => return Err("invalid owner file".into()),
            }
        }
        Ok(owner)
    }
    fn save(&self) -> Result<(), String> {
        let mut lines = Vec::new();
        if let Some(name) = &self.name {
            lines.push(format!("N|{}", binary::bytes_to_hex(name.as_bytes())));
        }
        for fact in &self.facts {
            lines.push(format!("F|{}", binary::bytes_to_hex(fact.as_bytes())));
        }
        let path = owner_path();
        let mut tmp = path.as_os_str().to_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        fs::write(&tmp, lines.join("\n"))
            .and_then(|_| fs::rename(tmp, path))
            .map_err(|e| e.to_string())
    }
    pub(super) fn describe(&self) -> String {
        let mut parts = Vec::new();
        if let Some(name) = &self.name {
            parts.push(format!("Your name is {name}."));
        }
        parts.extend(self.facts.iter().cloned());
        if parts.is_empty() {
            "I have no saved details about you yet.".into()
        } else {
            parts.join(" ")
        }
    }
    pub(super) fn clear(&mut self) -> Result<(), String> {
        self.name = None;
        self.facts.clear();
        self.save()
    }
    fn name(&mut self, value: &str) -> Result<(), String> {
        let name = value.trim().trim_end_matches(['.', '!', '?']).trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err("please use a name of at most 64 characters".into());
        }
        self.name = Some(name.into());
        self.save()
    }
    fn remember(&mut self, value: &str) -> Result<(), String> {
        let fact = value.trim();
        if fact.is_empty() || fact.chars().count() > 500 {
            return Err("please keep the detail under 500 characters".into());
        }
        if !self.facts.iter().any(|s| s.eq_ignore_ascii_case(fact)) {
            self.facts.push(fact.into());
        }
        self.save()
    }
}
#[derive(Clone)]
struct Article {
    title: String,
    text: String,
    source: String,
    next: usize,
}
fn excerpts(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if matches!(c, '.' | '!' | '?' | '।') {
            let end = i + c.len_utf8();
            let part = text[start..end].trim();
            if part.chars().count() >= 20 {
                out.push(part.into());
                start = end;
            }
        }
    }
    if out.is_empty() && !text.trim().is_empty() {
        out.push(text.trim().into());
    }
    out
}
fn brief(s: &str) -> String {
    let mut out: String = s.chars().take(420).collect();
    if out.chars().count() < s.chars().count() {
        if let Some(i) = out.rfind(' ') {
            out.truncate(i);
        }
        out.push_str("...");
    }
    out
}
fn query_for(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let question = [
        "what ",
        "why ",
        "how ",
        "who ",
        "when ",
        "where ",
        "explain ",
        "tell me about ",
        "search for ",
        "search internet for ",
        "look up ",
    ]
    .iter()
    .any(|p| lower.starts_with(p));
    if !question {
        return None;
    }
    let stop = [
        "what", "why", "how", "who", "when", "where", "is", "are", "was", "were", "the", "a", "an",
        "of", "in", "on", "to", "does", "do", "did", "can", "you", "me", "about", "explain",
        "tell", "search", "internet", "for", "look", "up", "please",
    ];
    let words: Vec<_> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !stop.contains(&w.to_lowercase().as_str()))
        .take(7)
        .collect();
    let q = words.join(" ");
    if q.is_empty() || q.chars().count() > 100 {
        None
    } else {
        Some(q)
    }
}
fn lookup(query: &str, internet: bool, cfg: &Config) -> Result<Article, String> {
    if internet {
        let url = format!("https://en.wikipedia.org/w/api.php?action=query&generator=search&gsrsearch={}&gsrlimit=1&prop=extracts%7Cinfo&exintro=1&explaintext=1&format=json&formatversion=2&maxlag=5", percent(query));
        if let Ok(response) = research::fetch(&url) {
            if let (Some(text), Some(revision)) = (
                field(&response, "extract").and_then(string_value),
                field(&response, "lastrevid").and_then(number),
            ) {
                let title = field(&response, "title")
                    .and_then(string_value)
                    .unwrap_or_else(|| query.into());
                return Ok(Article {
                    title,
                    text,
                    source: format!("https://en.wikipedia.org/w/index.php?oldid={revision}"),
                    next: 0,
                });
            }
        }
    }
    let cloud = DataCloud::load(&cfg.data_path);
    let hits = cloud.search_bm25(query, 1);
    let (chunk, _) = hits.first().ok_or("I could not find a matching source")?;
    Ok(Article {
        title: query.into(),
        text: chunk.text.clone(),
        source: chunk.source.clone(),
        next: 0,
    })
}
pub(super) enum Action {
    Reply(String),
    Camera(bool),
    Stop(String),
}
pub(super) struct Dialogue {
    pub owner: Owner,
    pub internet: bool,
    last: Option<Article>,
    topic_index: usize,
    forget_pending: bool,
}
impl Dialogue {
    pub(super) fn new(internet: bool) -> Result<Self, String> {
        Ok(Self {
            owner: Owner::load()?,
            internet,
            last: None,
            topic_index: 0,
            forget_pending: false,
        })
    }
    pub(super) fn greeting(&self) -> String {
        match &self.owner.name {
            Some(n) => format!("Hello, {n}. I am FibU. What would you like to explore?"),
            None => "Hello. I am FibU. You can tell me your name or ask me about a topic.".into(),
        }
    }
    fn answer(&mut self, article: Article) -> String {
        let mut article = article;
        let parts = excerpts(&article.text);
        if parts.is_empty() {
            return "That source did not contain a usable summary.".into();
        }
        let index = article.next.min(parts.len() - 1);
        let text = brief(&parts[index]);
        article.next = index + 1;
        let response = format!(
            "About {}. {} Source: {}. Would you like to hear more?",
            article.title, text, article.source
        );
        self.last = Some(article);
        response
    }
    pub(super) fn explore(&mut self, cfg: &Config) -> Option<String> {
        const TOPICS: &[&str] = &[
            "astronomy",
            "history",
            "linguistics",
            "biology",
            "mathematics",
            "geography",
            "art",
        ];
        let topic = TOPICS[self.topic_index % TOPICS.len()];
        self.topic_index = self.topic_index.wrapping_add(1);
        lookup(topic, self.internet, cfg)
            .ok()
            .map(|a| self.answer(a))
    }
    pub(super) fn turn(
        &mut self,
        input: &str,
        camera: Option<&Observation>,
        cfg: &Config,
    ) -> Result<Action, String> {
        let text = input.trim();
        let lower = text.to_lowercase();
        let clean = lower.trim_end_matches(['.', '!', '?', ' ']);
        if matches!(
            clean,
            "stop listening" | "stop conversation" | "goodbye" | "exit" | "quit"
        ) {
            return Ok(Action::Stop("Goodbye. I am stopping the session.".into()));
        }
        if self.forget_pending {
            self.forget_pending = false;
            if matches!(
                clean,
                "confirm forget" | "yes forget" | "yes forget everything"
            ) {
                self.owner.clear()?;
                return Ok(Action::Reply("I cleared the saved owner details.".into()));
            }
            return Ok(Action::Reply("I kept your saved details.".into()));
        }
        if clean == "camera off" {
            return Ok(Action::Camera(false));
        }
        if clean == "camera on" {
            return Ok(Action::Camera(true));
        }
        if matches!(
            clean,
            "what do you see"
                | "what can you see"
                | "describe the camera"
                | "what does the camera see"
        ) {
            let answer = match camera {
                None => "The camera is off or has no recent frame.".into(),
                Some(c) => format!("I detect {} face(s), brightness {} percent, and motion {} percent. I cannot identify anyone.", c.faces, c.brightness, c.motion),
            };
            return Ok(Action::Reply(answer));
        }
        if matches!(
            clean,
            "what do you know about me" | "what do you remember about me" | "who am i"
        ) {
            return Ok(Action::Reply(self.owner.describe()));
        }
        if matches!(
            clean,
            "forget everything about me" | "forget my details" | "forget all about me"
        ) {
            self.forget_pending = true;
            return Ok(Action::Reply(
                "Say confirm forget to clear your saved details.".into(),
            ));
        }
        if lower.starts_with("my name is ") {
            self.owner.name(&text["my name is ".len()..])?;
            return Ok(Action::Reply(format!(
                "I will remember your name, {}.",
                self.owner.name.as_deref().unwrap_or("")
            )));
        }
        for prefix in ["remember that ", "remember "] {
            if lower.starts_with(prefix) {
                let fact = &text[prefix.len()..];
                self.owner.remember(fact)?;
                return Ok(Action::Reply("I saved that detail about you.".into()));
            }
        }
        if matches!(clean, "hello" | "hi" | "hey" | "how are you") {
            return Ok(Action::Reply(self.greeting()));
        }
        if matches!(
            clean,
            "i am fine" | "i am good" | "i am well" | "i feel good"
        ) {
            return Ok(Action::Reply(
                "I'm glad to hear that. What has been interesting to you lately?".into(),
            ));
        }
        if lower.starts_with("i like ") || lower.starts_with("i enjoy ") {
            return Ok(Action::Reply("What do you enjoy most about it? You can also say remember that followed by the detail if you want me to save it.".into()));
        }
        if matches!(clean, "tell me more" | "more" | "continue") {
            if let Some(article) = self.last.clone() {
                if article.next < excerpts(&article.text).len() {
                    return Ok(Action::Reply(self.answer(article)));
                }
            }
            return Ok(Action::Reply(
                "Which topic would you like to explore next?".into(),
            ));
        }
        if let Some(query) = query_for(text) {
            return Ok(Action::Reply(match lookup(&query, self.internet, cfg) {
                Ok(a) => self.answer(a),
                Err(_) => {
                    "I could not find a matching source. Could you name the topic another way?"
                        .into()
                }
            }));
        }
        Ok(Action::Reply("I am listening. You can ask me about a topic, or say remember that followed by a detail you want me to save.".into()))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queries_exclude_commands_and_keep_topics() {
        assert_eq!(
            query_for("Why is the sky blue?").as_deref(),
            Some("sky blue")
        );
        assert!(query_for("Remember that my name is Alex").is_none());
        assert_eq!(
            query_for("Tell me about quantum physics").as_deref(),
            Some("quantum physics")
        );
    }
    #[test]
    fn excerpts_are_bounded_and_followups_advance() {
        let mut d = Dialogue {
            owner: Owner::default(),
            internet: false,
            last: None,
            topic_index: 0,
            forget_pending: false,
        };
        let a = Article {
            title: "Test".into(),
            text: "This is the first useful sentence. This is the second useful sentence.".into(),
            source: "source".into(),
            next: 0,
        };
        assert!(d.answer(a).contains("first useful"));
        let a = d.last.clone().unwrap();
        assert!(d.answer(a).contains("second useful"));
        assert!(brief(&"word ".repeat(200)).chars().count() < 425);
    }
}
