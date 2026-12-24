//! Zero-paid-API open search engine adapters for `fibu auto`.
//!
//! Uses only the Rust standard library and the optional system `curl` binary.
//! Every adapter returns attributed items plus newly discovered link/topic leads
//! so the frontier queue expands organically without a hardcoded loop.
//!
//! Supported engines:
//! - `wikipedia-en`: English Wikipedia API (extract + internal links)
//! - `wikipedia-bn`: Bengali Wikipedia API (extract + internal links)
//! - `wikidata`: Wikidata entity search API (structured descriptions)
//! - `openalex`: OpenAlex scholarly works API (title + year + abstract)
//! - `arxiv`: arXiv Atom XML API (science/AI/math papers)
//! - `searxng`: Optional user-hosted SearXNG JSON endpoint (`FIBU_SEARXNG_URL`)

use crate::cosmos_discovery::{field, number, percent, string_value};
use crate::research;
use std::collections::BTreeMap;
use std::env;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    WikipediaEn,
    WikipediaBn,
    Wikidata,
    OpenAlex,
    Arxiv,
    Searxng,
}

impl Engine {
    pub const ALL: [Self; 6] = [
        Self::WikipediaEn,
        Self::WikipediaBn,
        Self::Wikidata,
        Self::OpenAlex,
        Self::Arxiv,
        Self::Searxng,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::WikipediaEn => "wikipedia-en",
            Self::WikipediaBn => "wikipedia-bn",
            Self::Wikidata => "wikidata",
            Self::OpenAlex => "openalex",
            Self::Arxiv => "arxiv",
            Self::Searxng => "searxng",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let lower = s.trim().to_lowercase();
        Self::ALL.into_iter().find(|e| e.name() == lower)
    }

    pub fn is_available(self) -> bool {
        match self {
            Self::Searxng => env::var("FIBU_SEARXNG_URL")
                .ok()
                .is_some_and(|u| research::valid_url(&u)),
            _ => true,
        }
    }

    pub fn is_bengali_friendly(self) -> bool {
        matches!(self, Self::WikipediaBn | Self::Wikidata | Self::Searxng)
    }
}

#[derive(Debug, Clone)]
pub struct SearchItem {
    pub title: String,
    pub text: String,
    pub source_url: String,
    pub domain: String,
    pub discovered_topics: Vec<String>,
}

pub fn has_bengali(s: &str) -> bool {
    s.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c))
}

pub fn domain_of(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    rest.split(['/', '?', '#', ' '])
        .next()
        .unwrap_or("local")
        .to_lowercase()
}

pub fn search(engine: Engine, query: &str) -> Result<Vec<SearchItem>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("empty query".into());
    }
    match engine {
        Engine::WikipediaEn => search_wikipedia("en", q),
        Engine::WikipediaBn => search_wikipedia("bn", q),
        Engine::Wikidata => search_wikidata(q),
        Engine::OpenAlex => search_openalex(q),
        Engine::Arxiv => search_arxiv(q),
        Engine::Searxng => search_searxng(q),
    }
}

fn search_wikipedia(lang: &str, query: &str) -> Result<Vec<SearchItem>, String> {
    let url = format!(
        "https://{lang}.wikipedia.org/w/api.php?action=query&generator=search&gsrsearch={}&gsrlimit=2&prop=extracts%7Cinfo%7Clinks&exintro=1&explaintext=1&pllimit=16&plnamespace=0&format=json&formatversion=2&maxlag=5",
        percent(query)
    );
    let body = research::fetch(&url)?;
    Ok(parse_wikipedia(&body, lang))
}

pub(crate) fn parse_wikipedia(body: &str, lang: &str) -> Vec<SearchItem> {
    let mut items = Vec::new();
    let Some(pages_slice) = field(body, "pages") else {
        return items;
    };
    for obj in json_array_objects(pages_slice) {
        let Some(extract) = field(obj, "extract").and_then(string_value) else {
            continue;
        };
        let text = normalize_space(&extract);
        if text.chars().count() < 24 {
            continue;
        }
        let title = field(obj, "title")
            .and_then(string_value)
            .unwrap_or_else(|| "Wikipedia article".into());
        let rev = field(obj, "lastrevid").and_then(number);
        let source_url = match rev {
            Some(r) => format!("https://{lang}.wikipedia.org/w/index.php?oldid={r}"),
            None => format!("https://{lang}.wikipedia.org/wiki/{}", percent(&title.replace(' ', "_"))),
        };
        let mut discovered_topics = Vec::new();
        if let Some(links_slice) = field(obj, "links") {
            for link_obj in json_array_objects(links_slice) {
                if let Some(t) = field(link_obj, "title").and_then(string_value) {
                    let t = t.trim().to_string();
                    if t.chars().count() >= 3 && t.chars().count() <= 60 && !t.contains(':') {
                        discovered_topics.push(t);
                    }
                }
            }
        }
        items.push(SearchItem {
            title,
            text,
            domain: format!("{lang}.wikipedia.org"),
            source_url,
            discovered_topics,
        });
    }
    items
}

fn search_wikidata(query: &str) -> Result<Vec<SearchItem>, String> {
    let lang = if has_bengali(query) { "bn" } else { "en" };
    let url = format!(
        "https://www.wikidata.org/w/api.php?action=wbsearchentities&search={}&language={lang}&limit=3&format=json",
        percent(query)
    );
    let body = research::fetch(&url)?;
    Ok(parse_wikidata(&body))
}

pub(crate) fn parse_wikidata(body: &str) -> Vec<SearchItem> {
    let mut items = Vec::new();
    let Some(list) = field(body, "search") else {
        return items;
    };
    for obj in json_array_objects(list) {
        let Some(id) = field(obj, "id").and_then(string_value) else {
            continue;
        };
        let label = field(obj, "label")
            .and_then(string_value)
            .unwrap_or_else(|| id.clone());
        let desc = field(obj, "description")
            .and_then(string_value)
            .unwrap_or_default();
        if desc.trim().is_empty() {
            continue;
        }
        let text = normalize_space(&format!("{label} is {desc}."));
        let source_url = format!("https://www.wikidata.org/wiki/{id}");
        items.push(SearchItem {
            title: label,
            text,
            source_url,
            domain: "www.wikidata.org".into(),
            discovered_topics: Vec::new(),
        });
    }
    items
}

fn search_openalex(query: &str) -> Result<Vec<SearchItem>, String> {
    let url = format!(
        "https://api.openalex.org/works?search={}&per-page=2&select=id,doi,title,publication_year,abstract_inverted_index",
        percent(query)
    );
    let body = research::fetch(&url)?;
    Ok(parse_openalex(&body))
}

pub(crate) fn parse_openalex(body: &str) -> Vec<SearchItem> {
    let mut items = Vec::new();
    let Some(results) = field(body, "results") else {
        return items;
    };
    for obj in json_array_objects(results) {
        let Some(title) = field(obj, "title").and_then(string_value) else {
            continue;
        };
        let id = field(obj, "doi")
            .and_then(string_value)
            .or_else(|| field(obj, "id").and_then(string_value))
            .unwrap_or_else(|| "https://api.openalex.org/works".into());
        let year = field(obj, "publication_year").and_then(number);
        let abstract_text = field(obj, "abstract_inverted_index")
            .map(reconstruct_inverted_index)
            .unwrap_or_default();
        let header = match year {
            Some(y) => format!("{title} ({y})."),
            None => format!("{title}."),
        };
        let text = normalize_space(&if abstract_text.is_empty() {
            header
        } else {
            format!("{header} {abstract_text}")
        });
        let domain = domain_of(&id);
        items.push(SearchItem {
            title,
            text: truncate_chars(&text, 1400),
            source_url: id,
            domain: if domain.is_empty() {
                "api.openalex.org".into()
            } else {
                domain
            },
            discovered_topics: Vec::new(),
        });
    }
    items
}

fn reconstruct_inverted_index(raw: &str) -> String {
    let trimmed = raw.trim_start();
    if !trimmed.starts_with('{') {
        return String::new();
    }
    let Some(obj) = balanced_object(trimmed) else {
        return String::new();
    };
    let inner = &obj[1..obj.len().saturating_sub(1)];
    let mut positions: BTreeMap<usize, String> = BTreeMap::new();
    let mut i = 0usize;
    let bytes = inner.as_bytes();
    while i < bytes.len() {
        while i < bytes.len() && bytes[i] != b'"' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let Some(word) = string_value(&inner[i..]) else {
            break;
        };
        let Some(end_q) = skip_json_string(&inner[i..]) else {
            break;
        };
        i += end_q;
        while i < bytes.len() && bytes[i] != b'[' && bytes[i] != b',' {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'[' {
            continue;
        }
        let arr_start = i + 1;
        let Some(arr_end_rel) = inner[arr_start..].find(']') else {
            break;
        };
        let arr = &inner[arr_start..arr_start + arr_end_rel];
        for tok in arr.split(',') {
            if let Ok(pos) = tok.trim().parse::<usize>() {
                if pos < 180 {
                    positions.entry(pos).or_insert_with(|| word.clone());
                }
            }
        }
        i = arr_start + arr_end_rel + 1;
    }
    positions.into_values().collect::<Vec<_>>().join(" ")
}

fn search_arxiv(query: &str) -> Result<Vec<SearchItem>, String> {
    let url = format!(
        "https://export.arxiv.org/api/query?search_query=all:{}&start=0&max_results=2",
        percent(query)
    );
    let body = research::fetch_allow_xml(&url)?;
    Ok(parse_arxiv(&body))
}

pub(crate) fn parse_arxiv(xml: &str) -> Vec<SearchItem> {
    let mut items = Vec::new();
    for entry in xml.split("<entry>").skip(1) {
        let Some(entry_body) = entry.split("</entry>").next() else {
            continue;
        };
        let Some(raw_title) = xml_tag(entry_body, "title") else {
            continue;
        };
        let title = normalize_space(&decode_xml(&raw_title));
        let summary = xml_tag(entry_body, "summary")
            .map(|s| normalize_space(&decode_xml(&s)))
            .unwrap_or_default();
        let source_url = xml_tag(entry_body, "id")
            .map(|s| normalize_space(&s))
            .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
            .unwrap_or_else(|| "https://arxiv.org".into());
        if title.is_empty() && summary.is_empty() {
            continue;
        }
        let text = truncate_chars(&normalize_space(&format!("{title}. {summary}")), 1400);
        items.push(SearchItem {
            title,
            text,
            source_url,
            domain: "arxiv.org".into(),
            discovered_topics: Vec::new(),
        });
    }
    items
}

fn search_searxng(query: &str) -> Result<Vec<SearchItem>, String> {
    let base = env::var("FIBU_SEARXNG_URL").map_err(|_| "FIBU_SEARXNG_URL is not set")?;
    if !research::valid_url(&base) {
        return Err("FIBU_SEARXNG_URL must be an HTTPS URL".into());
    }
    let sep = if base.contains('?') { '&' } else { '?' };
    let base = base.trim_end_matches('/');
    let url = format!("{base}{sep}q={}&format=json&safesearch=1", percent(query));
    let body = research::fetch(&url)?;
    Ok(parse_searxng(&body))
}

pub(crate) fn parse_searxng(body: &str) -> Vec<SearchItem> {
    let mut items = Vec::new();
    let Some(results) = field(body, "results") else {
        return items;
    };
    for obj in json_array_objects(results).into_iter().take(3) {
        let Some(title) = field(obj, "title").and_then(string_value) else {
            continue;
        };
        let Some(url) = field(obj, "url").and_then(string_value) else {
            continue;
        };
        if !research::valid_url(&url) {
            continue;
        }
        let snippet = field(obj, "content")
            .and_then(string_value)
            .unwrap_or_default();
        let text = truncate_chars(&normalize_space(&format!("{title}. {snippet}")), 1200);
        if text.chars().count() < 20 {
            continue;
        }
        let domain = domain_of(&url);
        items.push(SearchItem {
            title,
            text,
            source_url: url,
            domain,
            discovered_topics: Vec::new(),
        });
    }
    items
}

fn normalize_space(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect::<String>()
    }
}

fn xml_tag(s: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = s.find(&open)? + open.len();
    let end = s[start..].find(&close)?;
    Some(s[start..start + end].to_string())
}

fn decode_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

fn skip_json_string(s: &str) -> Option<usize> {
    if !s.starts_with('"') {
        return None;
    }
    let bytes = s.as_bytes();
    let mut i = 1;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if escaped {
            escaped = false;
        } else if b == b'\\' {
            escaped = true;
        } else if b == b'"' {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

fn balanced_object(s: &str) -> Option<&str> {
    if !s.starts_with('{') {
        return None;
    }
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut in_str = false;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate() {
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&s[..=i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Extract top-level `{...}` objects from a JSON array starting at `[`.
fn json_array_objects(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let trimmed = s.trim_start();
    if !trimmed.starts_with('[') {
        return out;
    }
    let bytes = trimmed.as_bytes();
    let mut i = 1usize;
    let mut in_str = false;
    let mut escaped = false;
    let mut obj_start: Option<usize> = None;
    let mut obj_depth = 0usize;
    let mut arr_depth = 1usize;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'[' if obj_depth == 0 => arr_depth += 1,
            b']' if obj_depth == 0 => {
                arr_depth = arr_depth.saturating_sub(1);
                if arr_depth == 0 {
                    break;
                }
            }
            b'{' => {
                if obj_depth == 0 && arr_depth == 1 {
                    obj_start = Some(i);
                }
                obj_depth += 1;
            }
            b'}' => {
                obj_depth = obj_depth.saturating_sub(1);
                if obj_depth == 0 && arr_depth == 1 {
                    if let Some(start) = obj_start.take() {
                        out.push(&trimmed[start..=i]);
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wikipedia_pages_and_links() {
        let sample = r#"{"query":{"pages":[{"title":"Quantum mechanics","lastrevid":999,"extract":"Quantum mechanics is a fundamental theory in physics.","links":[{"title":"Photon"},{"title":"File:Ignore.png"},{"title":"Wave function"}]}]}}"#;
        let items = parse_wikipedia(sample, "en");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Quantum mechanics");
        assert!(items[0].source_url.contains("oldid=999"));
        assert_eq!(items[0].discovered_topics, vec!["Photon", "Wave function"]);
    }

    #[test]
    fn parses_wikidata_and_openalex() {
        let wd = r#"{"search":[{"id":"Q42","label":"Douglas Adams","description":"English science fiction writer"}]}"#;
        let items = parse_wikidata(wd);
        assert_eq!(items.len(), 1);
        assert!(items[0].text.contains("Douglas Adams is English science fiction writer."));

        let oa = r#"{"results":[{"id":"https://openalex.org/W1","doi":"https://doi.org/10.1/test","title":"Sparse Attention","publication_year":2025,"abstract_inverted_index":{"Neural":[0],"networks":[1],"scale":[2]}}]}"#;
        let works = parse_openalex(oa);
        assert_eq!(works.len(), 1);
        assert!(works[0].text.contains("Sparse Attention (2025). Neural networks scale"));
        assert_eq!(works[0].domain, "doi.org");
    }

    #[test]
    fn parses_arxiv_and_searxng() {
        let xml = r#"<feed><entry><id>https://arxiv.org/abs/2501.00001</id><title>Self Learning
Graphs</title><summary>A study of &amp; knowledge graphs.</summary></entry></feed>"#;
        let papers = parse_arxiv(xml);
        assert_eq!(papers.len(), 1);
        assert_eq!(papers[0].title, "Self Learning Graphs");
        assert!(papers[0].text.contains("& knowledge graphs."));

        let sx = r#"{"results":[{"title":"Open Knowledge","url":"https://example.org/open","content":"Free APIs power autonomous research."}]}"#;
        let res = parse_searxng(sx);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].domain, "example.org");
    }

    #[test]
    fn detects_bengali_and_domains() {
        assert!(has_bengali("বিজ্ঞান"));
        assert!(!has_bengali("science"));
        assert_eq!(domain_of("https://en.wikipedia.org/wiki/Atom"), "en.wikipedia.org");
    }
}
