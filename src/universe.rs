//! Universe — the standalone coordinator module of FibU's mind.
//!
//! The Universe is the largest frame FibU has: it connects to every
//! existing core (self-state, memory, rules, data, decisions, DNA/RNA,
//! galaxy, brain, void, harness, errors, binary, Nebula Eye, GPU,
//! speech) through one state and one trigger — the BigBang.
//!
//! It owns: the current power level (0.00-0.99), the self-development
//! unlock stage, calibration cycle counts, and BigBang history. It does
//! not replace any core; it calibrates, unlocks, and bursts across them.

use std::fs;
use std::path::Path;

use crate::calibration::UnlockStage;

#[derive(Debug, Clone)]
pub struct Universe {
    pub power: f64,
    pub stage: UnlockStage,
    pub bigbang_count: u64,
    pub calibration_cycles: u64,
    pub last_seed: String,
    path: String,
}

impl Universe {
    pub fn load(path: &str) -> Self {
        let mut u = Self { power: 0.0, stage: UnlockStage::Locked, bigbang_count: 0, calibration_cycles: 0, last_seed: "-".to_string(), path: path.to_string() };
        if Path::new(path).exists() {
            for line in fs::read_to_string(path).unwrap_or_default().lines() {
                let mut parts = line.splitn(2, '=');
                if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                    match k {
                        "power" => u.power = v.parse().unwrap_or(0.0),
                        "stage" => u.stage = UnlockStage::parse(v),
                        "bigbang_count" => u.bigbang_count = v.parse().unwrap_or(0),
                        "calibration_cycles" => u.calibration_cycles = v.parse().unwrap_or(0),
                        "last_seed" => u.last_seed = v.to_string(),
                        _ => {}
                    }
                }
            }
        }
        u
    }

    pub fn save(&self) {
        let body = format!("power={:.4}\nstage={}\nbigbang_count={}\ncalibration_cycles={}\nlast_seed={}\n", self.power, self.stage.as_str(), self.bigbang_count, self.calibration_cycles, self.last_seed);
        let _ = fs::write(&self.path, body);
    }

    pub fn status(&self) -> String {
        format!("universe: power {:.0}% · unlock stage {} (cap {:.0}%) · {} bigbang(s) · {} calibration cycle(s) · last quantum seed {}", self.power * 100.0, self.stage.as_str(), self.stage.power_cap() * 100.0, self.bigbang_count, self.calibration_cycles, self.last_seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn universe_state_survives_reload() {
        let p = std::env::temp_dir().join(format!("fibu-universe-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let path = p.to_str().unwrap().to_string();
        {
            let mut u = Universe::load(&path);
            u.power = 0.99;
            u.stage = UnlockStage::Universe;
            u.bigbang_count = 3;
            u.save();
        }
        let u = Universe::load(&path);
        assert_eq!(u.power, 0.99);
        assert_eq!(u.bigbang_count, 3);
        assert_eq!(u.stage, UnlockStage::Universe);
    }
}
