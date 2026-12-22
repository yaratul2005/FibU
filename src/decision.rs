//! Decision algorithm — explainable action selection.
//!
//! Every prompt is scored against each candidate action and the winner is
//! chosen by score, never by hidden state. `fibu decide <prompt>` prints
//! the full trace, so anyone can audit why FibU answered the way it did.
//!
//! Candidates and base scoring:
//!   Clarify   1.00  empty prompt
//!   UseMemory 0.95  prompt explicitly asks what FibU remembers
//!   UseRule   0.55 + 0.09 * rule weight (cap 0.99)
//!   UseData   0.35 + 0.15 * matching words (cap 0.90)
//!   Bootstrap 0.30  fallback generative engine

use crate::data::Chunk;
use crate::learn::Rule;

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    UseRule(u64),
    UseData(u64),
    UseMemory,
    Bootstrap,
    Clarify,
}

#[derive(Debug, Clone)]
/// Programmatic decision record; 	race is the human-readable view of it.
#[allow(dead_code)]
pub struct Decision {
    pub action: Action,
    pub score: f64,
    pub reason: String,
    pub trace: Vec<String>,
}

fn candidate(trace: &mut Vec<String>, name: &str, score: f64, detail: &str) {
    trace.push(format!("  {name:<10} score={score:.2}  {detail}"));
}

pub fn decide(prompt: &str, rule: Option<&Rule>, data_hits: &[(&Chunk, usize)], memory_intent: bool) -> Decision {
    let p = prompt.trim();
    let mut trace = vec![format!("decide: \"{p}\"")];
    if p.is_empty() {
        candidate(&mut trace, "Clarify", 1.00, "empty prompt");
        return Decision { action: Action::Clarify, score: 1.0, reason: "empty prompt — ask for input".into(), trace };
    }

    let mut best: (Action, f64, String) = (Action::Bootstrap, 0.30, "no learned rule or data matched — bootstrap engine".into());
    candidate(&mut trace, "Bootstrap", 0.30, "fallback engine (always available)");

    if memory_intent {
        candidate(&mut trace, "UseMemory", 0.95, "prompt asks about memory");
        if 0.95 > best.1 { best = (Action::UseMemory, 0.95, "prompt explicitly asks what FibU remembers".into()); }
    }
    if let Some(r) = rule {
        let s = (0.55 + 0.09 * r.weight).min(0.99);
        candidate(&mut trace, "UseRule", s, &format!("rule #{} \"{}\" weight={:.2} hits={}", r.id, r.trigger, r.weight, r.hits));
        if s > best.1 { best = (Action::UseRule(r.id), s, format!("learned rule #{} matched \"{}\"", r.id, r.trigger)); }
    }
    if let Some((c, overlap)) = data_hits.first() {
        let s = (0.35 + 0.15 * (*overlap as f64)).min(0.90);
        candidate(&mut trace, "UseData", s, &format!("chunk #{} ({} matching words, source={})", c.id, overlap, c.source));
        if s > best.1 { best = (Action::UseData(c.id), s, format!("data cloud chunk #{} matched {} word(s)", c.id, overlap)); }
    }

    trace.push(format!("  => {:?} score={:.2} — {}", best.0, best.1, best.2));
    Decision { action: best.0, score: best.1, reason: best.2, trace }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_prompt_clarifies() {
        assert_eq!(decide("  ", None, &[], false).action, Action::Clarify);
    }

    #[test]
    fn strong_rule_beats_data() {
        let r = Rule { id: 7, trigger: "ping".into(), response: "pong".into(), weight: 3.0, hits: 9 };
        let c = Chunk { id: 1, text: "ping is a network tool".into(), source: "t".into(), tags: vec![] };
        let d = decide("ping", Some(&r), &[(&c, 1)], false);
        assert_eq!(d.action, Action::UseRule(7));
    }

    #[test]
    fn falls_back_to_bootstrap() {
        assert_eq!(decide("something entirely new", None, &[], false).action, Action::Bootstrap);
    }
}
