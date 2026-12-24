//! Autonomous zero-paid-API self-learning loop for FibU (`fibu auto`).
//!
//! Connects FibU's existing islands into one closed, inspectable cycle:
//!   PICK frontier topic (curiosity + novelty)
//!     -> SEARCH open keyless APIs (Wikipedia EN/BN + links, Wikidata,
//!        OpenAlex, arXiv, harness HTTPS URLs, optional SearXNG)
//!     -> COLLECT & VALIDATE (R1..R6, DNA/RNA anti-duplication)
//!     -> ANALYZE (cross-source corroboration, negation/number conflict check,
//!        definition extraction, new topic/link frontier expansion)
//!     -> HARNESS & LEARN (DataCloud, Galaxy planets, Void BlackSID,
//!        Yellow -> Blue atom promotion, low-weight corroborated Rules)
//!     -> VISUALIZE (live `/api/brain` JSON server + standalone HTML5 export)
//!
//! Color model matching the FibU brain visual:
//! - Static atoms: verified, DNA-fingerprinted knowledge chunks.
//! - Yellow stage: active harnessing frontier & newly collected single-source atoms.
//! - Blue stage: persona-building & consolidated knowledge corroborated across
//!   independent sources (or promoted rules / owner memory / dense clusters).
//! - Core: live synthesis telemetry (cycles, energy, curiosity, neuro matrix, power).
//!
//! Honesty boundary: this is deterministic lexical/graph learning and open
//! retrieval memory. It uses no paid APIs, never bypasses CAPTCHAs/paywalls,
//! and does not claim biological consciousness or neural-weight fine-tuning.

use crate::auto_sources::{self, Engine};
use crate::config::Config;
use crate::data::{AddOutcome, DataCloud};
use crate::dna;
use crate::errors::ErrorLog;
use crate::galaxy::{Galaxy, LifeState};
use crate::harness::Harness;
use crate::learn::RuleEngine;
use crate::memory::Memory;
use crate::r#void::VoidState;
use crate::research;
use crate::universe::Universe;
use crate::validate;
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::thread;
use std::time::Duration;

const DEFAULT_SEEDS: &[&str] = &[
    "science",
    "quantum mechanics",
    "artificial intelligence",
    "mathematics",
    "astronomy",
    "biology",
    "computer science",
    "history of science",
    "philosophy of mind",
    "language",
    "information theory",
    "বিজ্ঞান",
    "ইতিহাস",
    "বাংলাদেশ",
];

const STOPWORDS: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "are", "was", "were", "have", "has",
    "had", "not", "but", "into", "over", "also", "about", "which", "their", "there", "these",
    "those", "when", "where", "while", "such", "more", "most", "some", "many", "than", "then",
    "them", "they", "been", "being", "would", "could", "should", "will", "can", "may", "might",
    "between", "through", "after", "before", "under", "other", "each", "both", "very", "used",
    "using", "known", "called", "made", "well", "only", "first", "second", "new", "one", "two",
    "three", "however", "because", "during", "within", "without", "often", "including", "include",
    "includes", "form", "forms", "based", "part", "time", "years", "year", "century", "state",
    "states", "system", "systems", "work", "works", "study", "studies", "paper", "research",
];

const BRAIN_HTML: &str = include_str!("../assets/brain.html");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomStage {
    Yellow,
    Blue,
    Quarantine,
}

impl AtomStage {
    fn as_str(self) -> &'static str {
        match self {
            Self::Yellow => "yellow",
            Self::Blue => "blue",
            Self::Quarantine => "quarantine",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "blue" => Self::Blue,
            "quarantine" => Self::Quarantine,
            _ => Self::Yellow,
        }
    }
}

#[derive(Debug, Clone)]
struct FrontierItem {
    topic: String,
    priority: u32,
    origin: String,
    attempts: u32,
    done: bool,
}

#[derive(Debug, Clone)]
struct AtomMeta {
    chunk_id: u64,
    fingerprint: String,
    stage: AtomStage,
    domains: Vec<String>,
    corroborations: u32,
    conflict_note: String,
    definition: String,
    topic: String,
    updated_unix: u64,
}

#[derive(Debug, Clone, Default)]
struct EngineStats {
    attempts: u64,
    successes: u64,
    chunks_added: u64,
    errors: u64,
    last_unix: u64,
}

#[derive(Debug, Clone)]
struct AutoState {
    path: String,
    frontier_path: String,
    atoms_path: String,
    cycles: u64,
    paused: bool,
    max_chunks: usize,
    max_frontier: usize,
    accepted_total: u64,
    duplicates_total: u64,
    denied_total: u64,
    promoted_blue_total: u64,
    rules_promoted_total: u64,
    conflicts_total: u64,
    last_topic: String,
    last_engine: String,
    last_summary: String,
    updated_unix: u64,
    engines: HashMap<String, EngineStats>,
    frontier: Vec<FrontierItem>,
    atoms: HashMap<u64, AtomMeta>,
}

fn esc(s: &str) -> String {
    s.replace('%', "%25")
        .replace('|', "%7C")
        .replace('\t', " ")
        .replace('\n', " ")
        .replace('\r', " ")
}

fn unesc(s: &str) -> String {
    s.replace("%7C", "|").replace("%25", "%")
}

fn atomic_write(path: &str, body: &str) -> Result<(), String> {
    if path.is_empty() {
        return Ok(());
    }
    let tmp = format!("{path}.{}.tmp", std::process::id());
    fs::write(&tmp, body)
        .and_then(|_| fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("cannot save {path}: {e}")
        })
}

fn companion_path(base: &str, suffix: &str) -> String {
    format!("{base}{suffix}")
}

impl AutoState {
    fn load(path: &str) -> Self {
        let frontier_path = companion_path(path, ".frontier.tsv");
        let atoms_path = companion_path(path, ".atoms.tsv");
        let mut s = Self {
            path: path.to_string(),
            frontier_path,
            atoms_path,
            cycles: 0,
            paused: false,
            max_chunks: 5000,
            max_frontier: 2000,
            accepted_total: 0,
            duplicates_total: 0,
            denied_total: 0,
            promoted_blue_total: 0,
            rules_promoted_total: 0,
            conflicts_total: 0,
            last_topic: String::new(),
            last_engine: String::new(),
            last_summary: "idle".into(),
            updated_unix: 0,
            engines: HashMap::new(),
            frontier: Vec::new(),
            atoms: HashMap::new(),
        };
        if Path::new(path).exists() {
            for line in fs::read_to_string(path).unwrap_or_default().lines() {
                let Some((k, v)) = line.split_once('=') else {
                    continue;
                };
                match k {
                    "cycles" => s.cycles = v.parse().unwrap_or(0),
                    "paused" => s.paused = v == "true",
                    "max_chunks" => s.max_chunks = v.parse().unwrap_or(5000).max(50),
                    "max_frontier" => s.max_frontier = v.parse().unwrap_or(2000).max(50),
                    "accepted_total" => s.accepted_total = v.parse().unwrap_or(0),
                    "duplicates_total" => s.duplicates_total = v.parse().unwrap_or(0),
                    "denied_total" => s.denied_total = v.parse().unwrap_or(0),
                    "promoted_blue_total" => s.promoted_blue_total = v.parse().unwrap_or(0),
                    "rules_promoted_total" => s.rules_promoted_total = v.parse().unwrap_or(0),
                    "conflicts_total" => s.conflicts_total = v.parse().unwrap_or(0),
                    "last_topic" => s.last_topic = unesc(v),
                    "last_engine" => s.last_engine = unesc(v),
                    "last_summary" => s.last_summary = unesc(v),
                    "updated_unix" => s.updated_unix = v.parse().unwrap_or(0),
                    k if k.starts_with("engine.") => {
                        let name = k.trim_start_matches("engine.").to_string();
                        let p: Vec<&str> = v.split(',').collect();
                        if p.len() == 5 {
                            s.engines.insert(
                                name,
                                EngineStats {
                                    attempts: p[0].parse().unwrap_or(0),
                                    successes: p[1].parse().unwrap_or(0),
                                    chunks_added: p[2].parse().unwrap_or(0),
                                    errors: p[3].parse().unwrap_or(0),
                                    last_unix: p[4].parse().unwrap_or(0),
                                },
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
        if Path::new(&s.frontier_path).exists() {
            for line in fs::read_to_string(&s.frontier_path)
                .unwrap_or_default()
                .lines()
            {
                let f: Vec<&str> = line.split('\t').collect();
                if f.len() >= 5 {
                    let topic = unesc(f[0]).trim().to_string();
                    if !topic.is_empty() {
                        s.frontier.push(FrontierItem {
                            topic,
                            priority: f[1].parse().unwrap_or(10),
                            origin: unesc(f[2]),
                            attempts: f[3].parse().unwrap_or(0),
                            done: f[4] == "1",
                        });
                    }
                }
            }
        }
        if s.frontier.is_empty() {
            for seed in DEFAULT_SEEDS {
                s.enqueue(seed, 50, "seed");
            }
        }
        if Path::new(&s.atoms_path).exists() {
            for line in fs::read_to_string(&s.atoms_path)
                .unwrap_or_default()
                .lines()
            {
                let f: Vec<&str> = line.split('\t').collect();
                if f.len() >= 9 {
                    if let Ok(chunk_id) = f[0].parse::<u64>() {
                        let domains: Vec<String> = f[3]
                            .split(',')
                            .map(unesc)
                            .filter(|d| !d.is_empty())
                            .collect();
                        s.atoms.insert(
                            chunk_id,
                            AtomMeta {
                                chunk_id,
                                fingerprint: unesc(f[1]),
                                stage: AtomStage::parse(f[2]),
                                domains,
                                corroborations: f[4].parse().unwrap_or(1),
                                conflict_note: unesc(f[5]),
                                definition: unesc(f[6]),
                                topic: unesc(f[7]),
                                updated_unix: f[8].parse().unwrap_or(0),
                            },
                        );
                    }
                }
            }
        }
        s
    }

    fn save(&self) -> Result<(), String> {
        let mut lines = vec![
            format!("cycles={}", self.cycles),
            format!("paused={}", self.paused),
            format!("max_chunks={}", self.max_chunks),
            format!("max_frontier={}", self.max_frontier),
            format!("accepted_total={}", self.accepted_total),
            format!("duplicates_total={}", self.duplicates_total),
            format!("denied_total={}", self.denied_total),
            format!("promoted_blue_total={}", self.promoted_blue_total),
            format!("rules_promoted_total={}", self.rules_promoted_total),
            format!("conflicts_total={}", self.conflicts_total),
            format!("last_topic={}", esc(&self.last_topic)),
            format!("last_engine={}", esc(&self.last_engine)),
            format!("last_summary={}", esc(&self.last_summary)),
            format!("updated_unix={}", self.updated_unix),
        ];
        let mut eng_keys: Vec<_> = self.engines.keys().collect();
        eng_keys.sort();
        for k in eng_keys {
            let st = &self.engines[k];
            lines.push(format!(
                "engine.{k}={},{},{},{},{}",
                st.attempts, st.successes, st.chunks_added, st.errors, st.last_unix
            ));
        }
        atomic_write(&self.path, &lines.join("\n"))?;

        let f_body = self
            .frontier
            .iter()
            .map(|f| {
                format!(
                    "{}\t{}\t{}\t{}\t{}",
                    esc(&f.topic),
                    f.priority,
                    esc(&f.origin),
                    f.attempts,
                    if f.done { 1 } else { 0 }
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        atomic_write(&self.frontier_path, &f_body)?;

        let mut ids: Vec<_> = self.atoms.keys().copied().collect();
        ids.sort();
        let a_body = ids
            .iter()
            .map(|id| {
                let a = &self.atoms[id];
                let doms = a
                    .domains
                    .iter()
                    .map(|d| esc(d))
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    a.chunk_id,
                    esc(&a.fingerprint),
                    a.stage.as_str(),
                    doms,
                    a.corroborations,
                    esc(&a.conflict_note),
                    esc(&a.definition),
                    esc(&a.topic),
                    a.updated_unix
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        atomic_write(&self.atoms_path, &a_body)
    }

    fn enqueue(&mut self, topic: &str, priority: u32, origin: &str) -> bool {
        let clean = topic
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .trim_matches(|c: char| !c.is_alphanumeric() && !auto_sources::has_bengali(&c.to_string()))
            .to_string();
        let chars = clean.chars().count();
        if chars < 3 || chars > 64 {
            return false;
        }
        let lower = clean.to_lowercase();
        if STOPWORDS.contains(&lower.as_str()) {
            return false;
        }
        if let Some(existing) = self
            .frontier
            .iter_mut()
            .find(|f| f.topic.to_lowercase() == lower)
        {
            if !existing.done {
                existing.priority = existing.priority.max(priority).saturating_add(2).min(100);
            }
            return false;
        }
        if self.frontier.len() >= self.max_frontier {
            // Drop oldest completed item first; otherwise skip.
            if let Some(pos) = self.frontier.iter().position(|f| f.done) {
                self.frontier.remove(pos);
            } else {
                return false;
            }
        }
        self.frontier.push(FrontierItem {
            topic: clean,
            priority: priority.min(100),
            origin: origin.to_string(),
            attempts: 0,
            done: false,
        });
        true
    }

    fn pick_next_topic(&mut self) -> Option<String> {
        let best_idx = self
            .frontier
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.done && f.attempts < 3)
            .max_by_key(|(_, f)| (f.priority, u32::MAX - f.attempts))
            .map(|(i, _)| i)?;
        self.frontier[best_idx].attempts += 1;
        Some(self.frontier[best_idx].topic.clone())
    }

    fn mark_topic_done(&mut self, topic: &str) {
        let lower = topic.to_lowercase();
        if let Some(f) = self
            .frontier
            .iter_mut()
            .find(|f| f.topic.to_lowercase() == lower)
        {
            f.done = true;
        }
    }

    fn pending_frontier(&self) -> Vec<&FrontierItem> {
        let mut p: Vec<_> = self.frontier.iter().filter(|f| !f.done).collect();
        p.sort_by(|a, b| b.priority.cmp(&a.priority));
        p
    }

    fn stage_counts(&self) -> (usize, usize, usize) {
        let (mut blue, mut yellow, mut quarantine) = (0, 0, 0);
        for a in self.atoms.values() {
            match a.stage {
                AtomStage::Blue => blue += 1,
                AtomStage::Yellow => yellow += 1,
                AtomStage::Quarantine => quarantine += 1,
            }
        }
        (blue, yellow, quarantine)
    }

    fn status(&self) -> String {
        let (blue, yellow, quarantine) = self.stage_counts();
        let pending = self.pending_frontier().len();
        let mut eng_lines = Vec::new();
        for e in Engine::ALL {
            if !e.is_available() {
                continue;
            }
            let st = self.engines.get(e.name()).cloned().unwrap_or_default();
            let yield_rate = if st.attempts == 0 {
                0.0
            } else {
                st.chunks_added as f64 / st.attempts as f64
            };
            eng_lines.push(format!(
                "    {:<14} tries {:<4} ok {:<4} chunks {:<5} err {:<3} yield {:.2}",
                e.name(),
                st.attempts,
                st.successes,
                st.chunks_added,
                st.errors,
                yield_rate
            ));
        }
        format!(
            "auto brain: {} · cycles {} · atoms [blue persona: {}, yellow harnessing: {}, quarantine: {}]\n  frontier: {} pending / {} total · accepted {} · duplicates {} · denied {} · conflicts {}\n  learned: {} yellow->blue promotions · {} rules auto-promoted\n  last: [{}] {} — {}\n  engines:\n{}",
            if self.paused { "paused" } else { "ready" },
            self.cycles,
            blue,
            yellow,
            quarantine,
            pending,
            self.frontier.len(),
            self.accepted_total,
            self.duplicates_total,
            self.denied_total,
            self.conflicts_total,
            self.promoted_blue_total,
            self.rules_promoted_total,
            if self.last_engine.is_empty() { "-" } else { &self.last_engine },
            if self.last_topic.is_empty() { "-" } else { &self.last_topic },
            self.last_summary,
            eng_lines.join("\n")
        )
    }
}

/// Extract a clean atomic definition `(trigger, response)` from a sentence when present.
pub(crate) fn extract_definition(text: &str) -> Option<(String, String)> {
    for sentence in text.split(['.', '!', '?', '।']) {
        let s = sentence.trim();
        let len = s.chars().count();
        if len < 22 || len > 240 {
            continue;
        }
        for sep in [" is a ", " is an ", " is the ", " is ", " refers to ", " are "] {
            if let Some((lhs, rhs)) = s.split_once(sep) {
                let subj = lhs.trim();
                let pred = rhs.trim();
                let sw = subj.split_whitespace().count();
                if sw >= 1
                    && sw <= 5
                    && subj.chars().count() >= 3
                    && pred.chars().count() >= 12
                    && !subj.to_lowercase().starts_with("it ")
                    && !subj.to_lowercase().starts_with("this ")
                    && !subj.to_lowercase().starts_with("that ")
                    && !subj.to_lowercase().starts_with("they ")
                    && !subj.to_lowercase().starts_with("he ")
                    && !subj.to_lowercase().starts_with("she ")
                    && !matches!(
                        subj.to_lowercase().as_str(),
                        "it" | "this" | "that" | "they" | "there" | "these" | "those" | "he" | "she"
                    )
                {
                    let trigger = format!("what is {}", subj.to_lowercase());
                    let resp = format!("{s}.");
                    return Some((trigger, resp));
                }
            }
        }
    }
    None
}

/// Extract high-signal candidate topics (capitalized terms + rare informative words) from text.
pub(crate) fn extract_topics(text: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    // 1. Multi-word capitalized concepts (e.g. "General relativity" or "Neural Network").
    let mut i = 0;
    while i + 1 < words.len() && out.len() < max {
        let a = words[i].trim_matches(|c: char| !c.is_alphanumeric());
        let b = words[i + 1].trim_matches(|c: char| !c.is_alphanumeric());
        let cap = |w: &str| {
            w.chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
                && w.chars().count() >= 3
                && !STOPWORDS.contains(&w.to_lowercase().as_str())
        };
        if cap(a) && cap(b) && i > 0 {
            let phrase = format!("{a} {b}");
            if seen.insert(phrase.to_lowercase()) {
                out.push(phrase);
            }
            i += 2;
            continue;
        }
        i += 1;
    }
    // 2. Frequent longer words (EN/BN) as fallback.
    let mut freq: HashMap<String, usize> = HashMap::new();
    for raw in words {
        let w = raw
            .trim_matches(|c: char| !c.is_alphanumeric() && !auto_sources::has_bengali(&c.to_string()))
            .to_lowercase();
        let len = w.chars().count();
        if len >= 6 && len <= 30 && !STOPWORDS.contains(&w.as_str()) && w.chars().any(char::is_alphabetic) {
            *freq.entry(w).or_insert(0) += 1;
        }
    }
    let mut ranked: Vec<_> = freq.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.len().cmp(&a.0.len())));
    for (w, _) in ranked {
        if out.len() >= max {
            break;
        }
        if seen.insert(w.clone()) {
            out.push(w);
        }
    }
    out
}

fn has_negation(s: &str) -> bool {
    let l = s.to_lowercase();
    [" is not ", " are not ", " was not ", " were not ", " cannot ", " can't ", " does not ", " do not ", " never ", " no longer "]
        .iter()
        .any(|p| l.contains(p))
}

fn numbers_in(s: &str) -> HashSet<String> {
    s.split(|c: char| !c.is_ascii_digit())
        .filter(|t| t.len() >= 2 && t.len() <= 8)
        .map(|t| t.to_string())
        .collect()
}

fn detect_conflict(new_text: &str, existing_text: &str) -> Option<String> {
    let d1 = dna::Dna::of(new_text);
    let d2 = dna::Dna::of(existing_text);
    let sim = dna::rna_match(&d1, &d2);
    if sim < 0.45 {
        return None;
    }
    if has_negation(new_text) != has_negation(existing_text) {
        return Some(format!("negation flip with overlapping text (RNA {sim:.2})"));
    }
    let n1 = numbers_in(new_text);
    let n2 = numbers_in(existing_text);
    if sim >= 0.65 && !n1.is_empty() && !n2.is_empty() && n1.is_disjoint(&n2) {
        return Some(format!("numeric mismatch with overlapping text (RNA {sim:.2})"));
    }
    None
}

/// Choose up to 3 independent open zero-key engines for the same topic so each
/// cycle cross-verifies facts across domains (driving real Yellow -> Blue growth).
fn choose_engines(state: &AutoState, topic: &str, allowed: &[Engine], now: u64) -> Vec<Engine> {
    let bn = auto_sources::has_bengali(topic);
    let mut candidates: Vec<Engine> = allowed
        .iter()
        .copied()
        .filter(|e| e.is_available() && (!bn || e.is_bengali_friendly()))
        .collect();
    if candidates.is_empty() {
        return vec![if bn { Engine::WikipediaBn } else { Engine::WikipediaEn }];
    }
    // Prioritize untried engines, then highest yield + staleness bonus.
    candidates.sort_by(|a, b| {
        let score = |e: &Engine| {
            let st = state.engines.get(e.name()).cloned().unwrap_or_default();
            if st.attempts == 0 {
                return 100.0;
            }
            let yield_r = st.chunks_added as f64 / st.attempts.max(1) as f64;
            let age = now.saturating_sub(st.last_unix) as f64 / 30.0;
            let err_pen = (st.errors as f64) * 0.15 / st.attempts.max(1) as f64;
            yield_r + age.min(1.5) - err_pen
        };
        score(b).partial_cmp(&score(a)).unwrap_or(std::cmp::Ordering::Equal)
    });
    // Guarantee at least one encyclopedia + one structured/research source when available.
    let mut picked = Vec::new();
    let preferred_order = if bn {
        vec![Engine::WikipediaBn, Engine::Wikidata, Engine::Searxng]
    } else {
        vec![
            Engine::WikipediaEn,
            Engine::Wikidata,
            if state.cycles % 2 == 0 { Engine::OpenAlex } else { Engine::Arxiv },
            Engine::Searxng,
        ]
    };
    for p in preferred_order {
        if candidates.contains(&p) && !picked.contains(&p) {
            picked.push(p);
            if picked.len() >= 3 {
                return picked;
            }
        }
    }
    for c in candidates {
        if !picked.contains(&c) {
            picked.push(c);
            if picked.len() >= 3 {
                break;
            }
        }
    }
    picked
}

/// Analyze one accepted chunk against existing atoms for corroboration, conflict,
/// yellow->blue promotion, and safe rule learning.
fn analyze_and_promote(
    state: &mut AutoState,
    data: &mut DataCloud,
    learn: &mut RuleEngine,
    galaxy: &mut Galaxy,
    chunk_id: u64,
    text: &str,
    domain: &str,
    topic: &str,
    now: u64,
) {
    let chunk_dna = dna::Dna::of(text);
    let mut domains = vec![domain.to_string()];
    let mut conflict = String::new();
    let mut corroboration_hits = 0u32;

    // Compare against existing atoms (bounded window of recent 200 chunks for O(1)-ish speed).
    let scan_start = data.chunks.len().saturating_sub(200);
    let mut promote_ids = Vec::new();
    for existing in &data.chunks[scan_start..] {
        if existing.id == chunk_id {
            continue;
        }
        let ex_dna = dna::Dna::of(&existing.text);
        let sim = dna::rna_match(&chunk_dna, &ex_dna);
        if sim >= 0.35 {
            let ex_dom = auto_sources::domain_of(&existing.source);
            if ex_dom != domain && !ex_dom.is_empty() && !domains.contains(&ex_dom) {
                domains.push(ex_dom);
                corroboration_hits += 1;
                promote_ids.push((existing.id, domain.to_string()));
            }
            if conflict.is_empty() {
                if let Some(note) = detect_conflict(text, &existing.text) {
                    conflict = note;
                }
            }
        }
    }

    // Update corroborated peers from yellow -> blue (never promote across a conflict).
    if conflict.is_empty() {
        for (peer_id, new_dom) in promote_ids {
            if let Some(meta) = state.atoms.get_mut(&peer_id) {
                if !meta.domains.contains(&new_dom) {
                    meta.domains.push(new_dom);
                }
                meta.corroborations = meta.domains.len() as u32;
                if meta.stage == AtomStage::Yellow && meta.corroborations >= 2 && meta.conflict_note.is_empty() {
                    meta.stage = AtomStage::Blue;
                    meta.updated_unix = now;
                    state.promoted_blue_total += 1;
                    if !meta.definition.is_empty() {
                        if let Some((trig, resp)) = extract_definition(&meta.definition) {
                            if !learn.rules.iter().any(|r| r.trigger == trig) {
                                let id = learn.teach(&trig, &resp);
                                if let Some(r) = learn.rules.iter_mut().find(|r| r.id == id) {
                                    r.weight = 0.65;
                                }
                                learn.save();
                                state.rules_promoted_total += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    let definition = extract_definition(text).map(|(_, r)| r).unwrap_or_default();
    let stage = if !conflict.is_empty() {
        state.conflicts_total += 1;
        AtomStage::Quarantine
    } else if domains.len() >= 2 || corroboration_hits >= 1 {
        state.promoted_blue_total += 1;
        AtomStage::Blue
    } else {
        AtomStage::Yellow
    };

    if stage == AtomStage::Blue && !definition.is_empty() {
        if let Some((trig, resp)) = extract_definition(&definition) {
            if !learn.rules.iter().any(|r| r.trigger == trig) {
                let id = learn.teach(&trig, &resp);
                if let Some(r) = learn.rules.iter_mut().find(|r| r.id == id) {
                    r.weight = 0.65;
                }
                learn.save();
                state.rules_promoted_total += 1;
            }
        }
    }

    // Grow Galaxy while alive (respects Mature / TheEnd).
    if stage != AtomStage::Quarantine
        && !matches!(galaxy.state, LifeState::Mature | LifeState::Collapsing | LifeState::TheEnd)
    {
        let _ = galaxy.extend(text);
    }

    state.atoms.insert(
        chunk_id,
        AtomMeta {
            chunk_id,
            fingerprint: chunk_dna.fingerprint,
            stage,
            domains,
            corroborations: 1 + corroboration_hits,
            conflict_note: conflict,
            definition,
            topic: topic.to_string(),
            updated_unix: now,
        },
    );
}

/// Analyze existing DataCloud chunks locally (backfills atom stages, corroborations, and blue/yellow state).
fn analyze_existing(cfg: &Config) -> Result<String, String> {
    let mut state = AutoState::load(&cfg.auto_path);
    let mut data = DataCloud::load(&cfg.data_path);
    let mut learn = RuleEngine::load(&cfg.rules_path);
    let mut galaxy = Galaxy::load(&cfg.galaxy_path);
    let now = crate::self_state::now_unix();
    let chunks_snapshot: Vec<_> = data
        .chunks
        .iter()
        .map(|c| (c.id, c.text.clone(), c.source.clone()))
        .collect();
    let mut analyzed = 0usize;
    let mut new_topics = 0usize;
    for (id, text, source) in chunks_snapshot {
        let dom = auto_sources::domain_of(&source);
        let topic = extract_topics(&text, 1)
            .into_iter()
            .next()
            .unwrap_or_else(|| "general".into());
        if !state.atoms.contains_key(&id) {
            analyze_and_promote(&mut state, &mut data, &mut learn, &mut galaxy, id, &text, &dom, &topic, now);
            analyzed += 1;
        }
        for t in extract_topics(&text, 2) {
            if state.enqueue(&t, 30, "local-analysis") {
                new_topics += 1;
            }
        }
    }
    state.updated_unix = now;
    state.last_summary = format!("analyzed {analyzed} chunk(s), discovered {new_topics} frontier topic(s)");
    galaxy.persist();
    state.save()?;
    let (blue, yellow, q) = state.stage_counts();
    Ok(format!(
        "auto analyze complete: {analyzed} new atom(s) classified, {new_topics} topic(s) queued\n  blue persona: {blue} · yellow harnessing: {yellow} · quarantine: {q} · rules promoted: {}",
        state.rules_promoted_total
    ))
}

/// Ingest a local text/markdown file or directory through the exact same auto analyze/learn pipeline.
fn ingest_local_path(cfg: &Config, target: &str) -> Result<String, String> {
    let mut state = AutoState::load(&cfg.auto_path);
    let mut data = DataCloud::load(&cfg.data_path);
    let mut learn = RuleEngine::load(&cfg.rules_path);
    let mut galaxy = Galaxy::load(&cfg.galaxy_path);
    let mut void_state = VoidState::load(&cfg.void_path);
    let now = crate::self_state::now_unix();
    let files = crate::r#void::gather_files(&[target.to_string()]);
    if files.is_empty() {
        return Err(format!("no .txt/.md files found at {target}"));
    }
    let sid = void_state.next_blacksid();
    let (mut added, mut dup, mut denied, mut leads) = (0usize, 0usize, 0usize, 0usize);
    for file in files {
        let body = match fs::read_to_string(&file) {
            Ok(b) => b,
            Err(_) => continue,
        };
        let label = format!("local:{}", file.file_name().and_then(|n| n.to_str()).unwrap_or("file"));
        let dom = label.clone();
        for piece in research::chunks(&body).into_iter().take(24) {
            if !validate::validate_text(&piece).is_accept() {
                denied += 1;
                continue;
            }
            match data.add_checked(&piece, &label) {
                AddOutcome::Added(id) => {
                    added += 1;
                    let topic = extract_topics(&piece, 1)
                        .into_iter()
                        .next()
                        .unwrap_or_else(|| "local".into());
                    analyze_and_promote(&mut state, &mut data, &mut learn, &mut galaxy, id, &piece, &dom, &topic, now);
                    for t in extract_topics(&piece, 3) {
                        if state.enqueue(&t, 35, "local") {
                            leads += 1;
                        }
                    }
                }
                _ => dup += 1,
            }
        }
    }
    state.cycles += 1;
    state.accepted_total += added as u64;
    state.duplicates_total += dup as u64;
    state.denied_total += denied as u64;
    state.last_engine = "local".into();
    state.last_topic = target.to_string();
    state.last_summary = format!("[{sid}] +{added} added, {dup} dup, {denied} denied, +{leads} leads");
    state.updated_unix = now;
    void_state.cycles += 1;
    void_state.accepted += added as u64;
    void_state.duplicates += dup as u64;
    void_state.denied += denied as u64;
    void_state.save();
    galaxy.persist();
    state.save()?;
    Ok(format!("auto local [{sid}]: {added} added, {dup} duplicates, {denied} denied, {leads} new frontier leads"))
}

fn run_one_cycle(cfg: &Config, allowed: &[Engine]) -> Result<Option<String>, String> {
    let mut state = AutoState::load(&cfg.auto_path);
    if state.paused {
        return Ok(None);
    }
    let mut data = DataCloud::load(&cfg.data_path);
    if data.chunks.len() >= state.max_chunks {
        state.last_summary = format!("chunk cap reached ({}/{}); pause or raise --max-chunks", data.chunks.len(), state.max_chunks);
        state.save()?;
        return Ok(Some(state.last_summary));
    }
    let mut learn = RuleEngine::load(&cfg.rules_path);
    let mut galaxy = Galaxy::load(&cfg.galaxy_path);
    let mut harness = Harness::load(&cfg.harness_path);
    let mut void_state = VoidState::load(&cfg.void_path);
    let err_log = ErrorLog::new(&cfg.errors_path);
    let now = crate::self_state::now_unix();
    let sid = void_state.next_blacksid();

    let Some(topic) = state.pick_next_topic() else {
        // Re-seed gently from existing knowledge if frontier ever empties.
        for c in data.chunks.iter().rev().take(5) {
            for t in extract_topics(&c.text, 2) {
                state.enqueue(&t, 20, "recycle");
            }
        }
        state.last_summary = "frontier refilled from existing memory".into();
        state.save()?;
        return Ok(Some(state.last_summary));
    };

    let engines = choose_engines(&state, &topic, allowed, now);
    state.last_topic = topic.clone();
    state.last_engine = engines
        .iter()
        .map(|e| e.name())
        .collect::<Vec<_>>()
        .join("+");

    // Also advance one due registered HTTPS source from harness if available.
    let harness_msg = research::step(&mut harness, &mut data);

    let (mut added, mut dup, mut denied, mut leads, mut hits) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut errs: Vec<String> = Vec::new();
    for engine in &engines {
        let st = state.engines.entry(engine.name().to_string()).or_default();
        st.attempts += 1;
        st.last_unix = now;
        match auto_sources::search(*engine, &topic) {
            Ok(items) => {
                let mut eng_added = 0usize;
                let mut got_any = false;
                for item in items {
                    got_any = true;
                    for link in &item.discovered_topics {
                        if state.enqueue(link, 45, engine.name()) {
                            leads += 1;
                        }
                    }
                    for piece in research::chunks(&item.text).into_iter().take(6) {
                        if data.chunks.len() >= state.max_chunks {
                            break;
                        }
                        if !validate::validate_text(&piece).is_accept() {
                            denied += 1;
                            continue;
                        }
                        match data.add_checked(&piece, &item.source_url) {
                            AddOutcome::Added(id) => {
                                added += 1;
                                eng_added += 1;
                                analyze_and_promote(
                                    &mut state,
                                    &mut data,
                                    &mut learn,
                                    &mut galaxy,
                                    id,
                                    &piece,
                                    &item.domain,
                                    &item.title,
                                    now,
                                );
                                for t in extract_topics(&piece, 3) {
                                    if state.enqueue(&t, 32, "extracted") {
                                        leads += 1;
                                    }
                                }
                            }
                            _ => dup += 1,
                        }
                    }
                }
                if got_any {
                    hits += 1;
                    let st = state.engines.entry(engine.name().to_string()).or_default();
                    st.successes += 1;
                    st.chunks_added += eng_added as u64;
                }
            }
            Err(e) => {
                let st = state.engines.entry(engine.name().to_string()).or_default();
                st.errors += 1;
                let pid = err_log.record("auto", &format!("{}: {e}", engine.name()));
                errs.push(format!("{} [{pid}]", engine.name()));
            }
        }
    }
    if hits > 0 {
        state.mark_topic_done(&topic);
    }
    state.last_summary = if errs.is_empty() {
        format!("+{added} added, {dup} dup, {denied} denied, +{leads} leads ({hits}/{} engines)", engines.len())
    } else {
        format!("+{added} added, {dup} dup, +{leads} leads ({hits}/{} ok, err: {})", engines.len(), errs.join(","))
    };

    state.cycles += 1;
    state.accepted_total += added as u64;
    state.duplicates_total += dup as u64;
    state.denied_total += denied as u64;
    state.updated_unix = now;

    void_state.cycles += 1;
    void_state.accepted += added as u64;
    void_state.duplicates += dup as u64;
    void_state.denied += denied as u64;
    void_state.save();
    galaxy.persist();
    state.save()?;

    let (blue, yellow, q) = state.stage_counts();
    let mut line = format!(
        "[{sid}] cycle {} · [{}] · \"{}\" -> {} | atoms B:{blue} Y:{yellow} Q:{q} | frontier {}",
        state.cycles,
        state.last_engine,
        topic,
        state.last_summary,
        state.pending_frontier().len()
    );
    if let Some(hm) = harness_msg {
        line.push_str(&format!("\n  {hm}"));
    }
    Ok(Some(line))
}

fn json_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Build the JSON payload consumed by `assets/brain.html` (live serve & Kaggle export).
pub fn build_brain_json(cfg: &Config) -> String {
    let state = AutoState::load(&cfg.auto_path);
    let data = DataCloud::load(&cfg.data_path);
    let learn = RuleEngine::load(&cfg.rules_path);
    let mem = Memory::load(&cfg.memory_path);
    let galaxy = Galaxy::load(&cfg.galaxy_path);
    let universe = Universe::load(&cfg.universe_path);
    let (blue_count, yellow_count, quarantine_count) = state.stage_counts();
    let creator = env::var("FIBU_CREATOR").unwrap_or_else(|_| "Yaser Ahmmed Ratul".into());

    // Build visible atom nodes (up to 360 for smooth 60fps canvas rendering).
    struct Node {
        id: String,
        label: String,
        text: String,
        source: String,
        stage: &'static str,
        corr: u32,
        weight: f64,
        orbit: f64,
        dna_hash: String,
        raw_text: String,
    }
    let mut nodes: Vec<Node> = Vec::new();

    // 1. Persona core: rules & owner memory -> Blue atoms.
    for r in learn.rules.iter().take(48) {
        nodes.push(Node {
            id: format!("rule:{}", r.id),
            label: r.trigger.chars().take(36).collect(),
            text: r.response.chars().take(220).collect(),
            source: format!("rule#{} (hits {}, w={:.2})", r.id, r.hits, r.weight),
            stage: "blue",
            corr: (r.hits as u32).saturating_add(2),
            weight: (r.weight / 2.0).clamp(0.4, 2.2),
            orbit: (0.28 + 0.16 * (1.0 - (r.weight / 5.0).min(1.0))).clamp(0.24, 0.48),
            dna_hash: dna::fingerprint_of(&r.trigger),
            raw_text: format!("{} {}", r.trigger, r.response),
        });
    }
    for (i, m) in mem.entries.iter().take(24).enumerate() {
        nodes.push(Node {
            id: format!("mem:{i}"),
            label: "memory".into(),
            text: m.chars().take(220).collect(),
            source: "persistent memory".into(),
            stage: "blue",
            corr: 3,
            weight: 1.25,
            orbit: 0.25 + (i % 5) as f64 * 0.03,
            dna_hash: dna::fingerprint_of(m),
            raw_text: m.clone(),
        });
    }

    // 2. Knowledge chunks -> Blue (consolidated/corroborated), Yellow (new harnessing), Quarantine.
    let take_chunks = data.chunks.len().min(220);
    let start_chunk = data.chunks.len().saturating_sub(take_chunks);
    for c in &data.chunks[start_chunk..] {
        let meta = state.atoms.get(&c.id);
        let stage = meta.map(|m| m.stage).unwrap_or(AtomStage::Yellow);
        let corr = meta.map(|m| m.corroborations).unwrap_or(1);
        let label = meta
            .map(|m| m.topic.clone())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| format!("atom #{}", c.id));
        let orbit = match stage {
            AtomStage::Blue => (0.34 + 0.28 * (1.0 / (corr as f64 + 0.6))).clamp(0.32, 0.64),
            AtomStage::Yellow => (0.62 + ((c.id % 19) as f64 / 19.0) * 0.30).clamp(0.60, 0.94),
            AtomStage::Quarantine => 0.98,
        };
        nodes.push(Node {
            id: format!("chunk:{}", c.id),
            label: label.chars().take(42).collect(),
            text: c.text.chars().take(260).collect(),
            source: c.source.chars().take(160).collect(),
            stage: stage.as_str(),
            corr,
            weight: match stage {
                AtomStage::Blue => (0.9 + (corr as f64 * 0.15)).min(2.0),
                AtomStage::Yellow => 0.78,
                AtomStage::Quarantine => 0.65,
            },
            orbit,
            dna_hash: dna::fingerprint_of(&c.text),
            raw_text: c.text.clone(),
        });
    }

    // 3. Active frontier topics -> Yellow outer orbital harnessing atoms.
    for f in state.pending_frontier().into_iter().take(40) {
        nodes.push(Node {
            id: format!("frontier:{}", f.topic),
            label: f.topic.clone(),
            text: format!("Pending research frontier (priority {}, origin: {})", f.priority, f.origin),
            source: format!("frontier/{}", f.origin),
            stage: "frontier",
            corr: f.priority / 20,
            weight: 0.7 + (f.priority as f64 / 100.0) * 0.6,
            orbit: 0.86 + (f.priority as f64 / 100.0) * 0.16,
            dna_hash: dna::fingerprint_of(&f.topic),
            raw_text: f.topic.clone(),
        });
    }

    // Compute semantic/genetic filament edges using DNA/RNA Jaccard similarity.
    let dnas: Vec<_> = nodes.iter().map(|n| dna::Dna::of(&n.raw_text)).collect();
    let mut edges: Vec<(usize, usize, f64, &'static str)> = Vec::new();
    let max_edges = 540usize;
    for i in 0..nodes.len() {
        let mut best: Vec<(usize, f64)> = Vec::new();
        for j in (i + 1)..nodes.len() {
            let sim = dna::rna_match(&dnas[i], &dnas[j]);
            if sim >= 0.18 {
                best.push((j, sim));
            }
        }
        best.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        for (j, sim) in best.into_iter().take(3) {
            if edges.len() >= max_edges {
                break;
            }
            let kind = match (nodes[i].stage, nodes[j].stage) {
                ("blue", "blue") => "persona",
                ("frontier", _) | (_, "frontier") | ("yellow", _) | (_, "yellow") => "harness",
                _ => "rna",
            };
            edges.push((i, j, sim, kind));
        }
        if edges.len() >= max_edges {
            break;
        }
    }

    let atoms_json = nodes
        .iter()
        .map(|n| {
            format!(
                r#"{{"id":"{}","label":"{}","text":"{}","source":"{}","stage":"{}","corr":{},"weight":{:.2},"orbit":{:.3},"hash":"{}"}}"#,
                json_esc(&n.id),
                json_esc(&n.label),
                json_esc(&n.text),
                json_esc(&n.source),
                n.stage,
                n.corr,
                n.weight,
                n.orbit,
                json_esc(&n.dna_hash)
            )
        })
        .collect::<Vec<_>>()
        .join(",");

    let edges_json = edges
        .iter()
        .map(|(a, b, s, k)| format!(r#"{{"a":{a},"b":{b},"w":{s:.3},"k":"{k}"}}"#))
        .collect::<Vec<_>>()
        .join(",");

    let eng_json = Engine::ALL
        .iter()
        .filter(|e| e.is_available())
        .map(|e| {
            let st = state.engines.get(e.name()).cloned().unwrap_or_default();
            format!(
                r#"{{"name":"{}","attempts":{},"ok":{},"chunks":{},"errors":{}}}"#,
                e.name(),
                st.attempts,
                st.successes,
                st.chunks_added,
                st.errors
            )
        })
        .collect::<Vec<_>>()
        .join(",");

    format!(
        r#"{{"meta":{{"version":"{}","creator":"{}","cycles":{},"paused":{},"blue":{},"yellow":{},"quarantine":{},"rules":{},"memories":{},"chunks":{},"planets":{},"frontier":{},"promotedBlue":{},"rulesPromoted":{},"conflicts":{},"lastEngine":"{}","lastTopic":"{}","lastSummary":"{}","updated":{}}},"core":{{"power":{:.2},"stage":"{}","galaxyState":"{}"}},"atoms":[{}],"edges":[{}],"engines":[{}]}}"#,
        env!("CARGO_PKG_VERSION"),
        json_esc(&creator),
        state.cycles,
        state.paused,
        blue_count,
        yellow_count,
        quarantine_count,
        learn.rules.len(),
        mem.entries.len(),
        data.chunks.len(),
        galaxy.planet_count(),
        state.pending_frontier().len(),
        state.promoted_blue_total,
        state.rules_promoted_total,
        state.conflicts_total,
        json_esc(&state.last_engine),
        json_esc(&state.last_topic),
        json_esc(&state.last_summary),
        state.updated_unix,
        universe.power * 100.0,
        json_esc(universe.stage.as_str()),
        json_esc(galaxy.state.as_str()),
        atoms_json,
        edges_json,
        eng_json
    )
}

fn export_html(cfg: &Config, out_path: &str) -> Result<String, String> {
    let json = build_brain_json(cfg);
    // Prevent accidental </script> breakout.
    let safe_json = json.replace("</", "<\\/");
    let html = BRAIN_HTML.replace("__FIBU_BRAIN_SNAPSHOT__", &safe_json);
    fs::write(out_path, html).map_err(|e| format!("cannot write {out_path}: {e}"))?;
    Ok(format!("exported standalone brain visualizer to {out_path}"))
}

fn serve_brain(cfg: &Config, port: u16) -> Result<(), String> {
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).map_err(|e| format!("cannot bind {addr}: {e}"))?;
    println!("FibU live brain visualizer: http://{addr} (Ctrl+C to stop)");
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf).unwrap_or(0);
        if n == 0 {
            continue;
        }
        let req = String::from_utf8_lossy(&buf[..n]);
        let path = req
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .unwrap_or("/");
        let (status, ctype, body) = match path.split('?').next().unwrap_or("/") {
            "/api/brain" | "/api/status" => (
                "200 OK",
                "application/json; charset=utf-8",
                build_brain_json(cfg),
            ),
            "/" | "/index.html" => (
                "200 OK",
                "text/html; charset=utf-8",
                BRAIN_HTML.replace("__FIBU_BRAIN_SNAPSHOT__", "null"),
            ),
            _ => ("404 Not Found", "text/plain; charset=utf-8", "not found".into()),
        };
        let resp = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(resp.as_bytes());
    }
    Ok(())
}

pub fn command(cfg: &Config, args: &[String]) -> Result<(), String> {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("status");
    match sub {
        "status" => {
            println!("{}", AutoState::load(&cfg.auto_path).status());
            Ok(())
        }
        "pause" => {
            let mut s = AutoState::load(&cfg.auto_path);
            s.paused = true;
            s.save()?;
            println!("auto brain paused");
            Ok(())
        }
        "resume" => {
            let mut s = AutoState::load(&cfg.auto_path);
            s.paused = false;
            s.save()?;
            println!("auto brain resumed");
            Ok(())
        }
        "enqueue" => {
            let topic = args[1..].join(" ");
            if topic.trim().is_empty() {
                return Err("usage: fibu auto enqueue <topic...>".into());
            }
            let mut s = AutoState::load(&cfg.auto_path);
            let added = s.enqueue(&topic, 85, "user");
            s.save()?;
            println!(
                "{}",
                if added {
                    format!("enqueued high-priority frontier topic: {topic}")
                } else {
                    format!("topic already present or boosted in frontier: {topic}")
                }
            );
            Ok(())
        }
        "analyze" => {
            println!("{}", analyze_existing(cfg)?);
            Ok(())
        }
        "export" => {
            let out = args.get(1).map(|s| s.as_str()).unwrap_or("brain.html");
            println!("{}", export_html(cfg, out)?);
            Ok(())
        }
        "serve" => {
            let mut port = 8766u16;
            let mut i = 1;
            while i < args.len() {
                if args[i] == "--port" {
                    port = args
                        .get(i + 1)
                        .and_then(|v| v.parse().ok())
                        .ok_or("invalid --port")?;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            serve_brain(cfg, port)
        }
        "start" | "run" => {
            // Default to an infinite self-enriching loop (--cycles 0) with zero manual input.
            let mut cycles = 0u64;
            let mut interval_ms = 4000u64;
            let mut max_chunks: Option<usize> = None;
            let mut local_path: Option<String> = None;
            let mut export_path: Option<String> = None;
            let mut allowed: Vec<Engine> = Engine::ALL.to_vec();
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--cycles" => {
                        cycles = args
                            .get(i + 1)
                            .and_then(|v| v.parse().ok())
                            .ok_or("expected integer for --cycles")?;
                        i += 2;
                    }
                    "--interval-ms" => {
                        interval_ms = args
                            .get(i + 1)
                            .and_then(|v| v.parse().ok())
                            .ok_or("expected integer for --interval-ms")?;
                        i += 2;
                    }
                    "--max-chunks" => {
                        max_chunks = Some(
                            args.get(i + 1)
                                .and_then(|v| v.parse().ok())
                                .ok_or("expected integer for --max-chunks")?,
                        );
                        i += 2;
                    }
                    "--local" => {
                        local_path = Some(
                            args.get(i + 1)
                                .cloned()
                                .ok_or("expected path for --local")?,
                        );
                        i += 2;
                    }
                    "--export" => {
                        export_path = Some(
                            args.get(i + 1)
                                .cloned()
                                .ok_or("expected path for --export")?,
                        );
                        i += 2;
                    }
                    "--engines" => {
                        let list = args
                            .get(i + 1)
                            .ok_or("expected comma-separated engine names")?;
                        let parsed: Vec<Engine> = list
                            .split(',')
                            .filter_map(Engine::parse)
                            .collect();
                        if parsed.is_empty() {
                            return Err("no valid engines in --engines".into());
                        }
                        allowed = parsed;
                        i += 2;
                    }
                    other => {
                        return Err(format!("unknown option for auto run: {other}"));
                    }
                }
            }
            if let Some(mc) = max_chunks {
                let mut s = AutoState::load(&cfg.auto_path);
                s.max_chunks = mc.max(50);
                s.save()?;
            }
            if let Some(lp) = local_path {
                println!("{}", ingest_local_path(cfg, &lp)?);
                if let Some(ref ep) = export_path {
                    println!("{}", export_html(cfg, ep)?);
                }
                return Ok(());
            }
            // Automatically classify any pre-existing data before starting the loop.
            let existing_chunks = DataCloud::load(&cfg.data_path).chunks.len();
            let classified = AutoState::load(&cfg.auto_path).atoms.len();
            if existing_chunks > classified {
                println!("{}", analyze_existing(cfg)?);
            }
            println!(
                "auto brain started ({}; stop with Ctrl+C or `fibu auto pause`)",
                if cycles == 0 {
                    "infinite self-enriching loop".to_string()
                } else {
                    format!("{cycles} cycle(s)")
                }
            );
            let mut done = 0u64;
            loop {
                match run_one_cycle(cfg, &allowed)? {
                    Some(msg) => println!("{msg}"),
                    None => {
                        println!("auto brain is paused; exiting loop (use: fibu auto resume)");
                        break;
                    }
                }
                if let Some(ref ep) = export_path {
                    let _ = export_html(cfg, ep);
                }
                done = done.saturating_add(1);
                if cycles != 0 && done >= cycles {
                    break;
                }
                thread::sleep(Duration::from_millis(interval_ms.max(500)));
            }
            Ok(())
        }
        _ => Err(
            "usage: fibu auto start|run [--cycles N] [--interval-ms N] [--export brain.html] [--engines list] [--max-chunks N] [--local path]|status|pause|resume|enqueue <topic>|analyze|export <file.html>|serve [--port 8766]"
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_cfg(tag: &str) -> Config {
        let dir = std::env::temp_dir().join(format!("fibu-auto-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let p = |name: &str| dir.join(name).to_string_lossy().to_string();
        Config {
            model_path: None,
            memory_path: p("memory.txt"),
            self_path: p("self.txt"),
            rules_path: p("rules.txt"),
            data_path: p("data.txt"),
            galaxy_path: p("galaxy.txt"),
            harness_path: p("harness.txt"),
            void_path: p("void.txt"),
            universe_path: p("universe.txt"),
            hardware_path: p("hardware.txt"),
            errors_path: p("errors.txt"),
            life_path: p("life.txt"),
            auto_path: p("auto.txt"),
            forge_path: p("forge"),
        }
    }

    #[test]
    fn extracts_definitions_and_topics() {
        let def = extract_definition("Quantum mechanics is a fundamental theory in physics describing nature at atomic scales.");
        assert!(def.is_some());
        let (trig, resp) = def.unwrap();
        assert_eq!(trig, "what is quantum mechanics");
        assert!(resp.contains("fundamental theory"));

        let topics = extract_topics("In modern physics, General Relativity and Quantum Optics explain gravity and photons.", 5);
        assert!(topics.iter().any(|t| t == "General Relativity"));
        assert!(topics.iter().any(|t| t == "Quantum Optics"));
    }

    #[test]
    fn corroboration_promotes_yellow_atom_to_blue_and_learns_rule() {
        let cfg = temp_cfg("promote");
        let mut state = AutoState::load(&cfg.auto_path);
        let mut data = DataCloud::load(&cfg.data_path);
        let mut learn = RuleEngine::load(&cfg.rules_path);
        let mut galaxy = Galaxy::load(&cfg.galaxy_path);

        let t1 = "Photon is a fundamental particle of electromagnetic radiation in physics.";
        let t2 = "Photon is an elementary particle carrying electromagnetic radiation energy.";
        let AddOutcome::Added(id1) = data.add_checked(t1, "https://en.wikipedia.org/wiki/Photon") else {
            panic!("expected added");
        };
        analyze_and_promote(&mut state, &mut data, &mut learn, &mut galaxy, id1, t1, "en.wikipedia.org", "Photon", 1);
        assert_eq!(state.atoms[&id1].stage, AtomStage::Yellow);

        let AddOutcome::Added(id2) = data.add_checked(t2, "https://arxiv.org/abs/1234") else {
            panic!("expected added");
        };
        analyze_and_promote(&mut state, &mut data, &mut learn, &mut galaxy, id2, t2, "arxiv.org", "Photon", 2);
        assert_eq!(state.atoms[&id1].stage, AtomStage::Blue);
        assert_eq!(state.atoms[&id2].stage, AtomStage::Blue);
        assert!(learn.rules.iter().any(|r| r.trigger == "what is photon"));
    }

    #[test]
    fn detects_negation_contradictions_and_exports_brain_html() {
        let cfg = temp_cfg("export");
        assert!(detect_conflict(
            "Water is not a polar solvent molecule in chemistry.",
            "Water is a polar solvent molecule in chemistry."
        )
        .is_some());

        let mut s = AutoState::load(&cfg.auto_path);
        s.enqueue("gravitational waves", 90, "user");
        s.save().unwrap();
        let json = build_brain_json(&cfg);
        assert!(json.contains("gravitational waves"));
        assert!(json.contains("\"atoms\":"));

        let out = Path::new(&cfg.auto_path).parent().unwrap().join("brain.html");
        export_html(&cfg, out.to_str().unwrap()).unwrap();
        let html = fs::read_to_string(&out).unwrap();
        assert!(!html.contains("__FIBU_BRAIN_SNAPSHOT__"));
        assert!(html.contains("gravitational waves"));
    }

    #[test]
    fn local_ingest_runs_end_to_end() {
        let cfg = temp_cfg("local");
        let dir = Path::new(&cfg.auto_path).parent().unwrap();
        let doc = dir.join("sample.md");
        fs::write(&doc, "Supernova is a powerful stellar explosion that emits intense radiation across space and enriches galaxies with heavy elements.").unwrap();
        let msg = ingest_local_path(&cfg, doc.to_str().unwrap()).unwrap();
        assert!(msg.contains("1 added"));
        let status = AutoState::load(&cfg.auto_path).status();
        assert!(status.contains("yellow harnessing: 1"));
    }

    #[test]
    fn selects_multiple_independent_engines_per_cycle() {
        let cfg = temp_cfg("engines");
        let state = AutoState::load(&cfg.auto_path);
        let picked = choose_engines(&state, "quantum mechanics", &Engine::ALL, 100);
        assert!(picked.len() >= 2, "expected multi-engine cross-verification, got {:?}", picked);
        assert!(picked.contains(&Engine::WikipediaEn));
        assert!(picked.contains(&Engine::Wikidata));
        let bn_picked = choose_engines(&state, "বিজ্ঞান", &Engine::ALL, 100);
        assert!(bn_picked.contains(&Engine::WikipediaBn));
    }
}
