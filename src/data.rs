//! Data cloud — FibU's local-first knowledge store.
//!
//! "Cloud" here means one unified data layer above memory: every fact,
//! taught rule response, and added document becomes a searchable chunk on
//! disk (`id|source|tags|text` in `fibu-data.txt`). It works fully offline;
//! `sync_status` reports the local state and where a remote sync endpoint
//! (FIBU_CLOUD_URL) will plug in without changing the local format.

use std::fs;
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct Chunk {
    pub id: u64,
    pub text: String,
    pub source: String,
    pub tags: Vec<String>,
}

#[derive(Debug)]
pub struct DataCloud {
    pub chunks: Vec<Chunk>,
    path: String,
    bm25: OnceLock<crate::bm25::Bm25Index>,
}

/// Outcome of DataCloud::add_checked (DNA anti-duplication).
#[derive(Debug, Clone, PartialEq)]
pub enum AddOutcome {
    Added(u64),
    Duplicate(u64),
    NearDuplicate(u64, f64),
}

fn esc(s: &str) -> String {
    s.replace('%', "%25").replace('|', "%7C").replace(',', "%2C").replace('\n', " ")
}
fn unesc(s: &str) -> String {
    s.replace("%2C", ",").replace("%7C", "|").replace("%25", "%")
}

pub(crate) fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).map(|w| w.to_string()).collect()
}

impl DataCloud {
    pub fn load(path: &str) -> Self {
        let mut chunks = Vec::new();
        if Path::new(path).exists() {
            for line in fs::read_to_string(path).unwrap_or_default().lines() {
                let f: Vec<&str> = line.split('|').collect();
                if f.len() == 4 {
                    if let Ok(id) = f[0].parse() {
                        chunks.push(Chunk {
                            id,
                            source: unesc(f[1]),
                            tags: if f[2].is_empty() { Vec::new() } else { f[2].split(',').map(unesc).collect() },
                            text: unesc(f[3]),
                        });
                    }
                }
            }
        }
        Self { chunks, path: path.to_string(), bm25: OnceLock::new() }
    }

    fn save(&self) {
        let body = self.chunks.iter()
            .map(|c| format!("{}|{}|{}|{}", c.id, esc(&c.source), c.tags.iter().map(|t| esc(t)).collect::<Vec<_>>().join(","), esc(&c.text)))
            .collect::<Vec<_>>().join("\n");
        if self.path.is_empty() { return; }
        // Readers such as the terminal universe must see a complete snapshot.
        let mut tmp = std::ffi::OsString::from(&self.path);
        tmp.push(format!(".{}.tmp", std::process::id()));
        let tmp = std::path::PathBuf::from(tmp);
        if let Err(error) = fs::write(&tmp, body).and_then(|_| fs::rename(&tmp, &self.path)) {
            let _ = fs::remove_file(&tmp);
            eprintln!("data cloud save failed: {error}");
        }
    }

    /// RNA anti-duplication result for add_checked.
    /// Returns the chunk id.
    pub fn add(&mut self, text: &str, source: &str) -> u64 {
        match self.add_checked(text, source) {
            AddOutcome::Added(id) | AddOutcome::Duplicate(id) | AddOutcome::NearDuplicate(id, _) => id,
        }
    }

    /// DNA anti-duplication: an exact DNA fingerprint is a duplicate, and
    /// an RNA match >= NEAR_DUPLICATE_THRESHOLD is a near-duplicate.
    /// Duplicates are never stored twice; the original chunk id is cited.
    pub fn add_checked(&mut self, text: &str, source: &str) -> AddOutcome {
        let text = text.trim().to_string();
        let dna = crate::dna::Dna::of(&text);
        let mut near: Option<(u64, f64)> = None;
        for c in &self.chunks {
            let other = crate::dna::Dna::of(&c.text);
            if crate::dna::is_exact_duplicate(&dna, &other) {
                return AddOutcome::Duplicate(c.id);
            }
            let m = crate::dna::rna_match(&dna, &other);
            if crate::dna::is_near_duplicate(&dna, &other) && near.map(|(_, s)| m > s).unwrap_or(true) {
                near = Some((c.id, m));
            }
        }
        if let Some((id, score)) = near {
            return AddOutcome::NearDuplicate(id, score);
        }
        let id = self.chunks.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        let tags = words(&text).into_iter().take(5).collect();
        self.chunks.push(Chunk { id, text, source: source.to_string(), tags });
        self.bm25.take();
        self.save();
        AddOutcome::Added(id)
    }

    /// Rank by BM25, returning word overlap for the decision engine's
    /// existing confidence calculation.
    pub fn search(&self, query: &str, limit: usize) -> Vec<(&Chunk, usize)> {
        self.search_bm25(query, limit).into_iter()
            .map(|(chunk, _)| (chunk, word_overlap(query, &chunk.text))).collect()
    }

    /// Build the index on first use and invalidate it when a chunk is added.
    pub fn search_bm25(&self, query: &str, limit: usize) -> Vec<(&Chunk, f64)> {
        let index = self.bm25.get_or_init(|| crate::bm25::Bm25Index::build(&self.chunks));
        index.search(&self.chunks, query, limit).into_iter()
            .map(|(position, score)| (&self.chunks[position], score)).collect()
    }

    pub fn stats(&self) -> String {
        let sources: Vec<&str> = {
            let mut s: Vec<&str> = self.chunks.iter().map(|c| c.source.as_str()).collect();
            s.sort_unstable();
            s.dedup();
            s
        };
        format!("{} chunks from {} source(s): {}", self.chunks.len(), sources.len(), sources.join(", "))
    }

    pub fn sync_status(&self) -> String {
        match std::env::var("FIBU_CLOUD_URL") {
            Ok(url) => format!("local-first: {} chunks on disk; remote sync endpoint configured ({url}) — sync transport is the next milestone", self.chunks.len()),
            Err(_) => format!("local-first: {} chunks on disk; no FIBU_CLOUD_URL set — running fully offline, which is the default", self.chunks.len()),
        }
    }
}

fn word_overlap(query: &str, text: &str) -> usize {
    let body = words(text);
    words(query).iter().filter(|word| body.contains(word)).count()
}

/// Original word-overlap search, retained for benchmark comparisons.
pub fn search_chunks<'a>(chunks: &'a [Chunk], query: &str, limit: usize) -> Vec<(&'a Chunk, usize)> {
    let q = words(query);
    let mut scored: Vec<(&Chunk, usize)> = chunks.iter()
        .map(|c| {
            let body = words(&c.text);
            let score = q.iter().filter(|w| body.contains(w)).count();
            (c, score)
        })
        .filter(|(_, s)| *s > 0)
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.id.cmp(&a.0.id)));
    scored.truncate(limit);
    scored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_dedupes_and_search_ranks() {
        let p = std::env::temp_dir().join(format!("fibu-data-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let mut d = DataCloud::load(p.to_str().unwrap());
        let a = d.add("the capital of France is Paris", "test");
        assert_eq!(a, d.add("the capital of France is Paris", "test"));
        d.add("Rust makes standalone binaries fast", "test");
        let hits = d.search("capital France", 3);
        assert_eq!(hits[0].0.text, "the capital of France is Paris");
        assert_eq!(d.chunks.len(), 2);
    }

    #[test]
    fn bm25_index_refreshes_after_add() {
        let p = std::env::temp_dir().join(format!("fibu-bm25-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let mut cloud = DataCloud::load(p.to_str().unwrap());
        cloud.add("Mars has a thin atmosphere", "test");
        assert!(cloud.search_bm25("comet", 5).is_empty());
        let id = cloud.add("A distant comet contains frozen gases", "test");
        assert_eq!(cloud.search_bm25("comet", 5)[0].0.id, id);
        let _ = std::fs::remove_file(p);
    }
}
