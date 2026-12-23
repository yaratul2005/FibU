//! Sparse packed sets of 16-bit values. A block holds 64 membership bits.

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Block {
    bits: u64,
    index: u16,
}

#[derive(Debug, Clone)]
pub struct PackedSet {
    blocks: Vec<Block>,
    len: usize,
}

impl PackedSet {
    pub fn new(values: &[u16]) -> Self {
        let mut values = values.to_vec();
        values.sort_unstable();
        values.dedup();
        let len = values.len();
        let mut blocks: Vec<Block> = Vec::new();
        for value in values {
            let index = value / 64;
            if blocks.last().map(|b| b.index) != Some(index) {
                blocks.push(Block { bits: 0, index });
            }
            blocks.last_mut().unwrap().bits |= 1u64 << (value % 64);
        }
        Self { blocks, len }
    }

    pub fn jaccard(&self, other: &Self) -> f64 {
        let shared = intersection(&self.blocks, &other.blocks);
        let total = self.len + other.len - shared;
        if total == 0 { 0.0 } else { shared as f64 / total as f64 }
    }
}

#[cfg(feature = "native-bits")]
extern "C" {
    fn fibu_bit_intersection(a: *const Block, a_len: usize, b: *const Block, b_len: usize) -> usize;
}

#[cfg(feature = "native-bits")]
fn intersection(a: &[Block], b: &[Block]) -> usize {
    // Both slices consist of repr(C) blocks, sorted by unique index.
    unsafe { fibu_bit_intersection(a.as_ptr(), a.len(), b.as_ptr(), b.len()) }
}

#[cfg(not(feature = "native-bits"))]
fn intersection(a: &[Block], b: &[Block]) -> usize {
    let (mut i, mut j, mut shared) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].index.cmp(&b[j].index) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                shared += (a[i].bits & b[j].bits).count_ones() as usize;
                i += 1;
                j += 1;
            }
        }
    }
    shared
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn packed_matches_set_reference() {
        for seed in 0..80u16 {
            let a: Vec<u16> = (0..seed).map(|i| i.wrapping_mul(977)).collect();
            let b: Vec<u16> = (0..seed + 3).map(|i| i.wrapping_mul(613)).collect();
            let sa: HashSet<_> = a.iter().copied().collect();
            let sb: HashSet<_> = b.iter().copied().collect();
            let union = sa.union(&sb).count();
            let expected = if union == 0 { 0.0 } else { sa.intersection(&sb).count() as f64 / union as f64 };
            assert_eq!(PackedSet::new(&a).jaccard(&PackedSet::new(&b)), expected);
        }
        assert_eq!(PackedSet::new(&[]).jaccard(&PackedSet::new(&[])), 0.0);
        assert_eq!(PackedSet::new(&[0, 63, 64, 64, 65535]).jaccard(&PackedSet::new(&[63, 64])), 0.5);
    }

    /// Run with `cargo test --release packed_vs_hashset -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn packed_vs_hashset() {
        use std::hint::black_box;
        use std::time::Instant;
        for (size, rounds) in [(8u16, 5000), (64, 3000), (512, 500), (4096, 80)] {
            let a: Vec<u16> = (0..size).map(|i| i.wrapping_mul(977)).collect();
            let b: Vec<u16> = (0..size).map(|i| i.wrapping_mul(613)).collect();
            let start = Instant::now();
            for _ in 0..rounds {
                let sa: HashSet<_> = black_box(&a).iter().copied().collect();
                let sb: HashSet<_> = black_box(&b).iter().copied().collect();
                black_box(sa.intersection(&sb).count() as f64 / sa.union(&sb).count() as f64);
            }
            let hash = start.elapsed();
            let start = Instant::now();
            for _ in 0..rounds {
                black_box(PackedSet::new(black_box(&a)).jaccard(&PackedSet::new(black_box(&b))));
            }
            eprintln!("size={size} rounds={rounds} hashset={hash:?} packed={:?}", start.elapsed());
        }
    }
}
