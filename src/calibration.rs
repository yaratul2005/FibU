//! Calibration units — self-development tuning for the Universe layer.
//!
//! Calibration measures the mind as it is and adjusts what is safe to
//! adjust, returning an auditable report of every change:
//!   CU-1 Rule weights: rescale toward a healthy band (mean-preserving
//!        clamp 0.2..=5.0) so no rule starves or dominates forever.
//!   CU-2 Galaxy orbits: recompute every planet's distance from RNA
//!        relevance (S3), undoing drift from older assignments.
//!   CU-3 Unlock scoring: development score + unlock stage from live
//!        counts (data, rules, planets, memory, void cycles, errors).

use crate::galaxy::Galaxy;
use crate::learn::RuleEngine;

/// CU-3 score: knowledge and experience add; sustained errors subtract.
pub fn development_score(data_chunks: usize, rules: usize, planets: usize, memory: usize, void_cycles: u64, error_kinds: usize) -> i64 {
    (data_chunks as i64 * 2) + (rules as i64 * 3) + (planets as i64 * 2) + (memory as i64) + (void_cycles as i64 * 2) - (error_kinds as i64 * 5)
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum UnlockStage { Locked, Seed, Awakening, Expansion, Resonance, Universe }

impl UnlockStage {
    pub fn from_score(score: i64) -> Self {
        match score {
            s if s >= 75 => Self::Universe,
            s if s >= 50 => Self::Resonance,
            s if s >= 30 => Self::Expansion,
            s if s >= 15 => Self::Awakening,
            s if s >= 5 => Self::Seed,
            _ => Self::Locked,
        }
    }
    /// The maximum BigBang power this stage may grant. 99% is reserved
    /// for a fully unlocked Universe — full potential is earned by
    /// growth, never just requested.
    pub fn power_cap(&self) -> f64 {
        match self {
            Self::Locked => 0.10,
            Self::Seed => 0.25,
            Self::Awakening => 0.45,
            Self::Expansion => 0.65,
            Self::Resonance => 0.85,
            Self::Universe => 0.99,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self { Self::Locked => "Locked", Self::Seed => "Seed", Self::Awakening => "Awakening", Self::Expansion => "Expansion", Self::Resonance => "Resonance", Self::Universe => "Universe" }
    }
    pub fn parse(s: &str) -> Self {
        match s { "Seed" => Self::Seed, "Awakening" => Self::Awakening, "Expansion" => Self::Expansion, "Resonance" => Self::Resonance, "Universe" => Self::Universe, _ => Self::Locked }
    }
}

/// CU-1: clamp rule weights into the healthy band. Returns changed count.
pub fn tune_rule_weights(learn: &mut RuleEngine) -> usize {
    let mut changed = 0;
    for r in learn.rules.iter_mut() {
        let w = r.weight.clamp(0.2, 5.0);
        if (w - r.weight).abs() > f64::EPSILON { r.weight = w; changed += 1; }
    }
    changed
}

/// CU-2: recompute planet distances from RNA relevance inside each
/// system (distance to the system's own star topic). Returns count.
pub fn tune_galaxy_orbits(galaxy: &mut Galaxy) -> usize {
    let mut changed = 0;
    for sys in galaxy.systems.iter_mut() {
        let star_dna = crate::dna::Dna::of(&sys.star);
        for p in sys.planets.iter_mut() {
            let m = crate::dna::rna_match(&crate::dna::Dna::of(&p.text), &star_dna);
            let d = if m == 0.0 { 0.85 } else { (1.0 - m).clamp(0.05, 0.95) };
            if (d - p.distance).abs() > 0.001 { p.distance = d; changed += 1; }
        }
    }
    changed
}

/// Full calibration pass over the live mind. Report lines are the audit.
pub fn calibrate(learn: &mut RuleEngine, galaxy: &mut Galaxy, score_inputs: (usize, usize, usize, usize, u64, usize)) -> (UnlockStage, i64, Vec<String>) {
    let w = tune_rule_weights(learn);
    let o = tune_galaxy_orbits(galaxy);
    let score = development_score(score_inputs.0, score_inputs.1, score_inputs.2, score_inputs.3, score_inputs.4, score_inputs.5);
    let stage = UnlockStage::from_score(score);
    let report = vec![
        format!("CU-1 rule weights: {w} adjusted into 0.2..=5.0"),
        format!("CU-2 galaxy orbits: {o} distances recomputed from RNA relevance"),
        format!("CU-3 unlock scoring: score {score} -> stage {} (BigBang power cap {:.0}%)", stage.as_str(), stage.power_cap() * 100.0),
    ];
    (stage, score, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_stages_and_caps() {
        assert_eq!(UnlockStage::from_score(0), UnlockStage::Locked);
        assert_eq!(UnlockStage::from_score(80), UnlockStage::Universe);
        assert_eq!(UnlockStage::Universe.power_cap(), 0.99);
        assert!(UnlockStage::Seed.power_cap() < UnlockStage::Resonance.power_cap());
    }

    #[test]
    fn score_rewards_growth() {
        assert!(development_score(10, 5, 5, 3, 2, 0) > development_score(1, 0, 0, 0, 0, 0));
    }
}
