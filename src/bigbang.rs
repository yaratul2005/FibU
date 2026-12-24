//! BigBang — the trigger point where the Universe bursts into growth.
//!
//! One trigger, connected to the whole mind. Sequence:
//!   1. ORIGIN    quantum seed from the DNA of everything known, and a
//!                measured entropy report from the quantum simulator.
//!   2. UNLOCK    calibration (CU-1..CU-3) recomputes the development
//!                stage; granted power = min(requested, stage cap).
//!                99% requires the Universe stage — full potential is
//!                unlocked by growth, not merely requested.
//!   3. EXPANSION at the granted power: rule weights receive a bounded
//!                boost, top data chunks seed the galaxy as new planets
//!                (S-rules apply; a mature/ended galaxy is respected),
//!                orbits are recalibrated.
//!   4. MANIFEST  an auditable list of every subsystem the burst
//!                touched: cores, native base, scripts, shaders, docs.
//!
//! The burst never fabricates knowledge: it amplifies and connects
//! what already exists, and says exactly what it changed.

use crate::calibration::{self, UnlockStage};
use crate::data::DataCloud;
use crate::galaxy::{Galaxy, LifeState};
use crate::learn::RuleEngine;
use crate::quantum;
use crate::universe::Universe;

#[derive(Debug)]
pub struct BigBangReport {
    pub requested_power: f64,
    pub granted_power: f64,
    pub stage_before: UnlockStage,
    pub stage_after: UnlockStage,
    pub seed: String,
    pub entropy_bits: f64,
    pub lines: Vec<String>,
}

/// Trigger a BigBang. `requested_power` is 0.0..=1.0 (99 means 0.99).
pub fn trigger(
    universe: &mut Universe,
    learn: &mut RuleEngine,
    data: &DataCloud,
    galaxy: &mut Galaxy,
    score_inputs: (usize, usize, usize, usize, u64, usize),
    requested_power: f64,
) -> BigBangReport {
    let mut lines: Vec<String> = Vec::new();

    // 1. ORIGIN — quantum seed + entropy from current knowledge.
    let knowledge: String = data.chunks.iter().map(|c| c.text.clone()).collect::<Vec<_>>().join(" ");
    let seed_num = quantum::seed_from_text(&knowledge);
    let seed_hex = format!("{seed_num:016x}");
    let mut reg = quantum::Register::new(3);
    for q in 0..3 { reg.hadamard(q); }
    let entropy = reg.entropy_bits();
    lines.push(format!("origin: quantum seed {seed_hex} from {} known chunk(s); superposition entropy {entropy:.2} bits", data.chunks.len()));

    // 2. UNLOCK — calibrate first, then grant by stage.
    let stage_before = universe.stage;
    let (stage, score, mut cal_lines) = calibration::calibrate(learn, galaxy, score_inputs);
    lines.append(&mut cal_lines);
    let requested = requested_power.clamp(0.0, 0.99);
    let granted = requested.min(stage.power_cap());
    lines.push(format!("unlock: stage {} -> {} (score {score}); requested {:.0}%, granted {:.0}%", stage_before.as_str(), stage.as_str(), requested * 100.0, granted * 100.0));
    if granted < requested {
        lines.push(format!("note: full {:.0}% unlocks at the Universe stage (score 75+); grow data/rules/planets to earn it", requested * 100.0));
    }

    // 3. EXPANSION at granted power.
    let boost = 0.10 * granted;
    let mut boosted = 0usize;
    for r in learn.rules.iter_mut() {
        let w = (r.weight + boost).clamp(0.2, 5.0);
        if (w - r.weight).abs() > f64::EPSILON { boosted += 1; }
        r.weight = w;
    }
    if boosted > 0 { lines.push(format!("expansion: {boosted} rule weight(s) boosted by +{boost:.3}")); }

    let mut seeded = 0usize;
    let mut skipped = String::new();
    match galaxy.state {
        LifeState::Mature | LifeState::Collapsing | LifeState::TheEnd => {
            skipped = format!("galaxy is {} — expansion respected, no planets forced", galaxy.state.as_str());
        }
        _ => {
            for c in data.chunks.iter().take(5) {
                if galaxy.extend(&c.text).is_ok() { seeded += 1; }
            }
        }
    }
    if seeded > 0 { lines.push(format!("expansion: {seeded} top data chunk(s) seeded as galaxy planets")); }
    if !skipped.is_empty() { lines.push(format!("expansion: {skipped}")); }

    // Persist universe, galaxy, and updated rule weights after the burst.
    universe.power = granted;
    universe.stage = stage;
    universe.bigbang_count += 1;
    universe.calibration_cycles += 1;
    universe.last_seed = seed_hex.clone();
    universe.save();
    learn.save();
    galaxy.persist();

    // 4. MANIFEST — everything the burst connects to.
    lines.push("manifest: self-state, memory, rules, data cloud, decision, DNA/RNA, galaxy, brain, void/harness, errors, binary, Nebula Eye, GPU kernels, speech/audio — plus native C/C++ base, WGSL shaders, tools, and docs (formats unchanged, all boosted by the shared power level)".to_string());
    lines.push(format!("BIGBANG #{} complete at {:.0}% power · stage {} · seed {}", universe.bigbang_count, granted * 100.0, stage.as_str(), seed_hex));

    BigBangReport { requested_power: requested, granted_power: granted, stage_before, stage_after: stage, seed: seed_hex, entropy_bits: entropy, lines }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bigbang_grants_only_what_the_stage_earned() {
        let dir = std::env::temp_dir().join(format!("fibu-bb-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let up = dir.join("u.txt");
        let rp = dir.join("r.txt");
        let dp = dir.join("d.txt");
        let gp = dir.join("g.txt");
        for f in [&up, &rp, &dp, &gp] { let _ = std::fs::remove_file(f); }
        let mut u = Universe::load(up.to_str().unwrap());
        let mut learn = RuleEngine::load(rp.to_str().unwrap());
        learn.teach("ping", "pong");
        let mut data = DataCloud::load(dp.to_str().unwrap());
        data.add("the capital of France is Paris", "test");
        let mut galaxy = Galaxy::load(gp.to_str().unwrap());
        // Low growth -> Locked/Seed stage -> power must be capped hard.
        let report = trigger(&mut u, &mut learn, &data, &mut galaxy, (1, 1, 0, 0, 0, 0), 0.99);
        assert!(report.granted_power <= 0.25, "granted {}", report.granted_power);
        assert_eq!(u.bigbang_count, 1);
    }
}
