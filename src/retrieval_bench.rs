//! Retrieval evaluation using the data cloud's keyword and BM25 search.
use crate::bm25::Bm25Index;
use crate::data::{search_chunks, Chunk};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::Instant;

struct Query {
    expected: HashSet<u64>,
    text: String,
    unanswerable: bool,
}

fn rows<'a>(body: &'a str, kind: &str) -> Result<Vec<(usize, &'a str, &'a str)>, String> {
    let mut result = Vec::new();
    for (i, line) in body.lines().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let (key, text) = line
            .split_once('\t')
            .ok_or_else(|| format!("{kind} line {}: expected two tab-separated fields", i + 1))?;
        if key.trim().is_empty() || text.trim().is_empty() {
            return Err(format!("{kind} line {}: empty field", i + 1));
        }
        result.push((i + 1, key.trim(), text.trim()));
    }
    if result.is_empty() {
        return Err(format!("{kind} is empty"));
    }
    Ok(result)
}

fn parse_corpus(body: &str) -> Result<Vec<Chunk>, String> {
    let mut ids = HashSet::new();
    let mut chunks = Vec::new();
    for (line, key, text) in rows(body, "corpus")? {
        let id = key
            .parse::<u64>()
            .map_err(|_| format!("corpus line {line}: invalid id"))?;
        if !ids.insert(id) {
            return Err(format!("corpus line {line}: duplicate id {id}"));
        }
        chunks.push(Chunk {
            id,
            text: text.to_string(),
            source: "benchmark".into(),
            tags: Vec::new(),
        });
    }
    Ok(chunks)
}

fn parse_queries(body: &str, chunks: &[Chunk]) -> Result<Vec<Query>, String> {
    let ids: HashSet<u64> = chunks.iter().map(|c| c.id).collect();
    let mut queries = Vec::new();
    for (line, key, text) in rows(body, "queries")? {
        let mut expected = HashSet::new();
        let unanswerable = key == "-";
        if unanswerable {
            queries.push(Query { expected, text: text.to_string(), unanswerable: true });
            continue;
        }
        for item in key.split(',') {
            let id = item
                .trim()
                .parse::<u64>()
                .map_err(|_| format!("queries line {line}: invalid id"))?;
            if !ids.contains(&id) {
                return Err(format!("queries line {line}: unknown corpus id {id}"));
            }
            if !expected.insert(id) {
                return Err(format!("queries line {line}: repeated id {id}"));
            }
        }
        queries.push(Query {
            expected,
            text: text.to_string(),
            unanswerable: false,
        });
    }
    Ok(queries)
}

fn percentile(sorted: &[f64], percent: usize) -> f64 {
    let rank = (sorted.len() * percent).div_ceil(100).max(1);
    sorted[rank - 1]
}

/// Linux process high-water RSS, including corpus and benchmark overhead.
fn peak_rss_kib() -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    status.lines().find_map(|line| {
        line.strip_prefix("VmHWM:")?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    })
}

fn evaluate(chunks: &[Chunk], queries: &[Query], k: usize, repeat: usize, bm25: bool) -> String {
    let build_start = Instant::now();
    let index = bm25.then(|| Bm25Index::build(chunks));
    let build_ms = build_start.elapsed().as_secs_f64() * 1000.0;
    let search = |query: &str| -> Vec<(&Chunk, f64)> {
        match &index {
            Some(index) => index
                .search(chunks, query, k)
                .into_iter()
                .map(|(position, score)| (&chunks[position], score))
                .collect(),
            None => search_chunks(chunks, query, k)
                .into_iter()
                .map(|(chunk, score)| (chunk, score as f64))
                .collect(),
        }
    };
    // Warm up and score each query once. Timing covers search calls only.
    let (mut correct, mut wrong, mut unknown) = (0usize, 0usize, 0usize);
    let (mut recall, mut reciprocal) = (0.0, 0.0);
    for query in queries {
        let hits = search(&query.text);
        let first = hits.first().map(|(c, _)| c.id);
        if query.unanswerable {
            if hits.is_empty() { unknown += 1; } else { wrong += 1; }
            continue;
        }
        if first.is_none() {
            unknown += 1;
        } else if first.is_some_and(|id| query.expected.contains(&id)) {
            correct += 1;
        } else {
            wrong += 1;
        }
        let found = hits
            .iter()
            .filter(|(c, _)| query.expected.contains(&c.id))
            .count();
        recall += found as f64 / query.expected.len() as f64;
        if let Some(rank) = hits
            .iter()
            .position(|(c, _)| query.expected.contains(&c.id))
        {
            reciprocal += 1.0 / (rank + 1) as f64;
        }
    }
    let mut times = Vec::new();
    let start = Instant::now();
    for _ in 0..repeat {
        for query in queries {
            let before = Instant::now();
            std::hint::black_box(search(std::hint::black_box(&query.text)));
            times.push(before.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    times.sort_by(|a, b| a.total_cmp(b));
    let count = queries.len() as f64;
    let bytes: usize = chunks.iter().map(|c| c.text.len()).sum();
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    let rss = peak_rss_kib()
        .map(|v| v.to_string())
        .unwrap_or_else(|| "unavailable".into());
    let engine = if bm25 { "bm25" } else { "keyword" };
    format!(
        "FibU retrieval benchmark\nengine={engine}; index_build_ms={build_ms:.3}\nchunks={}; text_bytes={bytes}; queries={}; k={k}; repeats={repeat}\ncorrect={correct}; wrong={wrong}; unknown={unknown}; correct_rate={:.4}; wrong_rate={:.4}; unknown_rate={:.4}\ntop1_accuracy={:.4}; recall@{k}={:.4}; mrr@{k}={:.4}\nlatency_ms mean={mean:.3} p50={:.3} p95={:.3}\nsearches_per_second={:.2}\nprocess_peak_rss_kib={rss}",
        chunks.len(), queries.len(),
        correct as f64 / count,
        wrong as f64 / count,
        unknown as f64 / count,
        correct as f64 / count,
        recall / count,
        reciprocal / count,
        percentile(&times, 50), percentile(&times, 95),
        times.len() as f64 / elapsed.max(f64::MIN_POSITIVE)
    )
}

pub fn run_cli(args: &[String]) -> Result<String, String> {
    let usage = "usage: fibu bench retrieval <corpus.tsv> <queries.tsv> [--k N] [--repeat N] [--engine keyword|bm25]";
    if args.len() < 3 || args[0] != "retrieval" {
        return Err(usage.into());
    }
    let (mut k, mut repeat) = (5usize, 5usize);
    let mut bm25 = false;
    let mut i = 3;
    while i < args.len() {
        let value = args.get(i + 1).ok_or(usage)?;
        match args[i].as_str() {
            "--k" => {
                k = value
                    .parse::<usize>()
                    .ok()
                    .filter(|v| (1..=1000).contains(v))
                    .ok_or(usage)?
            }
            "--repeat" => {
                repeat = value
                    .parse::<usize>()
                    .ok()
                    .filter(|v| (1..=1000).contains(v))
                    .ok_or(usage)?
            }
            "--engine" if value == "bm25" => bm25 = true,
            "--engine" if value == "keyword" => bm25 = false,
            _ => return Err(usage.into()),
        }
        i += 2;
    }
    let read = |path: &str| fs::read_to_string(Path::new(path)).map_err(|e| format!("{path}: {e}"));
    let chunks = parse_corpus(&read(&args[1])?)?;
    let queries = parse_queries(&read(&args[2])?, &chunks)?;
    Ok(evaluate(&chunks, &queries, k, repeat, bm25))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_labeled_queries() {
        let chunks = parse_corpus("1\tMars has red soil\n2\tVenus has thick clouds").unwrap();
        let queries = parse_queries("1\tMars soil\n2\tVenus clouds", &chunks).unwrap();
        let report = evaluate(&chunks, &queries, 2, 2, false);
        assert!(report.contains("top1_accuracy=1.0000"));
        assert!(report.contains("recall@2=1.0000"));
        assert!(report.contains("mrr@2=1.0000"));
        let indexed = evaluate(&chunks, &queries, 2, 2, true);
        assert!(indexed.contains("engine=bm25"));
        assert!(indexed.contains("recall@2=1.0000"));
    }

    #[test]
    fn rejects_invalid_labels_and_corpus() {
        assert!(parse_corpus("1\tfirst\n1\tsecond").is_err());
        assert!(parse_corpus("missing separator").is_err());
        let chunks = parse_corpus("1\tfirst text").unwrap();
        assert!(parse_queries("2\tunknown", &chunks).is_err());
        assert!(parse_queries("1,1\trepeated", &chunks).is_err());
    }

    #[test]
    fn reports_unanswerable_questions_as_unknown_or_wrong() {
        let chunks = parse_corpus("1\tMars has red soil").unwrap();
        let queries = parse_queries("-\tquantum teleportation", &chunks).unwrap();
        let report = evaluate(&chunks, &queries, 1, 1, false);
        assert!(report.contains("unknown=1"));
        assert!(report.contains("wrong=0"));
    }
}
