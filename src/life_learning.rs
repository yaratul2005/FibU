//! Persistent online selection of local retrieval query strategies.
use crate::data::DataCloud;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    Prefix,
    Spread,
}

impl Strategy {
    pub const ALL: [Self; 2] = [Self::Prefix, Self::Spread];
    fn index(self) -> usize {
        match self {
            Self::Prefix => 0,
            Self::Spread => 1,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Prefix => "prefix",
            Self::Spread => "spread",
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Learning {
    pub trials: [u64; 2],
    // Reciprocal rank at 3, scaled by 6 to keep persisted values integral.
    pub points: [u64; 2],
}

impl Learning {
    pub fn best(&self) -> Strategy {
        if self.trials[0] == 0 || self.trials[1] == 0 {
            return Strategy::Prefix;
        }
        let a = self.points[0] as u128 * self.trials[1] as u128;
        let b = self.points[1] as u128 * self.trials[0] as u128;
        if b > a {
            Strategy::Spread
        } else {
            Strategy::Prefix
        }
    }

    /// Try each strategy first, then reserve every fifth trial for exploration.
    pub fn choose(&self) -> Strategy {
        if self.trials[0] == 0 {
            return Strategy::Prefix;
        }
        if self.trials[1] == 0 {
            return Strategy::Spread;
        }
        let best = self.best();
        let total = self.trials[0].saturating_add(self.trials[1]);
        if total % 5 == 0 {
            return match best {
                Strategy::Prefix => Strategy::Spread,
                Strategy::Spread => Strategy::Prefix,
            };
        }
        best
    }

    pub fn record(&mut self, strategy: Strategy, rank: Option<usize>) {
        let i = strategy.index();
        self.trials[i] = self.trials[i].saturating_add(1);
        self.points[i] = self.points[i].saturating_add(rank_points(rank));
    }

    pub fn encode(&self) -> String {
        format!(
            "{},{},{},{}",
            self.trials[0], self.trials[1], self.points[0], self.points[1]
        )
    }

    pub fn decode(s: &str) -> Result<Self, String> {
        let values: Vec<u64> = s
            .split(',')
            .map(|v| {
                v.parse::<u64>()
                    .map_err(|_| "invalid learning state".to_string())
            })
            .collect::<Result<_, _>>()?;
        let [a, b, x, y]: [u64; 4] = values.try_into().map_err(|_| "invalid learning state")?;
        if x as u128 > a as u128 * 6 || y as u128 > b as u128 * 6 {
            return Err("invalid learning points".into());
        }
        Ok(Self {
            trials: [a, b],
            points: [x, y],
        })
    }

    pub fn report(&self) -> String {
        let mean = |i: usize| {
            if self.trials[i] == 0 {
                0.0
            } else {
                self.points[i] as f64 / (6.0 * self.trials[i] as f64)
            }
        };
        let preferred = if self.trials.contains(&0) {
            "untrained"
        } else {
            self.best().name()
        };
        format!("retrieval learning: preferred {preferred} · prefix {} trials MRR@3 {:.3} · spread {} trials MRR@3 {:.3}",
            self.trials[0], mean(0), self.trials[1], mean(1))
    }
}

fn rank_points(rank: Option<usize>) -> u64 {
    match rank {
        Some(1) => 6,
        Some(2) => 3,
        Some(3) => 2,
        _ => 0,
    }
}

fn query(text: &str, strategy: Strategy) -> String {
    let words = crate::data::words(text);
    if words.is_empty() {
        return String::new();
    }
    let count = ((words.len() + 1) / 2).clamp(1, 4);
    match strategy {
        Strategy::Prefix => words.iter().take(count).cloned().collect::<Vec<_>>(),
        Strategy::Spread if count == 1 => vec![words.last().unwrap().clone()],
        Strategy::Spread => (0..count)
            .map(|i| words[i * (words.len() - 1) / (count - 1)].clone())
            .collect(),
    }
    .join(" ")
}

pub fn trial(data: &DataCloud, position: usize, strategy: Strategy) -> Option<usize> {
    let target = &data.chunks[position];
    let q = query(&target.text, strategy);
    data.search_bm25(&q, 3)
        .iter()
        .position(|(c, _)| c.id == target.id)
        .map(|i| i + 1)
}

/// Compare both strategies on the same known documents without changing state.
pub fn evaluate(data: &DataCloud, limit: usize) -> String {
    let count = data.chunks.len().min(limit);
    let mut result = Learning::default();
    let mut hits = [0u64; 2];
    for position in 0..count {
        for strategy in Strategy::ALL {
            let rank = trial(data, position, strategy);
            if rank.is_some() {
                hits[strategy.index()] += 1;
            }
            result.record(strategy, rank);
        }
    }
    if count == 0 {
        return "retrieval evaluation: no data chunks".into();
    }
    format!("retrieval evaluation: {count} known chunks · prefix recall@3 {:.3} · spread recall@3 {:.3}\n{}\nSynthetic queries from stored text; this is not a held-out user-query evaluation.",
        hits[0] as f64 / count as f64, hits[1] as f64 / count as f64, result.report())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_and_explores() {
        let mut learning = Learning::default();
        assert_eq!(learning.choose(), Strategy::Prefix);
        learning.record(Strategy::Prefix, Some(3));
        assert_eq!(learning.choose(), Strategy::Spread);
        learning.record(Strategy::Spread, Some(1));
        assert_eq!(learning.best(), Strategy::Spread);
        for _ in 0..3 {
            learning.record(Strategy::Spread, Some(1));
        }
        assert_eq!(learning.choose(), Strategy::Prefix);
        let restored = Learning::decode(&learning.encode()).unwrap();
        assert_eq!(restored.best(), Strategy::Spread);
        assert!(Learning::decode("0,0,1,0").is_err());
    }

    #[test]
    fn queries_use_different_parts_of_text() {
        assert_eq!(
            query("one two three four five six", Strategy::Prefix),
            "one two three"
        );
        assert_eq!(
            query("one two three four five six", Strategy::Spread),
            "one three six"
        );
        assert_eq!(query("", Strategy::Spread), "");
    }

    #[test]
    fn paired_evaluation_detects_a_better_query() {
        use crate::data::Chunk;
        let mut data = DataCloud::load("");
        data.chunks = ["amber", "bronze", "copper", "silver"]
            .iter()
            .enumerate()
            .map(|(i, word)| Chunk {
                id: i as u64 + 1,
                text: format!("shared common topic {word}"),
                source: "test".into(),
                tags: vec![],
            })
            .collect();
        assert_eq!(trial(&data, 0, Strategy::Prefix), None);
        assert_eq!(trial(&data, 0, Strategy::Spread), Some(1));
        assert!(evaluate(&data, 4).contains("preferred spread"));
    }
}
