//! Learning from explicitly labeled user questions.
use crate::data::{self, Chunk, DataCloud};

#[derive(Debug, Clone, Default)]
pub struct Feedback {
    pub labels: u64,
    points: [u64; 2],
    recent: Vec<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Method {
    Bm25,
    Keyword,
}

impl Method {
    fn name(self) -> &'static str {
        match self {
            Self::Bm25 => "bm25",
            Self::Keyword => "keyword",
        }
    }
}

impl Feedback {
    fn method(&self) -> Method {
        if self.labels >= 3 && self.points[1] > self.points[0] {
            Method::Keyword
        } else {
            Method::Bm25
        }
    }

    pub fn report(&self) -> String {
        let mean = |i: usize| {
            if self.labels == 0 {
                0.0
            } else {
                self.points[i] as f64 / (6.0 * self.labels as f64)
            }
        };
        format!(
            "user feedback: {} labels · bm25 MRR@3 {:.3} · keyword MRR@3 {:.3} · recall uses {}",
            self.labels,
            mean(0),
            mean(1),
            self.method().name()
        )
    }

    pub fn encode(&self) -> String {
        let hashes = self
            .recent
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{},{},{};{}",
            self.labels, self.points[0], self.points[1], hashes
        )
    }

    pub fn decode(s: &str) -> Result<Self, String> {
        let (scores, hashes) = s.split_once(';').ok_or("invalid feedback state")?;
        let numbers = |part: &str| -> Result<Vec<u64>, String> {
            part.split(',')
                .map(|v| v.parse().map_err(|_| "invalid feedback number".into()))
                .collect()
        };
        let [labels, a, b]: [u64; 3] = numbers(scores)?
            .try_into()
            .map_err(|_| "invalid feedback scores")?;
        if a as u128 > labels as u128 * 6 || b as u128 > labels as u128 * 6 {
            return Err("invalid feedback points".into());
        }
        let recent = if hashes.is_empty() {
            Vec::new()
        } else {
            numbers(hashes)?
        };
        if recent.len() > 256 {
            return Err("invalid feedback history".into());
        }
        Ok(Self {
            labels,
            points: [a, b],
            recent,
        })
    }

    pub fn recall(&self, cloud: &DataCloud, question: &str) -> String {
        let method = self.method();
        let hits = search(cloud, question, method);
        let mut lines = vec![format!(
            "recall using {} ({} user labels)",
            method.name(),
            self.labels
        )];
        if hits.is_empty() {
            lines.push("no matching chunks".into());
        }
        for c in hits {
            lines.push(format!("#{} [{}] {}", c.id, c.source, c.text));
        }
        lines.join("\n")
    }

    pub fn record(&mut self, cloud: &DataCloud, id: u64, question: &str) -> Result<String, String> {
        if question.trim().is_empty() {
            return Err("question must be nonempty".into());
        }
        if !cloud.chunks.iter().any(|c| c.id == id) {
            return Err(format!("no chunk #{id}"));
        }
        let normalized = question
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let hash = crate::galaxy::fingerprint(format!("{id}:{normalized}").as_bytes());
        let hash = u64::from_str_radix(&hash, 16).map_err(|_| "invalid feedback fingerprint")?;
        if self.recent.contains(&hash) {
            return Err("this question and chunk were recently labeled".into());
        }
        let mut ranks = [None; 2];
        for (i, method) in [Method::Bm25, Method::Keyword].into_iter().enumerate() {
            ranks[i] = search(cloud, question, method)
                .iter()
                .position(|c| c.id == id)
                .map(|p| p + 1);
            self.points[i] = self.points[i].saturating_add(match ranks[i] {
                Some(1) => 6,
                Some(2) => 3,
                Some(3) => 2,
                _ => 0,
            });
        }
        self.labels = self.labels.saturating_add(1);
        self.recent.push(hash);
        if self.recent.len() > 256 {
            self.recent.remove(0);
        }
        let rank = |r: Option<usize>| r.map(|v| v.to_string()).unwrap_or_else(|| "miss".into());
        Ok(format!(
            "label #{} recorded · bm25 rank {} · keyword rank {}\n{}",
            id,
            rank(ranks[0]),
            rank(ranks[1]),
            self.report()
        ))
    }
}

fn search<'a>(cloud: &'a DataCloud, question: &str, method: Method) -> Vec<&'a Chunk> {
    match method {
        Method::Bm25 => cloud
            .search_bm25(question, 3)
            .into_iter()
            .map(|(c, _)| c)
            .collect(),
        Method::Keyword => data::search_chunks(&cloud.chunks, question, 3)
            .into_iter()
            .map(|(c, _)| c)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_persists_and_rejects_repeats() {
        let mut cloud = DataCloud::load("");
        cloud.chunks = vec![Chunk {
            id: 1,
            text: "Mars has a thin atmosphere".into(),
            source: "test".into(),
            tags: vec![],
        }];
        let mut feedback = Feedback::default();
        assert!(feedback.record(&cloud, 2, "Mars").is_err());
        feedback.record(&cloud, 1, "Mars atmosphere").unwrap();
        let mut restored = Feedback::decode(&feedback.encode()).unwrap();
        assert_eq!(restored.labels, 1);
        assert!(restored.record(&cloud, 1, " mars  atmosphere ").is_err());
        assert!(restored.recall(&cloud, "Mars").contains("#1"));
    }

    #[test]
    fn method_changes_only_after_enough_labels() {
        let mut f = Feedback {
            labels: 2,
            points: [1, 10],
            recent: vec![],
        };
        assert_eq!(f.method(), Method::Bm25);
        f.labels = 3;
        assert_eq!(f.method(), Method::Keyword);
        assert!(Feedback::decode("1,7,0;").is_err());
    }
}
