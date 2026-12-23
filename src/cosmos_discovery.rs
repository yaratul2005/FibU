//! Rotating, attributed discovery through Wikimedia's public search API.
use crate::{data::DataCloud, research};

const QUERIES: &[(&str, &str)] = &[
    ("en", "history"),
    ("en", "science"),
    ("en", "language"),
    ("en", "mathematics"),
    ("en", "technology"),
    ("en", "biology"),
    ("en", "society"),
    ("en", "art"),
    ("en", "geography"),
    ("en", "philosophy"),
    ("bn", "ইতিহাস"),
    ("bn", "বিজ্ঞান"),
    ("bn", "ভাষা"),
];
pub(crate) fn percent(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
pub(crate) fn field<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let pattern = format!("\"{key}\"");
    for (i, _) in s.match_indices(&pattern) {
        if i > 0 && s.as_bytes()[i - 1] == b'\\' {
            continue;
        }
        if let Some(rest) = s[i + pattern.len()..].trim_start().strip_prefix(':') {
            return Some(rest.trim_start());
        }
    }
    None
}
pub(crate) fn string_value(s: &str) -> Option<String> {
    let mut chars = s.strip_prefix('"')?.chars();
    let mut out = String::new();
    fn unit(it: &mut std::str::Chars<'_>) -> Option<u16> {
        let digits: String = it.take(4).collect();
        if digits.len() != 4 {
            return None;
        }
        u16::from_str_radix(&digits, 16).ok()
    }
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let first = unit(&mut chars)?;
                    let mut units = vec![first];
                    if (0xd800..=0xdbff).contains(&first) {
                        if chars.next()? != '\\' || chars.next()? != 'u' {
                            return None;
                        }
                        units.push(unit(&mut chars)?);
                    }
                    out.push(char::decode_utf16(units).next()?.ok()?);
                }
                _ => return None,
            },
            _ => out.push(c),
        }
    }
    None
}
pub(crate) fn number(s: &str) -> Option<u64> {
    let n: String = s.chars().take_while(char::is_ascii_digit).collect();
    n.parse().ok()
}
pub(crate) fn run(cursor: u64, data: &mut DataCloud) -> Result<String, String> {
    let (lang, query) = QUERIES[(cursor % QUERIES.len() as u64) as usize];
    let offset = (cursor / QUERIES.len() as u64) % 100;
    let url = format!("https://{lang}.wikipedia.org/w/api.php?action=query&generator=search&gsrsearch={}&gsrlimit=1&gsroffset={offset}&prop=extracts%7Cinfo&exintro=1&explaintext=1&format=json&formatversion=2&maxlag=5", percent(query));
    let response = research::fetch(&url)?;
    let extract = field(&response, "extract")
        .and_then(string_value)
        .ok_or("no article extract returned")?;
    let revision = field(&response, "lastrevid")
        .and_then(number)
        .ok_or("missing revision")?;
    let title = field(&response, "title")
        .and_then(string_value)
        .unwrap_or_else(|| query.into());
    let source = format!("Wikipedia contributors · {title} · https://{lang}.wikipedia.org/w/index.php?oldid={revision}");
    let normalized = extract.split_whitespace().collect::<Vec<_>>().join(" ");
    let pieces = research::chunks(&normalized);
    let (added, duplicates, denied) = research::ingest(&pieces, &source, data);
    Ok(format!("discovery {lang}/{query}: {title} · {added} added, {duplicates} duplicates, {denied} denied"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_escaped_unicode_and_fields() {
        assert_eq!(string_value(r#""a\n\uD83D\uDE00\"b""#).unwrap(), "a\n😀\"b");
        assert_eq!(
            field(r#"{"lastrevid": 42}"#, "lastrevid").and_then(number),
            Some(42)
        );
        assert_eq!(percent("a b"), "a%20b");
        assert!(string_value(r#""\uD800""#).is_none());
    }
}
