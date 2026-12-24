//! Compact neural-logic coordinator for FibU.
//!
//! This is an inspectable classical runtime. Its recurrent matrix, context
//! router, possibility estimates and deterministic quantum simulator are
//! scaffolding for measurable behavior, not a biological or quantum brain.
use crate::{
    config::Config, data::DataCloud, decision, errors::ErrorLog, learn::RuleEngine, memory::Memory,
    quantum,
};
use std::{
    collections::VecDeque,
    env, fs,
    io::{self, Write},
    path::PathBuf,
    thread,
    time::Duration,
};

const N: usize = 8;
const WINDOW: usize = 32;
const NAMES: [&str; N] = [
    "sense", "context", "memory", "possible", "quantum", "reason", "self-fix", "error",
];
const MATRIX: [[f64; N]; N] = [
    [0.10, 0.40, 0.18, 0.10, 0.08, 0.35, 0.02, 0.05],
    [0.18, 0.12, 0.40, 0.38, 0.08, 0.36, 0.08, 0.12],
    [0.06, 0.22, 0.10, 0.12, 0.05, 0.40, 0.18, 0.08],
    [0.08, 0.28, 0.18, 0.14, 0.48, 0.25, 0.05, 0.12],
    [0.04, 0.12, 0.12, 0.36, 0.10, 0.28, 0.02, 0.08],
    [0.10, 0.24, 0.32, 0.26, 0.08, 0.12, 0.20, 0.25],
    [0.02, 0.08, 0.04, 0.10, 0.02, 0.18, 0.10, 0.30],
    [0.04, 0.15, 0.03, 0.20, 0.04, 0.32, 0.42, 0.08],
];

#[derive(Debug, Clone, Copy, Default)]
struct QuantumUnit {
    sample: usize,
    entropy: f64,
}
impl QuantumUnit {
    fn measure(seed: u64) -> Self {
        let mut register = quantum::Register::new(2);
        register.hadamard(0);
        register.cnot(0, 1);
        let sample = register
            .measure(1, seed)
            .first()
            .map(|(basis, _)| *basis)
            .unwrap_or(0);
        Self {
            sample,
            entropy: register.entropy_bits(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Context {
    Rest,
    Recall,
    Learn,
    Explore,
    Repair,
    Reason,
}
impl Context {
    fn detect(text: &str) -> Self {
        let s = text.to_lowercase();
        if s.trim().is_empty() {
            Self::Rest
        } else if s.contains("repair") || s.contains("fix ") || s.contains("error") {
            Self::Repair
        } else if s.contains("remember") || s.contains("memory") || s.contains("recall") {
            Self::Recall
        } else if s.contains("learn") || s.contains("teach") || s.contains("understand") {
            Self::Learn
        } else if s.contains("explore") || s.contains("imagine") || s.contains("possibility") {
            Self::Explore
        } else {
            Self::Reason
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Recall => "recall",
            Self::Learn => "learn",
            Self::Explore => "explore",
            Self::Repair => "repair",
            Self::Reason => "reason",
        }
    }
    fn node(self) -> usize {
        match self {
            Self::Rest => 0,
            Self::Recall => 2,
            Self::Learn => 5,
            Self::Explore => 3,
            Self::Repair => 6,
            Self::Reason => 5,
        }
    }
}

#[derive(Clone)]
struct State {
    ticks: u64,
    phase: f64,
    wave: f64,
    uncertainty: f64,
    activations: [f64; N],
    recent: VecDeque<u64>,
    repairs: u64,
    errors: u64,
    quantum: QuantumUnit,
    last_context: String,
    last_choice: String,
}
impl Default for State {
    fn default() -> Self {
        Self {
            ticks: 0,
            phase: 0.0,
            wave: 0.0,
            uncertainty: 0.5,
            activations: [0.0; N],
            recent: VecDeque::with_capacity(WINDOW),
            repairs: 0,
            errors: 0,
            quantum: QuantumUnit::default(),
            last_context: "rest".into(),
            last_choice: "none".into(),
        }
    }
}
fn path() -> PathBuf {
    env::var_os("FIBU_NEURO")
        .map(PathBuf::from)
        .unwrap_or_else(|| "fibu-neuro.tsv".into())
}
fn number<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "invalid neural state".into())
}
impl State {
    fn load() -> Result<Self, String> {
        let body = match fs::read_to_string(path()) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let fields: Vec<_> = body.trim().split('|').collect();
        if fields.len() != 12 || fields[0] != "NF1" {
            return Err("invalid neural state header".into());
        }
        let acts: Vec<f64> = fields[4].split(',').map(number).collect::<Result<_, _>>()?;
        if acts.len() != N {
            return Err("invalid neural activation matrix".into());
        }
        let mut activations = [0.0; N];
        activations.copy_from_slice(&acts);
        let recent: VecDeque<u64> = if fields[5].is_empty() {
            VecDeque::new()
        } else {
            fields[5].split(',').map(number).collect::<Result<_, _>>()?
        };
        if recent.len() > WINDOW {
            return Err("neural memory window exceeds limit".into());
        }
        if fields[8].len() > 32 || fields[9].len() > 160 {
            return Err("neural context or choice exceeds limit".into());
        }
        Ok(Self {
            ticks: number(fields[1])?,
            phase: number(fields[2])?,
            wave: number(fields[3])?,
            uncertainty: number(fields[6])?,
            activations,
            recent,
            repairs: number(fields[7].split(',').next().unwrap_or(""))?,
            errors: fields[7]
                .split(',')
                .nth(1)
                .ok_or("invalid neural counters")?
                .parse()
                .map_err(|_| "invalid neural counters")?,
            last_context: fields[8].to_string(),
            last_choice: fields[9].to_string(),
            quantum: QuantumUnit {
                sample: number(fields[10])?,
                entropy: number(fields[11])?,
            },
        })
    }
    fn save(&self) -> Result<(), String> {
        let state = self
            .activations
            .iter()
            .map(|v| format!("{v:.8}"))
            .collect::<Vec<_>>()
            .join(",");
        let recent = self
            .recent
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let body = format!(
            "NF1|{}|{:.8}|{:.8}|{}|{}|{:.8}|{},{}|{}|{}|{}|{:.8}\n",
            self.ticks,
            self.phase,
            self.wave,
            state,
            recent,
            self.uncertainty,
            self.repairs,
            self.errors,
            self.last_context,
            self.last_choice,
            self.quantum.sample,
            self.quantum.entropy
        );
        let file = path();
        let mut temporary = file.as_os_str().to_os_string();
        temporary.push(format!(".{}.tmp", std::process::id()));
        let temporary = PathBuf::from(temporary);
        fs::write(&temporary, body)
            .and_then(|_| fs::rename(&temporary, &file))
            .map_err(|e| e.to_string())
    }
    fn fix(&mut self) -> Vec<&'static str> {
        let mut notes = Vec::new();
        for value in &mut self.activations {
            if !value.is_finite() || !(0.0..=1.0).contains(value) {
                *value = if value.is_finite() {
                    value.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                notes.push("clamped invalid neuron activation");
            }
        }
        if !self.phase.is_finite() {
            self.phase = 0.0;
            notes.push("reset invalid wave phase");
        } else {
            self.phase = self.phase.rem_euclid(std::f64::consts::TAU);
        }
        if !self.wave.is_finite() || !(0.0..=1.0).contains(&self.wave) {
            self.wave = if self.wave.is_finite() {
                self.wave.clamp(0.0, 1.0)
            } else {
                0.0
            };
            notes.push("reset invalid intelligence wave");
        }
        if !self.uncertainty.is_finite() {
            self.uncertainty = 0.5;
            notes.push("reset invalid possibility estimate");
        } else {
            self.uncertainty = self.uncertainty.clamp(0.0, 1.0);
        }
        if self.quantum.sample >= 4 {
            self.quantum.sample = 0;
            notes.push("reset invalid quantum sample");
        }
        if !self.quantum.entropy.is_finite() || !(0.0..=2.0).contains(&self.quantum.entropy) {
            self.quantum.entropy = 1.0;
            notes.push("reset invalid quantum entropy");
        }
        while self.recent.len() > WINDOW {
            self.recent.pop_front();
            notes.push("trimmed short-term memory");
        }
        if !notes.is_empty() {
            self.repairs = self.repairs.saturating_add(1);
        }
        notes
    }
    fn tick(
        &mut self,
        text: &str,
        context: Context,
        choice: &str,
        uncertainty: f64,
    ) -> Vec<&'static str> {
        let repairs = self.fix();
        let mut signal = [0.0; N];
        signal[0] = if text.trim().is_empty() { 0.05 } else { 0.85 };
        signal[context.node()] = 0.75;
        signal[3] = uncertainty.clamp(0.0, 1.0);
        self.quantum = QuantumUnit::measure(quantum::seed_from_text(&format!(
            "{}:{}:{}",
            text, self.ticks, choice
        )));
        signal[4] = self.quantum.entropy / 2.0;
        signal[5] = if choice == "Rest" { 0.1 } else { 0.55 };
        signal[7] = if uncertainty > 0.65 || self.errors > 0 {
            1.0
        } else {
            0.0
        };
        signal[6] = if repairs.is_empty() { 0.0 } else { 1.0 };
        let previous = self.activations;
        for target in 0..N {
            let input = (0..N)
                .map(|source| previous[source] * MATRIX[source][target])
                .sum::<f64>();
            let x = -0.7 + input + signal[target] * 1.35;
            let next = 1.0 / (1.0 + (-x).exp());
            self.activations[target] = (0.65 * previous[target] + 0.35 * next).clamp(0.0, 1.0);
        }
        self.phase = (self.phase + 0.61803398875).rem_euclid(std::f64::consts::TAU);
        self.wave =
            (self.activations[5] * 0.65 + self.activations[2] * 0.35) * self.phase.sin().abs();
        self.uncertainty = uncertainty.clamp(0.0, 1.0);
        self.ticks = self.ticks.saturating_add(1);
        self.last_context = context.label().into();
        self.last_choice = choice.into();
        if !text.trim().is_empty() {
            let fingerprint = quantum::seed_from_text(&text.to_lowercase());
            if !self.recent.contains(&fingerprint) {
                if self.recent.len() == WINDOW {
                    self.recent.pop_front();
                }
                self.recent.push_back(fingerprint);
            }
        }
        repairs
    }
    fn pattern(&self) -> String {
        self.activations
            .iter()
            .map(|v| if *v >= 0.5 { '1' } else { '0' })
            .collect()
    }
    fn report(&self) -> String {
        let mut lines = vec![
            format!("neuro-core · ticks {} · context {} · binary brain pattern {}", self.ticks, self.last_context, self.pattern()),
            format!("matrix {}x{} · recent-memory {}/{} unique prompt fingerprints · intelligence wave {:.3} · possibility uncertainty {:.3}", N, N, self.recent.len(), WINDOW, self.wave, self.uncertainty),
            format!("self-fixer repaired {} time(s) · self-error awareness saw {} event(s) · FODM last choice: {}", self.repairs, self.errors, self.last_choice),
        ];
        lines.extend((0..N).map(|i| {
            format!(
                "  {:<9} {} {:.3}",
                NAMES[i],
                if self.activations[i] >= 0.5 { "1" } else { "0" },
                self.activations[i]
            )
        }));
        lines.push(format!(
            "quantum units: simulated 2-qubit sample |{:02b}> · entropy {:.3} bits · classical state-vector",
            self.quantum.sample, self.quantum.entropy
        ));
        lines.join("\n")
    }
}

#[derive(Clone, Copy)]
struct PossibilityUnit {
    route: &'static str,
    score: f64,
}

fn choose(prompt: &str, cfg: &Config) -> (String, f64) {
    let data = DataCloud::load(&cfg.data_path);
    let rules = RuleEngine::load(&cfg.rules_path);
    let memory = Memory::load(&cfg.memory_path);
    let rule = rules.find(prompt).cloned();
    let hits = data.search(prompt, 3);
    let memory_intent = prompt.to_lowercase().contains("remember");
    let decision = decision::decide(prompt, rule.as_ref(), &hits, memory_intent);
    let label = format!("{:?}", decision.action);
    let uncertainty = (1.0 - decision.score).clamp(0.0, 1.0);
    let memory_hint = if memory.entries.is_empty() {
        "memory empty".to_string()
    } else {
        format!("{} memory fact(s) available", memory.entries.len())
    };
    let mut possibilities = vec![PossibilityUnit {
        route: "Bootstrap",
        score: 0.30,
    }];
    if let Some(rule) = &rule {
        possibilities.push(PossibilityUnit {
            route: "Rule",
            score: (0.55 + 0.09 * rule.weight).min(0.99),
        });
    }
    if let Some((_, overlap)) = hits.first() {
        possibilities.push(PossibilityUnit {
            route: "Data",
            score: (0.35 + 0.15 * (*overlap as f64)).min(0.90),
        });
    }
    if memory_intent {
        possibilities.push(PossibilityUnit {
            route: "Memory",
            score: 0.95,
        });
    }
    let plausible = possibilities
        .iter()
        .filter(|unit| unit.score + 0.20 >= decision.score)
        .map(|unit| format!("{} {:.2}", unit.route, unit.score))
        .collect::<Vec<_>>()
        .join(", ");
    (
        format!(
            "FODM choice {label} · confidence {:.2} · assumptions [{plausible}] · {memory_hint}",
            decision.score,
        ),
        uncertainty,
    )
}
fn advance(text: &str, choice: &str, uncertainty: f64, errors: &ErrorLog) -> Result<State, String> {
    let mut state = match State::load() {
        Ok(s) => s,
        Err(error) => {
            errors.record("neuro-load", &error);
            let mut repaired = State::default();
            repaired.errors = 1;
            repaired.repairs = 1;
            repaired
        }
    };
    state.errors = error_count(&errors.list());
    let context = Context::detect(text);
    let repairs = state.tick(text, context, choice, uncertainty);
    if !repairs.is_empty() {
        errors.record("neuro-repair", &repairs.join(", "));
    }
    state.errors = error_count(&errors.list());
    state.save()?;
    Ok(state)
}

fn fresh_or_repaired(errors: &ErrorLog) -> State {
    let mut state = match State::load() {
        Ok(state) => state,
        Err(error) => {
            errors.record("neuro-load", &error);
            let mut state = State::default();
            state.repairs = 1;
            state.errors = 1;
            state
        }
    };
    let notes = state.fix();
    if !notes.is_empty() {
        errors.record("neuro-repair", &notes.join(", "));
    }
    state.errors = error_count(&errors.list());
    state
}

fn error_count(log: &str) -> u64 {
    log.lines()
        .filter_map(|line| {
            line.split_whitespace()
                .find_map(|field| field.strip_prefix('x')?.parse::<u64>().ok())
        })
        .sum()
}

pub fn observe(cfg: &Config, prompt: &str, choice: &str, uncertainty: f64) {
    let errors = ErrorLog::new(&cfg.errors_path);
    if let Err(error) = advance(prompt, choice, uncertainty, &errors) {
        errors.record("neuro-save", &error);
    }
}

pub fn command(cfg: &Config, args: &[String]) -> Result<(), String> {
    let action = args.first().map(String::as_str).unwrap_or("status");
    match action {
        "status" => {
            let state = fresh_or_repaired(&ErrorLog::new(&cfg.errors_path));
            state.save()?;
            println!("{}", state.report());
        }
        "think" => {
            let prompt = args[1..].join(" ");
            if prompt.trim().is_empty() {
                return Err("usage: fibu neuro think <prompt...>".into());
            }
            let context = Context::detect(&prompt);
            let (choice, uncertainty) = choose(&prompt, cfg);
            let state = advance(
                &prompt,
                &choice,
                uncertainty,
                &ErrorLog::new(&cfg.errors_path),
            )?;
            println!(
                "{}\n{}\n  context router: {}",
                state.report(),
                choice,
                context.label()
            );
            println!("  possibilities: existing rule, local memory, BM25 data, or bootstrap. The FODM score reports a recommendation and does not run tools.");
        }
        "run" => {
            let ticks = args
                .iter()
                .position(|v| v == "--ticks")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let interval = args
                .iter()
                .position(|v| v == "--interval-ms")
                .and_then(|i| args.get(i + 1))
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(1000)
                .clamp(100, 60_000);
            println!("live cortex frame · simulated quantum units · Ctrl+C stops · ticks={} (0 means continuous)", if ticks == 0 { "continuous".into() } else { ticks.to_string() });
            let errors = ErrorLog::new(&cfg.errors_path);
            let mut n = 0u64;
            loop {
                let state = advance("", "Rest", 0.5, &errors)?;
                println!("\r[{}] context {:<7} matrix {} wave {:.3} uncertainty {:.3} repair {} errors {}",
                    state.ticks, state.last_context, state.pattern(), state.wave, state.uncertainty, state.repairs, state.errors);
                io::stdout().flush().map_err(|e| e.to_string())?;
                n += 1;
                if ticks != 0 && n >= ticks {
                    break;
                }
                thread::sleep(Duration::from_millis(interval));
            }
            println!();
        }
        "reset" => {
            State::default().save()?;
            println!("neural state reset to a clean matrix");
        }
        _ => return Err(
            "usage: fibu neuro status|think <prompt...>|run [--ticks N] [--interval-ms N]|reset"
                .into(),
        ),
    }
    Ok(())
}
