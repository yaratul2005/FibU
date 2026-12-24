//! Self-learning rule engine.
//!
//! Rules are explicit and inspectable: `id|trigger|response|weight|hits`.
//! FibU learns two ways:
//!  1. Taught rules (`fibu teach <trigger> => <response>`) start at weight 1.0.
//!  2. Auto-learned rules: when the same prompt is observed 3 times, the last
//!     response is promoted into a rule so the next identical prompt is
//!     answered from learned behaviour, not regenerated.
//! Observation counts persist in `<rules>.obs` so auto-learning survives
//! across one-shot `fibu ask` processes, not just a single chat session.
//! Every rule hit reinforces its weight; rules can be listed with `fibu rules`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub const AUTO_LEARN_THRESHOLD: u32 = 3;

#[derive(Debug, Clone)]
pub struct Rule {
    pub id: u64,
    pub trigger: String,
    pub response: String,
    pub weight: f64,
    pub hits: u64,
}

#[derive(Debug)]
pub struct RuleEngine {
    pub rules: Vec<Rule>,
    observations: HashMap<String, u32>,
    path: String,
    obs_path: String,
}

/// Hash technology for the self-learning module: every trigger is
/// indexed by its DNA fingerprint, so exact rule lookup is a hash hit.
pub fn trigger_hash(trigger: &str) -> String {
    crate::dna::fingerprint_of(trigger)
}

pub fn normalize(text: &str) -> String {
    text.trim().to_lowercase()
}

fn esc(s: &str) -> String {
    s.replace('%', "%25").replace('|', "%7C").replace('\n', " ")
}
fn unesc(s: &str) -> String {
    s.replace("%7C", "|").replace("%25", "%")
}

impl RuleEngine {
    pub fn load(path: &str) -> Self {
        let mut rules = Vec::new();
        if Path::new(path).exists() {
            for line in fs::read_to_string(path).unwrap_or_default().lines() {
                let f: Vec<&str> = line.split('|').collect();
                if f.len() == 5 {
                    if let (Ok(id), Ok(w), Ok(h)) = (f[0].parse(), f[3].parse(), f[4].parse()) {
                        rules.push(Rule { id, trigger: unesc(f[1]), response: unesc(f[2]), weight: w, hits: h });
                    }
                }
            }
        }
        let obs_path = format!("{path}.obs");
        let mut observations = HashMap::new();
        if Path::new(&obs_path).exists() {
            for line in fs::read_to_string(&obs_path).unwrap_or_default().lines() {
                let mut parts = line.splitn(2, '|');
                if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                    if let Ok(n) = v.parse() { observations.insert(k.to_string(), n); }
                }
            }
        }
        Self { rules, observations, path: path.to_string(), obs_path }
    }

    pub fn save(&self) {
        let body = self.rules.iter()
            .map(|r| format!("{}|{}|{}|{:.3}|{}", r.id, esc(&r.trigger), esc(&r.response), r.weight, r.hits))
            .collect::<Vec<_>>().join("\n");
        let _ = fs::write(&self.path, body);
    }

    fn save_observations(&self) {
        let body = self.observations.iter().map(|(k, v)| format!("{k}|{v}")).collect::<Vec<_>>().join("\n");
        let _ = fs::write(&self.obs_path, body);
    }

    fn next_id(&self) -> u64 {
        self.rules.iter().map(|r| r.id).max().unwrap_or(0) + 1
    }

    /// Add or replace a rule for `trigger`. Returns the rule id.
    pub fn teach(&mut self, trigger: &str, response: &str) -> u64 {
        let trigger = normalize(trigger);
        if let Some(r) = self.rules.iter_mut().find(|r| r.trigger == trigger) {
            r.response = response.trim().to_string();
            r.weight = (r.weight + 0.5).min(5.0);
            let id = r.id;
            self.save();
            return id;
        }
        let id = self.next_id();
        self.rules.push(Rule { id, trigger, response: response.trim().to_string(), weight: 1.0, hits: 0 });
        self.save();
        id
    }

    /// Observe a prompt/response pair. Promotes a repeated prompt into an
    /// auto-learned rule once it crosses AUTO_LEARN_THRESHOLD.
    /// Returns the new rule id when a rule was just learned.
    pub fn observe(&mut self, prompt: &str, response: &str) -> Option<u64> {
        let key = normalize(prompt);
        if key.is_empty() || self.rules.iter().any(|r| r.trigger == key) {
            return None;
        }
        let count = {
            let e = self.observations.entry(key.clone()).or_insert(0);
            *e += 1;
            *e
        };
        self.save_observations();
        if count >= AUTO_LEARN_THRESHOLD {
            let id = self.next_id();
            self.rules.push(Rule { id, trigger: key, response: response.trim().to_string(), weight: 0.8, hits: 0 });
            self.save();
            return Some(id);
        }
        None
    }

    /// Best rule for a prompt: hash-exact hit first (DNA fingerprint of
    /// the trigger), then contains match ranked by weight.
    pub fn find(&self, prompt: &str) -> Option<&Rule> {
        let p = normalize(prompt);
        let h = trigger_hash(&p);
        if let Some(r) = self.rules.iter().find(|r| trigger_hash(&r.trigger) == h) {
            return Some(r);
        }
        self.rules.iter()
            .filter(|r| p == r.trigger || p.contains(&r.trigger) || (!p.is_empty() && r.trigger.contains(&p)))
            .max_by(|a, b| a.weight.partial_cmp(&b.weight).unwrap_or(std::cmp::Ordering::Equal))
    }

    /// Reinforce a rule after it produced an answer.
    pub fn reinforce(&mut self, id: u64) {
        if let Some(r) = self.rules.iter_mut().find(|r| r.id == id) {
            r.hits += 1;
            r.weight = (r.weight + 0.05).min(5.0);
            self.save();
        }
    }

    /// Adjust a rule using explicit user feedback. Returns the new weight.
    pub fn feedback(&mut self, id: u64, good: bool) -> Option<f64> {
        let rule = self.rules.iter_mut().find(|r| r.id == id)?;
        let delta = if good { 0.10 } else { -0.20 };
        rule.weight = (rule.weight + delta).clamp(0.2, 5.0);
        let weight = rule.weight;
        self.save();
        Some(weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(name: &str) -> RuleEngine {
        let p = std::env::temp_dir().join(format!("fibu-rules-test-{}-{name}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(format!("{}.obs", p.display()));
        RuleEngine::load(p.to_str().unwrap())
    }

    #[test]
    fn taught_rule_is_found_and_reinforced() {
        let mut e = engine("teach");
        let id = e.teach("ping", "pong");
        assert_eq!(e.find("ping").unwrap().response, "pong");
        e.reinforce(id);
        assert_eq!(e.rules[0].hits, 1);
    }

    #[test]
    fn repeated_prompt_auto_learns() {
        let mut e = engine("auto");
        assert!(e.observe("hello there", "hi").is_none());
        assert!(e.observe("hello there", "hi").is_none());
        assert!(e.observe("hello there", "hi").is_some());
        assert_eq!(e.find("hello there").unwrap().response, "hi");
    }

    #[test]
    fn observations_survive_reload() {
        let p = std::env::temp_dir().join(format!("fibu-rules-test-{}-reload.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(format!("{}.obs", p.display()));
        let path = p.to_str().unwrap().to_string();
        {
            let mut e = RuleEngine::load(&path);
            assert!(e.observe("again and again", "ok").is_none());
            assert!(e.observe("again and again", "ok").is_none());
        }
        let mut e = RuleEngine::load(&path);
        assert!(e.observe("again and again", "ok").is_some());
    }

    #[test]
    fn feedback_changes_persisted_weight() {
        let p = std::env::temp_dir().join(format!("fibu-feedback-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let path = p.to_str().unwrap();
        let mut e = RuleEngine::load(path);
        let id = e.teach("hello", "world");
        assert!((e.feedback(id, false).unwrap() - 0.8).abs() < 1e-9);
        assert!(e.feedback(id + 1, true).is_none());
        let mut restored = RuleEngine::load(path);
        assert!((restored.rules[0].weight - 0.8).abs() < 1e-9);
        assert!((restored.feedback(id, true).unwrap() - 0.9).abs() < 1e-9);
        for _ in 0..20 { restored.feedback(id, false); }
        assert_eq!(restored.rules[0].weight, 0.2);
    }
}
