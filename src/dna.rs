//! DNA / RNA layer — the genetics of FibU data. See docs/DNA_RNA_MODEL.md.
//!
//! DNA (data enrichment): every text is encoded as a gene sequence —
//! one 16-bit gene per meaningful word, hashed from the word itself.
//! The full DNA fingerprint is the FNV-1a digest of the normalized text.
//! Enrichment uses DNA to cluster, route, and deduplicate data.
//!
//! RNA (data match): the RNA strand is transcribed from DNA by
//! complementing each gene (XOR 0x5A5A). Two texts match through their
//! RNA strands: the match score is the overlap of complementary genes,
//! which finds relatives even when the wording is not identical.
//!
//! Anti-duplication: exact DNA fingerprint = duplicate. RNA match at or
//! above NEAR_DUPLICATE_THRESHOLD = near-duplicate. Both are refused
//! as new data (the original is kept and cited instead).

use std::collections::HashSet;

pub const NEAR_DUPLICATE_THRESHOLD: f64 = 0.90;
pub const SYSTEM_MATCH_THRESHOLD: f64 = 0.50;

/// One gene: a 16-bit hash of a single word.
pub fn gene(word: &str) -> u16 {
    let mut hash: u32 = 0x811c9dc5;
    for b in word.to_lowercase().as_bytes() {
        hash ^= *b as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    ((hash >> 16) ^ (hash & 0xffff)) as u16
}

pub fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() > 2).map(|w| w.to_string()).collect()
}

pub fn normalize(text: &str) -> String { words_of(text).join(" ") }

/// FNV-1a 64-bit fingerprint of the normalized text — the DNA identity.
pub fn fingerprint_of(text: &str) -> String {
    let n = normalize(text);
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in n.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dna {
    pub genes: Vec<u16>,
    pub fingerprint: String,
}

impl Dna {
    pub fn of(text: &str) -> Dna {
        let genes = words_of(text).iter().map(|w| gene(w)).collect();
        Dna { genes, fingerprint: fingerprint_of(text) }
    }
    /// Compact display form, e.g. `a3f1-09bc-77e0`.
    pub fn short(&self) -> String {
        self.genes.iter().take(6).map(|g| format!("{g:04x}")).collect::<Vec<_>>().join("-")
    }
    fn gene_set(&self) -> HashSet<u16> { self.genes.iter().copied().collect() }
}

/// Transcribe DNA to its RNA strand: every gene complemented.
pub fn rna_of(dna: &Dna) -> Vec<u16> {
    dna.genes.iter().map(|g| g ^ 0x5A5A).collect()
}

/// RNA match score in 0.0..=1.0: Jaccard overlap of the two RNA strands.
/// Identical wording scores 1.0; shared vocabulary scores in between.
pub fn rna_match(a: &Dna, b: &Dna) -> f64 {
    let (sa, sb) = (a.gene_set(), b.gene_set());
    if sa.is_empty() || sb.is_empty() { return 0.0; }
    let inter = sa.intersection(&sb).count() as f64;
    let union = sa.union(&sb).count() as f64;
    inter / union
}

pub fn is_exact_duplicate(a: &Dna, b: &Dna) -> bool { a.fingerprint == b.fingerprint }
pub fn is_near_duplicate(a: &Dna, b: &Dna) -> bool { rna_match(a, b) >= NEAR_DUPLICATE_THRESHOLD }

/// Solar-system rule S1/S2 helper: score a text against a system's
/// existing planet texts (best single-planet RNA match).
pub fn best_system_match(text: &Dna, planets: &[String]) -> f64 {
    planets.iter().map(|p| rna_match(text, &Dna::of(p))).fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_text_is_exact_duplicate() {
        let a = Dna::of("the capital of France is Paris");
        let b = Dna::of("The capital of France is Paris!");
        assert!(is_exact_duplicate(&a, &b));
        assert_eq!(rna_match(&a, &b), 1.0);
    }

    #[test]
    fn related_text_matches_partially() {
        let a = Dna::of("stars shine over the ocean");
        let b = Dna::of("stars shine bright tonight");
        let m = rna_match(&a, &b);
        assert!(m > 0.0 && m < 1.0, "match was {m}");
    }

    #[test]
    fn unrelated_text_does_not_match() {
        let a = Dna::of("quantum ledger bananas");
        let b = Dna::of("ocean waves carry songs");
        assert_eq!(rna_match(&a, &b), 0.0);
    }

    #[test]
    fn rna_is_complement_of_dna() {
        let d = Dna::of("genome");
        let r = rna_of(&d);
        assert_eq!(r[0], d.genes[0] ^ 0x5A5A);
    }
}
