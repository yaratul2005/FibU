//! Public Wikimedia discovery and bounded media downloads.
use super::{Candidate, Kind};
use crate::{
    cosmos_discovery::{field, number, percent, string_value},
    research,
};
use std::io::Read;
use std::process::{Command, Stdio};

const TEXT: &[(&str, &str)] = &[
    ("en", "history"),
    ("en", "science"),
    ("en", "language"),
    ("en", "mathematics"),
    ("en", "nature"),
    ("en", "art"),
    ("bn", "ইতিহাস"),
    ("bn", "বিজ্ঞান"),
    ("bn", "ভাষা"),
];
fn categories(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Image => &[
            "Historical photographs",
            "Astronomical images",
            "Images of science",
        ],
        Kind::Video => &["Videos of nature", "Videos of animals", "Videos of science"],
        Kind::Audio => &["Audio files of music", "Audio files of speech"],
        Kind::Text => &[],
    }
}
fn string(s: &str, key: &str) -> Option<String> {
    field(s, key).and_then(string_value)
}
fn meta(s: &str, key: &str) -> String {
    field(s, key)
        .and_then(|v| string(v, "value"))
        .unwrap_or_default()
}
fn clean(s: &str) -> String {
    let mut tag = false;
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.push(c),
            _ => (),
        }
    }
    out.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(1500)
        .collect()
}
pub(super) fn discover(
    kind: Kind,
    cursor: u64,
    token: Option<&str>,
    max: u64,
) -> Result<(Option<Candidate>, Option<String>), String> {
    if kind == Kind::Text {
        let (lang, query) = TEXT[(cursor % TEXT.len() as u64) as usize];
        let offset = (cursor / TEXT.len() as u64) % 100;
        let url = format!("https://{lang}.wikipedia.org/w/api.php?action=query&generator=search&gsrsearch={}&gsrlimit=1&gsroffset={offset}&prop=extracts%7Cinfo&exintro=1&explaintext=1&format=json&formatversion=2&maxlag=5", percent(query));
        let response = research::fetch(&url)?;
        let Some(extract) = string(&response, "extract") else {
            return Ok((None, None));
        };
        let revision = field(&response, "lastrevid")
            .and_then(number)
            .ok_or("missing revision")?;
        let title = string(&response, "title").unwrap_or_else(|| query.into());
        let text = extract.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.len() < 40 {
            return Ok((None, None));
        }
        return Ok((
            Some(Candidate {
                kind,
                title,
                source: format!("https://{lang}.wikipedia.org/w/index.php?oldid={revision}"),
                license: "See Wikipedia revision terms".into(),
                license_url: "https://en.wikipedia.org/wiki/Wikipedia:Copyrights".into(),
                artist: "Wikipedia contributors".into(),
                download: None,
                text: Some(text.into_bytes()),
            }),
            None,
        ));
    }
    let cats = categories(kind);
    let category = cats[(cursor % cats.len() as u64) as usize];
    let mut url = format!("https://commons.wikimedia.org/w/api.php?action=query&generator=categorymembers&gcmtitle={}&gcmtype=file&gcmlimit=1&prop=imageinfo&iiprop=url%7Cmime%7Csize%7Cmediatype%7Cextmetadata&iiextmetadatafilter=LicenseShortName%7CLicenseUrl%7CArtist&format=json&formatversion=2", percent(&format!("Category:{category}")));
    if let Some(t) = token {
        url.push_str("&gcmcontinue=");
        url.push_str(&percent(t));
    }
    let response = research::fetch(&url)?;
    if let Some(error) = field(&response, "error") {
        return Err(format!(
            "Commons: {}",
            string(error, "code").unwrap_or_else(|| "API error".into())
        ));
    }
    let next = field(&response, "gcmcontinue").and_then(string_value);
    let Some(info) = field(&response, "imageinfo") else {
        return Ok((None, next));
    };
    let media = string(info, "mediatype").unwrap_or_default();
    let matches = match kind {
        Kind::Image => media == "BITMAP",
        Kind::Video => media == "VIDEO",
        Kind::Audio => media == "AUDIO",
        Kind::Text => false,
    };
    let size = field(info, "size").and_then(number).unwrap_or(u64::MAX);
    let download = string(info, "url").unwrap_or_default();
    let source = string(info, "descriptionurl").unwrap_or_default();
    let license = clean(&meta(info, "LicenseShortName"));
    if !matches
        || size > max
        || !download.starts_with("https://upload.wikimedia.org/")
        || source.is_empty()
        || license.is_empty()
    {
        return Ok((None, next));
    }
    Ok((
        Some(Candidate {
            kind,
            title: string(&response, "title").unwrap_or_else(|| category.into()),
            source,
            license,
            license_url: clean(&meta(info, "LicenseUrl")),
            artist: clean(&meta(info, "Artist")),
            download: Some(download),
            text: None,
        }),
        next,
    ))
}
pub(super) fn download(url: &str, max: u64) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://upload.wikimedia.org/") {
        return Err("unexpected media host".into());
    }
    let mut child = Command::new("curl")
        .args([
            "-q",
            "--fail",
            "--silent",
            "--max-time",
            "60",
            "--max-filesize",
            &max.to_string(),
            "--user-agent",
            "FibU/0.7 (https://github.com/yaratul2005/FibU)",
            "--url",
            url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    let result = child
        .stdout
        .take()
        .ok_or("missing curl output")?
        .take(max + 1)
        .read_to_end(&mut bytes);
    if result.is_err() || bytes.len() as u64 > max {
        let _ = child.kill();
        let _ = child.wait();
        return Err("media exceeds limit or could not be read".into());
    }
    if !child.wait().map_err(|e| e.to_string())?.success() {
        return Err("media download failed".into());
    }
    if bytes.is_empty() {
        return Err("empty media".into());
    }
    Ok(bytes)
}
