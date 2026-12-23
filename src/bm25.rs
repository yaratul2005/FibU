//! In-memory BM25 index over data-cloud chunks.
use crate::data::{words, Chunk};
use std::collections::{HashMap, HashSet};

const K1: f64 = 1.2;
const B: f64 = 0.75;

#[derive(Debug, Default)]
pub struct Bm25Index {
    postings: HashMap<String, Vec<(usize, usize)>>,
    lengths: Vec<usize>,
    average_length: f64,
}

impl Bm25Index {
    pub fn build(chunks: &[Chunk]) -> Self {
        let mut postings: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        let mut lengths = Vec::with_capacity(chunks.len());
        for (position, chunk) in chunks.iter().enumerate() {
            let tokens = words(&chunk.text);
            lengths.push(tokens.len());
            let mut frequencies = HashMap::new();
            for token in tokens {
                *frequencies.entry(token).or_insert(0usize) += 1;
            }
            for (term, frequency) in frequencies {
                postings
                    .entry(term)
                    .or_default()
                    .push((position, frequency));
            }
        }
        let average_length = if lengths.is_empty() {
            0.0
        } else {
            lengths.iter().sum::<usize>() as f64 / lengths.len() as f64
        };
        Self {
            postings,
            lengths,
            average_length,
        }
    }

    /// Return document positions and BM25 scores. The index must correspond
    /// to the same chunk order used when it was built.
    pub fn search(&self, chunks: &[Chunk], query: &str, limit: usize) -> Vec<(usize, f64)> {
        if limit == 0 || self.average_length == 0.0 {
            return Vec::new();
        }
        let terms: HashSet<String> = words(query).into_iter().collect();
        let n = self.lengths.len() as f64;
        let mut scores: HashMap<usize, f64> = HashMap::new();
        // Stable term order also makes floating-point accumulation reproducible.
        let mut terms: Vec<_> = terms.into_iter().collect();
        terms.sort_unstable();
        for term in terms {
            if let Some(postings) = self.postings.get(&term) {
                let df = postings.len() as f64;
                let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
                for &(position, frequency) in postings {
                    let tf = frequency as f64;
                    let length = self.lengths[position] as f64;
                    let norm = K1 * (1.0 - B + B * length / self.average_length);
                    *scores.entry(position).or_insert(0.0) += idf * tf * (K1 + 1.0) / (tf + norm);
                }
            }
        }
        let mut ranked: Vec<_> = scores.into_iter().collect();
        ranked.sort_by(|a, b| {
            b.1.total_cmp(&a.1)
                .then(chunks[b.0].id.cmp(&chunks[a.0].id))
        });
        ranked.truncate(limit);
        ranked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chunk(id: u64, text: &str) -> Chunk {
        Chunk {
            id,
            text: text.into(),
            source: "test".into(),
            tags: Vec::new(),
        }
    }

    #[test]
    fn ranks_rare_terms_and_handles_empty_queries() {
        let chunks = vec![
            chunk(1, "common common"),
            chunk(2, "common comet"),
            chunk(3, "common"),
        ];
        let index = Bm25Index::build(&chunks);
        assert_eq!(index.search(&chunks, "comet", 5)[0].0, 1);
        assert!(index.search(&chunks, "unknown", 5).is_empty());
        assert!(index.search(&chunks, "common", 0).is_empty());
        assert_eq!(
            index.search(&chunks, "comet comet", 5),
            index.search(&chunks, "comet", 5)
        );
        assert!(Bm25Index::build(&[]).search(&[], "comet", 5).is_empty());
    }
}
