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

fn encode(value: &str) -> String {
    crate::binary::bytes_to_hex(value.as_bytes())
}
fn decode(value: &str) -> Option<String> {
    String::from_utf8(crate::binary::hex_to_bytes(value).ok()?).ok()
}
fn has_bengali(text: &str) -> bool {
    text.chars().any(|c| ('\u{0980}'..='\u{09ff}').contains(&c))
}
fn prompt_key(text: &str) -> String {
    text.to_lowercase()
        .trim()
        .trim_end_matches(['?', '!', '.', '।', ' '])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone)]
struct Example {
    prompt: String,
    response: String,
    helpful: u64,
    corrections: u64,
}

/// Small, owner-supervised response memory. It stores corrections and ratings,
/// not private conversation transcripts or model weights.
struct DialogueLearner {
    examples: Vec<Example>,
    path: PathBuf,
}
impl DialogueLearner {
    fn load() -> Self {
        let path = env::var_os("FIBU_DIALOGUE_LEARNING")
            .map(PathBuf::from)
            .unwrap_or_else(|| "fibu-dialogue-learning.txt".into());
        let examples = fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let fields: Vec<_> = line.split('|').collect();
                if fields.len() != 5 || fields[0] != "D1" {
                    return None;
                }
                Some(Example {
                    prompt: decode(fields[1])?,
                    response: decode(fields[2])?,
                    helpful: fields[3].parse().ok()?,
                    corrections: fields[4].parse().ok()?,
                })
            })
            .collect();
        Self { examples, path }
    }
    fn save(&self) -> Result<(), String> {
        let body = self
            .examples
            .iter()
            .map(|e| {
                format!(
                    "D1|{}|{}|{}|{}",
                    encode(&e.prompt),
                    encode(&e.response),
                    e.helpful,
                    e.corrections
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut temp = self.path.as_os_str().to_os_string();
        temp.push(".tmp");
        fs::write(PathBuf::from(temp), body)
            .and_then(|_| {
                fs::rename(
                    {
                        let mut p = self.path.as_os_str().to_os_string();
                        p.push(".tmp");
                        PathBuf::from(p)
                    },
                    &self.path,
                )
            })
            .map_err(|e| e.to_string())
    }
    fn find(&self, prompt: &str) -> Option<&Example> {
        let key = prompt_key(prompt);
        self.examples.iter().find(|e| prompt_key(&e.prompt) == key)
    }
    fn corrected_reply(&self, prompt: &str) -> Option<String> {
        self.find(prompt)
            .filter(|e| !e.response.is_empty())
            .map(|e| e.response.clone())
    }
    fn rate(&mut self, prompt: &str, response: &str, helpful: bool) -> Result<(), String> {
        let key = prompt_key(prompt);
        let item = if let Some(item) = self
            .examples
            .iter_mut()
            .find(|e| prompt_key(&e.prompt) == key)
        {
            item
        } else {
            self.examples.push(Example {
                prompt: prompt.trim().to_string(),
                response: String::new(),
                helpful: 0,
                corrections: 0,
            });
            self.examples.last_mut().unwrap()
        };
        if helpful
            && item.response.is_empty()
            && !response
                .to_lowercase()
                .contains("could not find a matching source")
            && !response.contains("মিল পাইনি")
        {
            item.response = response.trim().to_string();
        }
        if helpful {
            item.helpful = item.helpful.saturating_add(1);
        } else {
            item.corrections = item.corrections.saturating_add(1);
        }
        self.save()
    }
    fn correct(&mut self, prompt: &str, response: &str) -> Result<(), String> {
        let key = prompt_key(prompt);
        if key.is_empty() || response.trim().is_empty() {
            return Err("please give both the question and correction".into());
        }
        if prompt.chars().count() > 1200 || response.chars().count() > 1800 {
            return Err(
                "keep the question under 1200 characters and the correction under 1800".into(),
            );
        }
        if let Some(item) = self
            .examples
            .iter_mut()
            .find(|e| prompt_key(&e.prompt) == key)
        {
            item.response = response.trim().to_string();
            item.corrections = item.corrections.saturating_add(1);
        } else {
            self.examples.push(Example {
                prompt: prompt.trim().to_string(),
                response: response.trim().to_string(),
                helpful: 0,
                corrections: 1,
            });
        }
        self.save()
    }
}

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
    fn describe_bengali(&self) -> String {
        let mut parts = Vec::new();
        if let Some(name) = &self.name {
            parts.push(format!("তোমার নাম {name}।"));
        }
        parts.extend(self.facts.iter().cloned());
        if parts.is_empty() {
            "তোমার সম্পর্কে এখনো কোনো তথ্য সংরক্ষণ করিনি।".into()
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
    let lower = text
        .trim()
        .to_lowercase()
        .trim_end_matches(['?', '!', '.', '।', ' '])
        .to_string();
    let english_prefixes = [
        "what ",
        "why ",
        "how ",
        "who ",
        "when ",
        "where ",
        "is ",
        "are ",
        "was ",
        "were ",
        "can ",
        "does ",
        "do ",
        "did ",
        "explain ",
        "tell me about ",
        "search for ",
        "search internet for ",
        "look up ",
    ];
    let bengali_prefixes = [
        "কী ",
        "কি ",
        "কেন ",
        "কীভাবে ",
        "কিভাবে ",
        "কে ",
        "কখন ",
        "কোথায় ",
        "কোথায় ",
        "বলো ",
        "বলুন ",
        "ব্যাখ্যা করো ",
        "ব্যাখ্যা করুন ",
        "সম্পর্কে বলো ",
        "সম্পর্কে বলুন ",
    ];
    let (remainder, bengali) =
        if let Some(prefix) = english_prefixes.iter().find(|p| lower.starts_with(**p)) {
            (lower[prefix.len()..].to_string(), false)
        } else if let Some(prefix) = bengali_prefixes.iter().find(|p| lower.starts_with(**p)) {
            (lower[prefix.len()..].to_string(), true)
        } else if has_bengali(&lower)
            && [
                " কীভাবে",
                " কিভাবে",
                " কী",
                " কি",
                " কেন",
                " কোথায়",
                " কোথায়",
                " কখন",
                " কেমন",
                " আছে",
                " হয়",
                " হয়",
                " বলো",
                " বলুন",
            ]
            .iter()
            .any(|suffix| lower.ends_with(*suffix))
        {
            let suffix = [
                " কীভাবে",
                " কিভাবে",
                " কী",
                " কি",
                " কেন",
                " কোথায়",
                " কোথায়",
                " কখন",
                " কেমন",
                " আছে",
                " হয়",
                " হয়",
                " বলো",
                " বলুন",
            ]
            .iter()
            .find(|suffix| lower.ends_with(**suffix))
            .unwrap();
            (lower[..lower.len() - suffix.len()].to_string(), true)
        } else {
            return None;
        };
    let english_stop = [
        "what", "why", "how", "who", "when", "where", "is", "are", "was", "were", "can", "does",
        "do", "did", "the", "a", "an", "of", "in", "on", "to", "does", "do", "did", "can", "you",
        "me", "about", "explain", "tell", "search", "internet", "for", "look", "up", "please",
    ];
    let bengali_stop = [
        "কী",
        "কি",
        "কেন",
        "কীভাবে",
        "কিভাবে",
        "কে",
        "কখন",
        "কোথায়",
        "কোথায়",
        "এই",
        "একটি",
        "এর",
        "এবং",
        "আমাকে",
        "বলো",
        "বলুন",
        "সম্পর্কে",
        "ব্যাখ্যা",
        "করো",
        "করুন",
    ];
    let stop: &[&str] = if bengali {
        &bengali_stop
    } else {
        &english_stop
    };
    let words: Vec<_> = remainder
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !stop.contains(w))
        .take(7)
        .collect();
    let q = words.join(" ");
    if q.is_empty() || q.chars().count() > 100 {
        None
    } else {
        Some(q)
    }
}
fn lookup(query: &str, internet: bool, cfg: &Config, bengali: bool) -> Result<Article, String> {
    if internet {
        let host = if bengali {
            "bn.wikipedia.org"
        } else {
            "en.wikipedia.org"
        };
        let url = format!("https://{host}/w/api.php?action=query&generator=search&gsrsearch={}&gsrlimit=1&prop=extracts%7Cinfo&exintro=1&explaintext=1&format=json&formatversion=2&maxlag=5", percent(query));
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
                    source: format!("https://{host}/w/index.php?oldid={revision}"),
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
    pub(super) bengali: bool,
    last: Option<Article>,
    last_prompt: Option<String>,
    last_response: Option<String>,
    awaiting_correction: bool,
    learner: DialogueLearner,
    topic_index: usize,
    forget_pending: bool,
}
impl Dialogue {
    pub(super) fn new(internet: bool) -> Result<Self, String> {
        Ok(Self {
            owner: Owner::load()?,
            internet,
            bengali: false,
            last: None,
            last_prompt: None,
            last_response: None,
            awaiting_correction: false,
            learner: DialogueLearner::load(),
            topic_index: 0,
            forget_pending: false,
        })
    }
    pub(super) fn greeting(&self) -> String {
        if self.bengali {
            return match &self.owner.name {
                Some(n) => format!("হ্যালো, {n}। আমি ফিবিইউ। আজ কী নিয়ে কথা বলতে চাও?"),
                None => {
                    "হ্যালো। আমি ফিবিইউ। তুমি চাইলে তোমার নাম বলতে পারো, অথবা যেকোনো বিষয় নিয়ে কথা বলতে পারো।"
                        .into()
                }
            };
        }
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
        let source_name = if article.source.contains("wikipedia.org") {
            if self.bengali {
                "উইকিপিডিয়া"
            } else {
                "Wikipedia"
            }
        } else if self.bengali {
            "আমার সংরক্ষিত তথ্য"
        } else {
            "FibU's saved knowledge"
        };
        let response = if self.bengali {
            format!(
                "{} বিষয়ে {} থেকে তথ্য পেয়েছি। {} উৎস: {}। চাইলে আরও একটি অংশ শুনতে বলো।",
                article.title, source_name, text, article.source
            )
        } else {
            format!("I found information about {} using {}. {} Source: {}. You can ask me for another part or ask a follow-up question.", article.title, source_name, text, article.source)
        };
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
        lookup(topic, self.internet, cfg, self.bengali)
            .ok()
            .map(|a| self.answer(a))
    }
    pub(super) fn turn(
        &mut self,
        input: &str,
        camera: Option<&Observation>,
        cfg: &Config,
    ) -> Result<Action, String> {
        let result = self.turn_inner(input, camera, cfg);
        if let Ok(Action::Reply(response)) = &result {
            self.last_response = Some(response.clone());
        }
        result
    }

    fn turn_inner(
        &mut self,
        input: &str,
        camera: Option<&Observation>,
        cfg: &Config,
    ) -> Result<Action, String> {
        let text = input.trim();
        self.bengali = has_bengali(text);
        let lower = text.to_lowercase();
        let clean = lower.trim_end_matches(['.', '!', '?', '।', ' ']);
        if matches!(
            clean,
            "stop listening" | "stop conversation" | "goodbye" | "exit" | "quit"
        ) || matches!(clean, "বিদায়" | "বিদায়" | "থামো" | "বন্ধ করো")
        {
            return Ok(Action::Stop(
                if self.bengali {
                    "বিদায়। আমি এখন কথোপকথন থামাচ্ছি।"
                } else {
                    "Goodbye. I am stopping the conversation."
                }
                .into(),
            ));
        }
        if self.awaiting_correction {
            self.awaiting_correction = false;
            if let Some(prompt) = self.last_prompt.clone() {
                self.learner.correct(&prompt, text)?;
                return Ok(Action::Reply(if self.bengali {
                    "ধন্যবাদ। এই প্রশ্নের জন্য তোমার শেখানো উত্তরটি মনে রাখলাম। পরে একই প্রশ্ন করলে এটি ব্যবহার করব।"
                } else {
                    "Thanks. I saved your correction for this question and will use it when you ask the same thing again."
                }.into()));
            }
        }
        if matches!(
            clean,
            "that helped" | "helpful" | "good answer" | "ঠিক উত্তর" | "এটা সাহায্য করেছে" | "ভালো উত্তর"
        ) {
            if let Some(prompt) = self.last_prompt.clone() {
                self.learner
                    .rate(&prompt, self.last_response.as_deref().unwrap_or(""), true)?;
            }
            return Ok(Action::Reply(
                if self.bengali {
                    "ধন্যবাদ। এই উত্তরটি তোমার কাজে লেগেছে বলে মনে রাখলাম।"
                } else {
                    "Thanks. I noted that this answer helped."
                }
                .into(),
            ));
        }
        if matches!(
            clean,
            "not helpful"
                | "wrong answer"
                | "that was wrong"
                | "that's wrong"
                | "not quite"
                | "উত্তরটা ভুল"
                | "উত্তরটা ভুল হয়েছে"
                | "উত্তরটা ভুল হয়েছে"
                | "ভুল উত্তর"
                | "ভুল হয়েছে"
                | "ভুল হয়েছে"
                | "এটা ভুল"
                | "এটা ঠিক হয়নি"
                | "এটা ঠিক হয়নি"
        ) {
            if let Some(prompt) = self.last_prompt.clone() {
                self.learner
                    .rate(&prompt, self.last_response.as_deref().unwrap_or(""), false)?;
            }
            self.awaiting_correction = self.last_prompt.is_some();
            return Ok(Action::Reply(
                if self.bengali {
                    "বুঝেছি। এই প্রশ্নে কী উত্তর দেওয়া উচিত, সেটি বলো।"
                } else {
                    "Understood. Tell me what I should have answered for that question."
                }
                .into(),
            ));
        }
        if let Some(correction) = text
            .strip_prefix("Correction:")
            .or_else(|| text.strip_prefix("correction:"))
            .or_else(|| text.strip_prefix("সংশোধন:"))
            .or_else(|| text.strip_prefix("Actually, "))
            .or_else(|| text.strip_prefix("Actually "))
            .or_else(|| text.strip_prefix("No, I meant "))
            .or_else(|| text.strip_prefix("না, আমি বলতে চাই "))
        {
            if let Some(prompt) = self.last_prompt.clone() {
                self.learner.correct(&prompt, correction)?;
                return Ok(Action::Reply(
                    if self.bengali {
                        "ধন্যবাদ। তোমার সংশোধনটি শিখে রাখলাম।"
                    } else {
                        "Thanks. I saved your correction for this question."
                    }
                    .into(),
                ));
            }
        }
        self.last_prompt = Some(text.to_string());
        if self.forget_pending {
            self.forget_pending = false;
            if matches!(
                clean,
                "confirm forget" | "yes forget" | "yes forget everything"
            ) || matches!(clean, "হ্যাঁ ভুলে যাও" | "নিশ্চিত ভুলে যাও")
            {
                self.owner.clear()?;
                return Ok(Action::Reply(
                    if self.bengali {
                        "তোমার সংরক্ষিত ব্যক্তিগত তথ্য মুছে দিয়েছি।"
                    } else {
                        "I cleared the saved owner details."
                    }
                    .into(),
                ));
            }
            return Ok(Action::Reply(
                if self.bengali {
                    "আমি তোমার সংরক্ষিত তথ্য রেখেছি।"
                } else {
                    "I kept your saved details."
                }
                .into(),
            ));
        }
        if matches!(clean, "camera off" | "ক্যামেরা বন্ধ") {
            return Ok(Action::Camera(false));
        }
        if matches!(clean, "camera on" | "ক্যামেরা চালু") {
            return Ok(Action::Camera(true));
        }
        if matches!(
            clean,
            "what do you see"
                | "what can you see"
                | "describe the camera"
                | "what does the camera see"
        ) || matches!(
            clean,
            "তুমি কী দেখছ" | "তুমি কি দেখছ" | "ক্যামেরায় কী দেখছ" | "ক্যামেরায় কী দেখছ"
        ) {
            let answer = match camera {
                None => {
                    if self.bengali {
                        "ক্যামেরা বন্ধ, অথবা সাম্প্রতিক ছবি পাইনি।".into()
                    } else {
                        "The camera is off or has no recent frame.".into()
                    }
                }
                Some(c) => {
                    if self.bengali {
                        format!("আমি {}টি মুখ, {} শতাংশ উজ্জ্বলতা, এবং {} শতাংশ নড়াচড়া দেখতে পাচ্ছি। কাউকে শনাক্ত করতে পারি না।", c.faces, c.brightness, c.motion)
                    } else {
                        format!("I detect {} face(s), brightness {} percent, and motion {} percent. I cannot identify anyone.", c.faces, c.brightness, c.motion)
                    }
                }
            };
            return Ok(Action::Reply(answer));
        }
        if matches!(
            clean,
            "what do you know about me" | "what do you remember about me" | "who am i"
        ) || matches!(
            clean,
            "আমার সম্পর্কে কী জানো" | "আমার সম্পর্কে কি জানো" | "আমার কথা কী মনে আছে"
        ) {
            return Ok(Action::Reply(if self.bengali {
                self.owner.describe_bengali()
            } else {
                self.owner.describe()
            }));
        }
        if matches!(
            clean,
            "forget everything about me" | "forget my details" | "forget all about me"
        ) || matches!(clean, "আমার সব তথ্য ভুলে যাও" | "আমার তথ্য মুছে দাও")
        {
            self.forget_pending = true;
            return Ok(Action::Reply(
                if self.bengali {
                    "তথ্য মুছতে ‘হ্যাঁ ভুলে যাও’ বলো।"
                } else {
                    "Say confirm forget to clear your saved details."
                }
                .into(),
            ));
        }
        if lower.starts_with("my name is ") {
            self.owner.name(&text["my name is ".len()..])?;
            return Ok(Action::Reply(format!(
                "I will remember your name, {}.",
                self.owner.name.as_deref().unwrap_or("")
            )));
        }
        if let Some(name) = text.strip_prefix("আমার নাম ") {
            self.owner.name(name)?;
            return Ok(Action::Reply(format!(
                "তোমার নাম {}—মনে রাখলাম।",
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
        for prefix in ["মনে রেখো যে ", "মনে রাখো ", "মনে রেখো "]
        {
            if let Some(fact) = text.strip_prefix(prefix) {
                self.owner.remember(fact)?;
                return Ok(Action::Reply("ঠিক আছে, মনে রাখলাম।".into()));
            }
        }
        if matches!(
            clean,
            "hello" | "hi" | "hey" | "হ্যালো" | "হাই" | "আসসালামু আলাইকুম"
        ) {
            return Ok(Action::Reply(self.greeting()));
        }
        if clean == "how are you" {
            return Ok(Action::Reply(
                "I'm here and ready to talk. What is on your mind?".into(),
            ));
        }
        if matches!(
            clean,
            "i am fine" | "i am good" | "i am well" | "i feel good"
        ) || matches!(
            clean,
            "কেমন আছ"
                | "কেমন আছো"
                | "তুমি কেমন আছ"
                | "আমি ভালো আছি"
                | "আমি ভাল আছি"
        ) {
            return Ok(Action::Reply(
                if self.bengali {
                    "আমি কথা বলতে প্রস্তুত। আজ কী নিয়ে জানতে বা কথা বলতে চাও?"
                } else {
                    "I'm glad to hear that. What has been interesting to you lately?"
                }
                .into(),
            ));
        }
        if lower.starts_with("i like ") || lower.starts_with("i enjoy ") {
            return Ok(Action::Reply("What do you enjoy most about it? You can say ‘remember that’ if you want me to save the detail.".into()));
        }
        if matches!(clean, "ধন্যবাদ" | "অনেক ধন্যবাদ") {
            return Ok(Action::Reply("স্বাগতম। আর কিছু নিয়ে কথা বলতে চাইলে বলো।".into()));
        }
        if matches!(
            clean,
            "tell me more" | "more" | "continue" | "আরও বলো" | "আরো বলো" | "চালিয়ে যাও" | "চালিয়ে যাও"
        ) {
            if let Some(article) = self.last.clone() {
                if article.next < excerpts(&article.text).len() {
                    return Ok(Action::Reply(self.answer(article)));
                }
            }
            return Ok(Action::Reply(
                if self.bengali {
                    "কোন অংশটি জানতে চাও? চাইলে প্রশ্নটি একটু নির্দিষ্ট করে বলতে পারো।"
                } else {
                    "Which part should we explore next? You can ask a more specific follow-up."
                }
                .into(),
            ));
        }
        if let Some(reply) = self.learner.corrected_reply(text) {
            self.last_prompt = Some(text.to_string());
            return Ok(Action::Reply(reply));
        }
        if let Some(query) = query_for(text) {
            self.last_prompt = Some(text.to_string());
            return Ok(Action::Reply(
                match lookup(&query, self.internet, cfg, self.bengali) {
                    Ok(a) => self.answer(a),
                    Err(_) => {
                        if self.bengali {
                            "বিশ্বকোষ বা আমার সংরক্ষিত তথ্যে এখনো মিল পাইনি। বিষয়টি অন্যভাবে বলতে পারো, অথবা আমাকে শেখাতে পারো।".into()
                        } else {
                            "I could not find a matching source. Could you phrase the topic another way, or teach me what you want me to know?".into()
                        }
                    }
                },
            ));
        }
        if self.bengali {
            Ok(Action::Reply("আমি শুনছি। তুমি বাংলায় প্রশ্ন করতে পারো, ‘মনে রাখো’ বলে তথ্য শেখাতে পারো, অথবা আমার উত্তর ঠিক করে দিতে পারো।".into()))
        } else {
            Ok(Action::Reply("I am listening. Ask me a question, say ‘remember that’ to teach me a fact, or correct one of my answers so I can learn your preferred response.".into()))
        }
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
            bengali: false,
            last: None,
            last_prompt: None,
            last_response: None,
            awaiting_correction: false,
            learner: DialogueLearner {
                examples: Vec::new(),
                path: std::env::temp_dir().join("fibu-dialogue-test.txt"),
            },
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
