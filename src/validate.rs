//! Validation engine — FibU accepts or denies incoming data by itself.
//!
//! Every contributor input (data chunk, taught rule, galaxy planet, bulk
//! import line) passes through here first. The verdict is deterministic
//! and explainable: a denial always lists the exact rules that failed.
//! The same rules are documented for humans in docs/DATA_ENRICHMENT.md —
//! code and guide must never drift apart.
//!
//! Rules (kind = chunk / rule part / planet):
//!   R1 not empty
//!   R2 length 3..=2000 chars
//!   R3 contains at least one meaningful word (3+ alphanumeric chars)
//!   R4 no control characters (except plain space)
//!   R5 no spam runs (same char repeated more than 20 times)
//!   R6 rules only: trigger and response must differ

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Accept,
    Deny(Vec<String>),
}

impl Verdict {
    pub fn is_accept(&self) -> bool { matches!(self, Verdict::Accept) }
    pub fn describe(&self) -> String {
        match self {
            Verdict::Accept => "ACCEPTED".to_string(),
            Verdict::Deny(reasons) => format!("DENIED ({})", reasons.join("; ")),
        }
    }
}

pub const MIN_LEN: usize = 3;
pub const MAX_LEN: usize = 2000;
pub const MAX_RUN: usize = 20;

pub fn validate_text(text: &str) -> Verdict {
    let t = text.trim();
    let mut reasons: Vec<String> = Vec::new();
    if t.is_empty() {
        return Verdict::Deny(vec!["R1: empty input".to_string()]);
    }
    let len = t.chars().count();
    if len < MIN_LEN { reasons.push(format!("R2: too short ({len} chars, minimum {MIN_LEN})")); }
    if len > MAX_LEN { reasons.push(format!("R2: too long ({len} chars, maximum {MAX_LEN})")); }
    let has_word = t.split(|c: char| !c.is_alphanumeric()).any(|w| w.chars().count() >= 3);
    if !has_word { reasons.push("R3: no meaningful word (need a word of 3+ letters/digits)".to_string()); }
    if t.chars().any(|c| c.is_control()) { reasons.push("R4: control characters are not allowed".to_string()); }
    let mut run = 1usize;
    let mut prev: Option<char> = None;
    for c in t.chars() {
        if Some(c) == prev { run += 1; if run > MAX_RUN { reasons.push(format!("R5: spam run of '{c}' repeated more than {MAX_RUN} times")); break; } }
        else { prev = Some(c); run = 1; }
    }
    if reasons.is_empty() { Verdict::Accept } else { Verdict::Deny(reasons) }
}

pub fn validate_rule(trigger: &str, response: &str) -> Verdict {
    let mut reasons: Vec<String> = Vec::new();
    if let Verdict::Deny(r) = validate_text(trigger) { reasons.extend(r.iter().map(|x| format!("trigger {x}"))); }
    if let Verdict::Deny(r) = validate_text(response) { reasons.extend(r.iter().map(|x| format!("response {x}"))); }
    if !trigger.trim().is_empty() && trigger.trim().eq_ignore_ascii_case(response.trim()) {
        reasons.push("R6: trigger and response must differ".to_string());
    }
    if reasons.is_empty() { Verdict::Accept } else { Verdict::Deny(reasons) }
}

/// One line of a contributor bulk file (see docs/DATA_ENRICHMENT.md):
///   DATA|<source>|<text>      RULE|<trigger>|<response>      PLANET|<text>
/// Blank lines and `#` comments return None.
#[derive(Debug, Clone, PartialEq)]
pub enum Contribution {
    Data { source: String, text: String },
    Rule { trigger: String, response: String },
    Planet { text: String },
}

pub fn parse_contribution(line: &str) -> Option<Contribution> {
    let line = line.trim_start_matches('\u{FEFF}').trim();
    if line.is_empty() || line.starts_with('#') { return None; }
    let f: Vec<&str> = line.splitn(3, '|').collect();
    match f.first().copied() {
        Some("DATA") if f.len() == 3 => Some(Contribution::Data { source: f[1].trim().to_string(), text: f[2].trim().to_string() }),
        Some("RULE") if f.len() == 3 => Some(Contribution::Rule { trigger: f[1].trim().to_string(), response: f[2].trim().to_string() }),
        Some("PLANET") if f.len() >= 2 => Some(Contribution::Planet { text: line[7..].trim().to_string() }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_fact() {
        assert!(validate_text("the capital of France is Paris").is_accept());
    }

    #[test]
    fn denies_empty_short_and_spam() {
        assert!(!validate_text("   ").is_accept());
        assert!(!validate_text("hi").is_accept());
        assert!(!validate_text(&"a".repeat(30)).is_accept());
    }

    #[test]
    fn denies_rule_that_echoes_itself() {
        assert!(!validate_rule("ping", "ping").is_accept());
        assert!(validate_rule("ping", "pong").is_accept());
    }

    #[test]
    fn parses_contribution_lines() {
        assert_eq!(parse_contribution("# comment"), None);
        assert_eq!(parse_contribution("DATA|wiki|water is H2O"), Some(Contribution::Data { source: "wiki".into(), text: "water is H2O".into() }));
        assert_eq!(parse_contribution("RULE|ping|pong"), Some(Contribution::Rule { trigger: "ping".into(), response: "pong".into() }));
        assert_eq!(parse_contribution("PLANET|stars shine bright"), Some(Contribution::Planet { text: "stars shine bright".into() }));
    }
}
