//! Quantum process — a simulated quantum-inspired processor.
//!
//! HONEST SCOPE: this is a deterministic classical simulation of qubit
//! mathematics (state vectors, Hadamard superposition, CNOT, measurement
//! sampling). It is NOT quantum hardware and claims no quantum speedup.
//! Its job inside FibU is real: seed generation, entropy measurement,
//! and probabilistic "super functions" (superposition sampling and
//! quantum-anneal-style candidate selection) for the Universe layer.

/// SplitMix64 deterministic RNG (stable across machines and languages).
#[derive(Debug, Clone)]
pub struct Rng { state: u64 }

impl Rng {
    pub fn new(seed: u64) -> Self { Self { state: seed ^ 0x9e3779b97f4a7c15 } }
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    /// Uniform value in 0.0..1.0.
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Seed from arbitrary text via the DNA fingerprint family (FNV-1a).
pub fn seed_from_text(text: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

/// A small state-vector register: 2^n complex amplitudes stored as
/// (real, imag) pairs. Supports Hadamard on one qubit and CNOT.
#[derive(Debug, Clone)]
pub struct Register {
    pub qubits: usize,
    pub amps: Vec<(f64, f64)>,
}

impl Register {
    pub fn new(qubits: usize) -> Self {
        let mut amps = vec![(0.0, 0.0); 1 << qubits];
        amps[0] = (1.0, 0.0); // |00..0>
        Self { qubits, amps }
    }

    pub fn hadamard(&mut self, target: usize) {
        let step = 1 << (target + 1);
        let half = 1 << target;
        let s = std::f64::consts::FRAC_1_SQRT_2;
        for base in (0..self.amps.len()).step_by(step) {
            for i in 0..half {
                let (a, b) = (self.amps[base + i], self.amps[base + i + half]);
                self.amps[base + i] = ((a.0 + b.0) * s, (a.1 + b.1) * s);
                self.amps[base + i + half] = ((a.0 - b.0) * s, (a.1 - b.1) * s);
            }
        }
    }

    /// CNOT with `control` and `target` qubit indexes (0 = lowest bit).
    pub fn cnot(&mut self, control: usize, target: usize) {
        for i in 0..self.amps.len() {
            if (i >> control) & 1 == 1 && (i >> target) & 1 == 0 {
                let j = i | (1 << target);
                self.amps.swap(i, j);
            }
        }
    }

    pub fn probabilities(&self) -> Vec<f64> {
        self.amps.iter().map(|(r, i)| r * r + i * i).collect()
    }

    /// Shannon entropy (bits) of the measurement distribution.
    pub fn entropy_bits(&self) -> f64 {
        self.probabilities().iter().filter(|p| **p > 0.0).map(|p| -p * p.log2()).sum()
    }

    /// Sample measurement outcomes; deterministic for a given seed.
    pub fn measure(&self, shots: usize, seed: u64) -> Vec<(usize, usize)> {
        let probs = self.probabilities();
        let mut rng = Rng::new(seed);
        let mut counts = vec![0usize; probs.len()];
        for _ in 0..shots {
            let r = rng.next_f64();
            let mut acc = 0.0;
            let mut chosen = probs.len() - 1;
            for (i, p) in probs.iter().enumerate() {
                acc += p;
                if r < acc { chosen = i; break; }
            }
            counts[chosen] += 1;
        }
        counts.into_iter().enumerate().filter(|(_, c)| *c > 0).collect()
    }
}

/// Quantum super function 1 — superposition boost: put every candidate
/// into superposition and let measurement frequencies rank them.
/// Returns candidate indexes with their observed frequencies.
pub fn superposition_rank(candidates: usize, shots: usize, seed: u64) -> Vec<(usize, f64)> {
    if candidates == 0 { return Vec::new(); }
    let qubits = (candidates as f64).log2().ceil().max(1.0) as usize;
    let mut reg = Register::new(qubits);
    for q in 0..qubits { reg.hadamard(q); }
    let counts = reg.measure(shots, seed);
    let mut freq: Vec<(usize, f64)> = counts.into_iter()
        .filter(|(i, _)| *i < candidates)
        .map(|(i, c)| (i, c as f64 / shots.max(1) as f64))
        .collect();
    freq.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    freq
}

/// Quantum super function 2 — anneal pick: probabilistically accept the
/// best-scored candidate but keep a tunnelling chance for runners-up,
/// which fights local optima in rule/data selection.
pub fn anneal_pick(scores: &[f64], seed: u64, temperature: f64) -> Option<usize> {
    if scores.is_empty() { return None; }
    let mut rng = Rng::new(seed);
    let best = scores.iter().enumerate().max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)).map(|(i, _)| i)?;
    if temperature <= 0.0 { return Some(best); }
    let r = rng.next_f64();
    if r < (-1.0 / temperature).exp() && scores.len() > 1 {
        // Tunnel: pick uniformly among non-best candidates.
        let others: Vec<usize> = (0..scores.len()).filter(|i| *i != best).collect();
        return Some(others[(rng.next_u64() as usize) % others.len()]);
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hadamard_superposition_is_normalized() {
        let mut reg = Register::new(2);
        reg.hadamard(0);
        reg.hadamard(1);
        let total: f64 = reg.probabilities().iter().sum();
        assert!((total - 1.0).abs() < 1e-9);
        assert!((reg.entropy_bits() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn cnot_entangles_after_hadamard() {
        let mut reg = Register::new(2);
        reg.hadamard(0);
        reg.cnot(0, 1);
        let p = reg.probabilities();
        // Bell state: only |00> and |11> survive (bit0 = low bit here).
        assert!((p[0] - 0.5).abs() < 1e-9);
        assert!((p[3] - 0.5).abs() < 1e-9);
        assert!(p[1].abs() < 1e-9 && p[2].abs() < 1e-9);
    }

    #[test]
    fn measurement_and_super_functions_are_deterministic() {
        let a = superposition_rank(4, 200, 42);
        let b = superposition_rank(4, 200, 42);
        assert_eq!(a, b);
        assert_eq!(anneal_pick(&[0.1, 0.9, 0.2], 7, 0.0), Some(1));
    }
}
