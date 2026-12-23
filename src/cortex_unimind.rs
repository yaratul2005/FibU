//! Shared identity and similarity checks for every Cortex worker.
use super::{Candidate, Kind};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn hash64(bytes: &[u8], seed: u64) -> u64 {
    bytes
        .iter()
        .fold(seed, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}
fn identity(bytes: &[u8]) -> String {
    format!(
        "{:016x}{:016x}",
        hash64(bytes, 0xcbf29ce484222325),
        hash64(bytes, 0x84222325cbf29ce4)
    )
}
pub(super) fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
pub(super) fn unhex(s: &str) -> Result<String, String> {
    if !s.is_ascii() || s.len() % 2 != 0 {
        return Err("invalid hex".into());
    }
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}
fn tokens(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}
fn text_hash(s: &str) -> u64 {
    let mut votes = [0i32; 64];
    for word in tokens(s) {
        let h = hash64(word.as_bytes(), 0xcbf29ce484222325);
        for (bit, vote) in votes.iter_mut().enumerate() {
            *vote += if h & (1 << bit) != 0 { 1 } else { -1 };
        }
    }
    votes
        .iter()
        .enumerate()
        .fold(0, |h, (i, v)| h | (u64::from(*v > 0) << i))
}
fn text_near(a: &str, b: &str) -> bool {
    let a = tokens(a);
    let b = tokens(b);
    let important = |s: &HashSet<String>| -> HashSet<String> {
        s.iter()
            .filter(|w| {
                matches!(w.as_str(), "not" | "no" | "never") || w.chars().any(|c| c.is_numeric())
            })
            .cloned()
            .collect()
    };
    if important(&a) != important(&b) {
        return false;
    }
    let union = a.union(&b).count();
    union >= 8 && a.intersection(&b).count() as f64 / union as f64 >= 0.92
}
#[derive(Clone, Debug, Default)]
pub(super) struct Feature {
    values: Vec<u64>,
    level: u8,
    detail: u8,
}
impl Feature {
    pub(super) fn available(&self) -> bool {
        !self.values.is_empty()
    }
    fn encode(&self) -> String {
        format!(
            "{}:{}:{}",
            self.level,
            self.detail,
            self.values
                .iter()
                .map(|v| format!("{v:x}"))
                .collect::<Vec<_>>()
                .join(",")
        )
    }
    fn parse(s: &str) -> Result<Self, String> {
        let f: Vec<_> = s.split(':').collect();
        if f.len() != 3 {
            return Err("invalid feature".into());
        }
        let values = if f[2].is_empty() {
            vec![]
        } else {
            f[2].split(',')
                .map(|v| u64::from_str_radix(v, 16))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        };
        Ok(Self {
            level: f[0].parse().map_err(|_| "invalid level")?,
            detail: f[1].parse().map_err(|_| "invalid detail")?,
            values,
        })
    }
    fn near(&self, other: &Self, kind: Kind) -> bool {
        if self.values.is_empty() || self.values.len() != other.values.len() {
            return false;
        }
        match kind {
            Kind::Text => (self.values[0] ^ other.values[0]).count_ones() <= 4,
            Kind::Image | Kind::Video => {
                self.detail >= 8
                    && other.detail >= 8
                    && self.level.abs_diff(other.level) <= 5
                    && self.detail.abs_diff(other.detail) <= 5
                    && self
                        .values
                        .iter()
                        .zip(&other.values)
                        .all(|(a, b)| (a ^ b).count_ones() <= 2)
            }
            Kind::Audio => {
                self.detail >= 3
                    && other.detail >= 3
                    && self.values.len() >= 16
                    && self
                        .values
                        .iter()
                        .zip(&other.values)
                        .map(|(a, b)| (a ^ b).count_ones())
                        .sum::<u32>()
                        <= self.values.len() as u32 / 2
            }
        }
    }
}
fn image_feature(raw: &[u8]) -> Feature {
    let mut values = Vec::new();
    let (mut sum, mut contrast) = (0u64, 0u64);
    for frame in raw.chunks_exact(72).take(4) {
        let mut dhash = 0;
        for y in 0..8 {
            for x in 0..8 {
                let a = frame[y * 9 + x];
                let b = frame[y * 9 + x + 1];
                if a > b {
                    dhash |= 1 << (y * 8 + x);
                }
                contrast += a.abs_diff(b) as u64;
            }
        }
        sum += frame.iter().map(|v| *v as u64).sum::<u64>() / 72;
        values.push(dhash);
    }
    let n = values.len().max(1) as u64;
    Feature {
        values,
        level: (sum / n) as u8,
        detail: (contrast / (n * 64)) as u8,
    }
}
fn audio_feature(raw: &[u8]) -> Feature {
    let mut values = Vec::new();
    for frame in raw.chunks_exact(4000) {
        let samples: Vec<i16> = frame
            .chunks_exact(2)
            .map(|s| i16::from_le_bytes([s[0], s[1]]))
            .collect();
        let energy = samples
            .iter()
            .map(|s| (*s as i32).unsigned_abs() as u64)
            .sum::<u64>()
            / samples.len() as u64;
        let crossings = samples
            .windows(2)
            .filter(|w| (w[0] < 0) != (w[1] < 0))
            .count();
        values.push(((energy / 1024).min(31) << 3) | ((crossings / 125).min(7) as u64));
    }
    let lo = values.iter().copied().min().unwrap_or(0);
    let hi = values.iter().copied().max().unwrap_or(0);
    Feature {
        values,
        level: 0,
        detail: hi.saturating_sub(lo).min(255) as u8,
    }
}
pub(super) fn feature(kind: Kind, bytes: &[u8], temp: &Path) -> Feature {
    if kind == Kind::Text {
        return Feature {
            values: vec![text_hash(&String::from_utf8_lossy(bytes))],
            ..Feature::default()
        };
    }
    if fs::write(temp, bytes).is_err() {
        return Feature::default();
    }
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-nostdin", "-threads", "1", "-i"])
        .arg(temp);
    match kind {
        Kind::Image => {
            cmd.args([
                "-frames:v",
                "1",
                "-vf",
                "scale=9:8,format=gray",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "gray",
                "pipe:1",
            ]);
        }
        Kind::Video => {
            cmd.args([
                "-t",
                "5",
                "-an",
                "-vf",
                "fps=1,scale=9:8,format=gray",
                "-frames:v",
                "4",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "gray",
                "pipe:1",
            ]);
        }
        Kind::Audio => {
            cmd.args([
                "-t", "12", "-vn", "-ac", "1", "-ar", "8000", "-f", "s16le", "pipe:1",
            ]);
        }
        Kind::Text => unreachable!(),
    }
    let result = cmd.output();
    let _ = fs::remove_file(temp);
    match result {
        Ok(o) if o.status.success() && kind == Kind::Audio => audio_feature(&o.stdout),
        Ok(o) if o.status.success() => image_feature(&o.stdout),
        _ => Feature::default(),
    }
}
fn valid(kind: Kind, b: &[u8]) -> bool {
    let ftyp = b.get(4..8) == Some(b"ftyp");
    match kind {
        Kind::Text => std::str::from_utf8(b).is_ok_and(|s| s.chars().count() >= 40),
        Kind::Image => {
            b.starts_with(&[0xff, 0xd8, 0xff])
                || b.starts_with(b"\x89PNG\r\n\x1a\n")
                || b.starts_with(b"GIF8")
                || (b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP"))
                || b.starts_with(b"II*\0")
                || b.starts_with(b"MM\0*")
        }
        Kind::Video => ftyp || b.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) || b.starts_with(b"OggS"),
        Kind::Audio => {
            ftyp || b.starts_with(b"OggS")
                || b.starts_with(b"ID3")
                || b.starts_with(b"fLaC")
                || (b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WAVE"))
                || (b.len() >= 2 && b[0] == 0xff && b[1] & 0xe0 == 0xe0)
        }
    }
}
#[derive(Clone)]
pub(super) struct Record {
    pub kind: Kind,
    pub hash: String,
    pub size: u64,
    pub time: u64,
    pub status: String,
    pub related: String,
    pub source: String,
    pub title: String,
    pub license: String,
    pub license_url: String,
    pub artist: String,
    feature: Feature,
}
impl Record {
    fn line(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.kind.name(),
            self.hash,
            self.size,
            self.time,
            self.status,
            self.related,
            self.feature.encode(),
            hex(&self.source),
            hex(&self.title),
            hex(&self.license),
            hex(&self.license_url),
            hex(&self.artist)
        )
    }
    fn parse(line: &str) -> Result<Self, String> {
        let f: Vec<_> = line.split('|').collect();
        if f.len() != 12 {
            return Err("invalid Cortex index record".into());
        }
        Ok(Self {
            kind: Kind::parse(f[0]).ok_or("invalid kind")?,
            hash: f[1].into(),
            size: f[2].parse().map_err(|_| "invalid size")?,
            time: f[3].parse().map_err(|_| "invalid time")?,
            status: f[4].into(),
            related: f[5].into(),
            feature: Feature::parse(f[6])?,
            source: unhex(f[7])?,
            title: unhex(f[8])?,
            license: unhex(f[9])?,
            license_url: unhex(f[10])?,
            artist: unhex(f[11])?,
        })
    }
}
pub(super) struct UniMind {
    pub root: PathBuf,
    pub records: Vec<Record>,
    sources: HashSet<String>,
    hashes: HashMap<String, usize>,
}
impl UniMind {
    pub fn open(root: &Path) -> Result<Self, String> {
        fs::create_dir_all(root.join("blobs")).map_err(|e| e.to_string())?;
        let index = root.join("index.tsv");
        let body = match fs::read_to_string(index) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.to_string()),
        };
        let mut s = Self {
            root: root.into(),
            records: vec![],
            sources: HashSet::new(),
            hashes: HashMap::new(),
        };
        for line in body.lines() {
            let r = Record::parse(line)?;
            s.sources.insert(r.source.clone());
            s.hashes.entry(r.hash.clone()).or_insert(s.records.len());
            s.records.push(r);
        }
        Ok(s)
    }
    pub fn has_source(&self, source: &str) -> bool {
        self.sources.contains(source)
    }
    pub fn blob(&self, hash: &str) -> PathBuf {
        self.root.join("blobs").join(format!("{hash}.blob"))
    }
    pub fn insert(&mut self, c: &Candidate, bytes: &[u8], f: Feature) -> Result<String, String> {
        if self.has_source(&c.source) {
            return Ok("source already indexed".into());
        }
        if !valid(c.kind, bytes) {
            return Err("unsupported or invalid media format".into());
        }
        let hash = identity(bytes);
        let mut status = "accepted".to_string();
        let mut related = "-".to_string();
        if self.hashes.contains_key(&hash) {
            if fs::read(self.blob(&hash)).map_err(|e| e.to_string())? != bytes {
                return Err("content hash collision".into());
            }
            status = "duplicate".into();
            related = hash.clone();
        } else {
            for r in &self.records {
                if r.kind != c.kind || r.status != "accepted" || !f.near(&r.feature, c.kind) {
                    continue;
                }
                if c.kind == Kind::Text {
                    let old = fs::read_to_string(self.blob(&r.hash)).map_err(|e| e.to_string())?;
                    if !text_near(&String::from_utf8_lossy(bytes), &old) {
                        continue;
                    }
                }
                status = "review".into();
                related = r.hash.clone();
                break;
            }
            let dest = self.blob(&hash);
            if dest.exists() {
                if fs::read(&dest).map_err(|e| e.to_string())? != bytes {
                    return Err("orphan hash collision".into());
                }
            } else {
                let tmp = self.root.join("blob.tmp");
                fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
                fs::rename(tmp, dest).map_err(|e| e.to_string())?;
            }
        }
        let record = Record {
            kind: c.kind,
            hash: hash.clone(),
            size: bytes.len() as u64,
            time: now(),
            status: status.clone(),
            related,
            source: c.source.clone(),
            title: c.title.clone(),
            license: c.license.clone(),
            license_url: c.license_url.clone(),
            artist: c.artist.clone(),
            feature: f,
        };
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root.join("index.tsv"))
            .map_err(|e| e.to_string())?;
        writeln!(file, "{}", record.line())
            .and_then(|_| file.sync_data())
            .map_err(|e| e.to_string())?;
        self.sources.insert(c.source.clone());
        self.hashes
            .entry(hash.clone())
            .or_insert(self.records.len());
        self.records.push(record);
        Ok(format!("{status} {hash}"))
    }
    pub fn accept(&mut self, hash: &str) -> Result<(), String> {
        let r = self
            .records
            .iter_mut()
            .find(|r| r.hash == hash && r.status == "review")
            .ok_or("no review record with that hash")?;
        r.status = "accepted".into();
        let body = self
            .records
            .iter()
            .map(Record::line)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        let tmp = self.root.join("index.tmp");
        fs::write(&tmp, body)
            .and_then(|_| fs::rename(tmp, self.root.join("index.tsv")))
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn candidate(source: &str) -> Candidate {
        Candidate {
            kind: Kind::Text,
            title: "Test".into(),
            source: source.into(),
            license: "Test".into(),
            license_url: String::new(),
            artist: "Author".into(),
            download: None,
            text: None,
        }
    }
    #[test]
    fn exact_and_near_duplicates_are_tracked_without_losing_attribution() {
        let root = std::env::temp_dir().join(format!(
            "fibu-unimind-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut mind = UniMind::open(&root).unwrap();
        let a = b"History science language mathematics astronomy biology geology physics chemistry ecology evolution gravity";
        let b = b"History science language mathematics astronomy biology geology physics chemistry ecology evolution gravity.";
        let f = |bytes: &[u8]| feature(Kind::Text, bytes, &root.join("unused"));
        assert!(mind
            .insert(&candidate("source-a"), a, f(a))
            .unwrap()
            .starts_with("accepted"));
        assert!(mind
            .insert(&candidate("source-b"), a, f(a))
            .unwrap()
            .starts_with("duplicate"));
        assert!(mind
            .insert(&candidate("source-c"), b, f(b))
            .unwrap()
            .starts_with("review"));
        let hash = mind.records[2].hash.clone();
        mind.accept(&hash).unwrap();
        let loaded = UniMind::open(&root).unwrap();
        assert_eq!(loaded.records.len(), 3);
        assert_eq!(loaded.records[2].status, "accepted");
        assert!(loaded.has_source("source-b"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn text_similarity_preserves_numbers_and_negation() {
        let a = "history science language mathematics astronomy biology geology physics chemistry ecology evolution gravity";
        assert!(!text_near(a, &format!("{a} not")));
        assert!(!text_near(a, &format!("{a} 42")));
        assert!(text_near(a, &format!("{a}.")));
    }
    #[test]
    fn visual_and_audio_features_are_conservative() {
        let gradient: Vec<u8> = (0..72).map(|i| ((i % 9) * 24) as u8).collect();
        let a = image_feature(&gradient);
        assert!(a.near(&image_feature(&gradient), Kind::Image));
        let flat = image_feature(&[100; 72]);
        assert!(!flat.near(&flat, Kind::Image));
        assert!(!audio_feature(&[0; 80000]).near(&audio_feature(&[0; 80000]), Kind::Audio));
        assert!(!Feature::default().near(&Feature::default(), Kind::Video));
    }
    #[test]
    fn invalid_media_is_not_archived() {
        assert!(!valid(Kind::Image, b"not an image"));
        assert!(!valid(Kind::Video, b"not a video"));
        assert!(!valid(Kind::Audio, b"not audio"));
        assert!(valid(Kind::Image, b"\x89PNG\r\n\x1a\n"));
    }
}
