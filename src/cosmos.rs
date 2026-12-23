//! A reversible, persistent view of the knowledge cloud.
use crate::{
    config::Config,
    cosmos_discovery,
    data::DataCloud,
    dna,
    harness::{Harness, SourceKind},
    research, validate,
};
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const TOPICS: &[(&str, &[&str])] = &[
    (
        "History",
        &[
            "history",
            "historical",
            "century",
            "ancient",
            "war",
            "empire",
            "revolution",
            "dynasty",
            "medieval",
        ],
    ),
    (
        "Science",
        &[
            "science",
            "physics",
            "quantum",
            "atom",
            "energy",
            "chemistry",
            "experiment",
            "particle",
            "gravity",
        ],
    ),
    (
        "Language",
        &[
            "language",
            "linguistic",
            "grammar",
            "word",
            "words",
            "translation",
            "alphabet",
            "speech",
            "poetry",
        ],
    ),
    (
        "Mathematics",
        &[
            "mathematics",
            "math",
            "algebra",
            "geometry",
            "number",
            "theorem",
            "equation",
            "calculus",
            "probability",
        ],
    ),
    (
        "Technology",
        &[
            "technology",
            "computer",
            "software",
            "algorithm",
            "digital",
            "engineering",
            "machine",
            "robot",
        ],
    ),
    (
        "Nature",
        &[
            "nature",
            "biology",
            "animal",
            "plant",
            "evolution",
            "species",
            "ecology",
            "organism",
            "forest",
        ],
    ),
    (
        "Society",
        &[
            "society",
            "government",
            "politics",
            "economy",
            "law",
            "culture",
            "education",
            "trade",
        ],
    ),
    (
        "Arts",
        &[
            "art",
            "music",
            "painting",
            "literature",
            "novel",
            "theatre",
            "sculpture",
            "artist",
        ],
    ),
    (
        "Geography",
        &[
            "geography",
            "earth",
            "ocean",
            "mountain",
            "continent",
            "river",
            "climate",
            "planet",
        ],
    ),
    (
        "Philosophy",
        &[
            "philosophy",
            "ethics",
            "knowledge",
            "logic",
            "consciousness",
            "existence",
            "reason",
        ],
    ),
];
fn topic(text: &str) -> &'static str {
    for (word, name) in [
        ("ইতিহাস", "History"),
        ("বিজ্ঞান", "Science"),
        ("ভাষা", "Language"),
    ] {
        if text.contains(word) {
            return name;
        }
    }
    let words: HashSet<_> = text
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .collect();
    TOPICS
        .iter()
        .map(|(name, keys)| (*name, keys.iter().filter(|k| words.contains(**k)).count()))
        .filter(|(_, n)| *n > 0)
        .max_by_key(|(_, n)| *n)
        .map(|(name, _)| name)
        .unwrap_or("Other")
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn path() -> PathBuf {
    env::var_os("FIBU_COSMOS")
        .map(PathBuf::from)
        .unwrap_or_else(|| "fibu-cosmos.txt".into())
}
fn encode(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
fn decode(s: &str) -> Result<String, String> {
    if !s.is_ascii() || s.len() % 2 != 0 {
        return Err("invalid encoded text".into());
    }
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}
fn json(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
#[derive(Clone, Debug)]
struct Group {
    epoch: u64,
    slot: u8,
    topic: String,
    created: u64,
}
#[derive(Clone, Debug)]
struct Particle {
    id: u64,
    fingerprint: String,
    epoch: u64,
    slot: u8,
    status: String,
    reason: String,
}
#[derive(Clone, Debug)]
struct Hole {
    epoch: u64,
    created: u64,
    count: usize,
}
#[derive(Default)]
struct Cosmos {
    groups: Vec<Group>,
    particles: Vec<Particle>,
    holes: Vec<Hole>,
    cursor: u64,
    last_discovery: u64,
}
fn polarity(s: &str) -> (Vec<String>, bool) {
    let words: Vec<_> = s
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let negative = words.iter().any(|w| w == "not");
    (words.into_iter().filter(|w| w != "not").collect(), negative)
}
fn binary_like(s: &str) -> bool {
    let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    (compact.len() >= 32 && compact.bytes().all(|b| matches!(b, b'0' | b'1')))
        || (compact.len() >= 64 && compact.bytes().all(|b| b.is_ascii_hexdigit()))
}
impl Cosmos {
    fn load(p: &PathBuf) -> Result<Self, String> {
        let body = match fs::read_to_string(p) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut s = Self::default();
        for line in body.lines() {
            let f: Vec<_> = line.split('|').collect();
            let bad = || "invalid cosmos state".to_string();
            match f.as_slice() {
                ["G", e, n, t, d] => s.groups.push(Group {
                    epoch: e.parse().map_err(|_| bad())?,
                    slot: n.parse().map_err(|_| bad())?,
                    topic: decode(t)?,
                    created: d.parse().map_err(|_| bad())?,
                }),
                ["P", id, fp, e, n, status, reason]
                    if matches!(*status, "active" | "pending" | "quarantine") =>
                {
                    s.particles.push(Particle {
                        id: id.parse().map_err(|_| bad())?,
                        fingerprint: fp.to_string(),
                        epoch: e.parse().map_err(|_| bad())?,
                        slot: n.parse().map_err(|_| bad())?,
                        status: status.to_string(),
                        reason: decode(reason)?,
                    })
                }
                ["B", e, d, n] => s.holes.push(Hole {
                    epoch: e.parse().map_err(|_| bad())?,
                    created: d.parse().map_err(|_| bad())?,
                    count: n.parse().map_err(|_| bad())?,
                }),
                ["D", n, t] => {
                    s.cursor = n.parse().map_err(|_| bad())?;
                    s.last_discovery = t.parse().map_err(|_| bad())?;
                }
                _ => return Err(bad()),
            }
        }
        Ok(s)
    }
    fn save(&self, p: &PathBuf) -> Result<(), String> {
        let mut lines = Vec::new();
        lines.push(format!("D|{}|{}", self.cursor, self.last_discovery));
        for g in &self.groups {
            lines.push(format!(
                "G|{}|{}|{}|{}",
                g.epoch,
                g.slot,
                encode(&g.topic),
                g.created
            ));
        }
        for x in &self.particles {
            lines.push(format!(
                "P|{}|{}|{}|{}|{}|{}",
                x.id,
                x.fingerprint,
                x.epoch,
                x.slot,
                x.status,
                encode(&x.reason)
            ));
        }
        for h in &self.holes {
            lines.push(format!("B|{}|{}|{}", h.epoch, h.created, h.count));
        }
        let mut tmp = p.as_os_str().to_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        fs::write(&tmp, lines.join("\n")).map_err(|e| e.to_string())?;
        fs::rename(&tmp, p).map_err(|e| e.to_string())
    }
    fn new_group(&mut self, name: &str) -> (u64, u8) {
        let mut epoch = self.groups.last().map(|g| g.epoch).unwrap_or(1);
        let mut slot = self.groups.iter().filter(|g| g.epoch == epoch).count() as u8 + 1;
        if slot > 10 {
            let mut count = 0;
            for p in &mut self.particles {
                if p.status == "pending" {
                    p.status = "quarantine".into();
                    count += 1;
                }
            }
            self.holes.push(Hole {
                epoch,
                created: now(),
                count,
            });
            epoch += 1;
            slot = 1;
        }
        self.groups.push(Group {
            epoch,
            slot,
            topic: name.into(),
            created: now(),
        });
        (epoch, slot)
    }
    fn sync(&mut self, data: &DataCloud) -> Result<usize, String> {
        let by_id: HashMap<_, _> = data.chunks.iter().map(|c| (c.id, c)).collect();
        let mut known: HashMap<_, _> = self
            .particles
            .iter()
            .map(|p| (p.id, p.fingerprint.clone()))
            .collect();
        let mut fingerprints = HashMap::new();
        for p in &self.particles {
            fingerprints
                .entry(p.fingerprint.clone())
                .or_insert((p.epoch, p.slot));
        }
        let mut added = 0;
        for c in &data.chunks {
            let fp = dna::fingerprint_of(&c.text);
            if let Some(old) = known.get(&c.id) {
                if *old != fp {
                    return Err(format!(
                        "chunk #{} changed; use a fresh FIBU_COSMOS for a different data store",
                        c.id
                    ));
                }
                continue;
            }
            let name = topic(&c.text);
            let dna = dna::Dna::of(&c.text);
            let duplicate = fingerprints.get(&fp).copied();
            let mut best = None;
            if duplicate.is_none() {
                let epoch = self.groups.last().map(|g| g.epoch).unwrap_or(1);
                for p in &self.particles {
                    if p.epoch != epoch || p.status != "active" {
                        continue;
                    }
                    if !self
                        .groups
                        .iter()
                        .any(|g| g.epoch == p.epoch && g.slot == p.slot && g.topic == name)
                    {
                        continue;
                    }
                    if let Some(other) = by_id.get(&p.id) {
                        let score = dna::rna_match(&dna, &dna::Dna::of(&other.text));
                        if score >= 0.12 && best.map_or(true, |(_, _, s)| score > s) {
                            best = Some((p.epoch, p.slot, score));
                        }
                    }
                }
            }
            let verdict = validate::validate_text(&c.text);
            let (mut status, mut reason) = if duplicate.is_some() {
                ("pending", "normalized duplicate".to_string())
            } else if !verdict.is_accept() {
                ("pending", verdict.describe())
            } else if c.text.contains('\u{fffd}') {
                ("pending", "replacement character".into())
            } else if binary_like(&c.text) {
                ("pending", "possible encoded binary payload".into())
            } else {
                ("active", String::new())
            };
            let (epoch, slot) = if status == "pending" {
                duplicate
                    .or(best.map(|(e, n, _)| (e, n)))
                    .unwrap_or((self.groups.last().map(|g| g.epoch).unwrap_or(1), 0))
            } else {
                duplicate
                    .or(best.map(|(e, n, _)| (e, n)))
                    .unwrap_or_else(|| self.new_group(name))
            };
            if status == "active" {
                let (words, negative) = polarity(&c.text);
                if words.len() >= 4 {
                    for p in &mut self.particles {
                        if p.status != "active" {
                            continue;
                        }
                        if let Some(other) = by_id.get(&p.id) {
                            let (other_words, other_negative) = polarity(&other.text);
                            if words == other_words && negative != other_negative {
                                p.status = "pending".into();
                                p.reason = format!("possible negation conflict with #{}", c.id);
                                status = "pending";
                                reason = format!("possible negation conflict with #{}", p.id);
                            }
                        }
                    }
                }
            }
            if status == "active"
                && best.is_some_and(|(_, _, score)| score >= dna::NEAR_DUPLICATE_THRESHOLD)
            {
                status = "pending";
                reason = "high vocabulary overlap; review for duplication".into();
            }
            known.insert(c.id, fp.clone());
            fingerprints.entry(fp.clone()).or_insert((epoch, slot));
            self.particles.push(Particle {
                id: c.id,
                fingerprint: fp,
                epoch,
                slot,
                status: status.into(),
                reason,
            });
            added += 1;
        }
        Ok(added)
    }
    fn snapshot(&self, data: &DataCloud) -> String {
        let by_id: HashMap<_, _> = data.chunks.iter().map(|c| (c.id, c)).collect();
        let mut members_by_group: HashMap<(u64, u8), Vec<&Particle>> = HashMap::new();
        for p in &self.particles {
            if p.status == "active" && by_id.contains_key(&p.id) {
                members_by_group
                    .entry((p.epoch, p.slot))
                    .or_default()
                    .push(p);
            }
        }
        let groups = self.groups.iter().map(|g| {
            let members = members_by_group.get(&(g.epoch, g.slot)).map(Vec::as_slice).unwrap_or(&[]);
            let items = members.iter().take(1000).map(|p| {
                let c = by_id[&p.id];
                format!("{{\"id\":{},\"text\":{},\"source\":{}}}", p.id, json(&c.text), json(&c.source))
            }).collect::<Vec<_>>().join(",");
            format!("{{\"epoch\":{},\"slot\":{},\"topic\":{},\"created\":{},\"count\":{},\"items\":[{}]}}", g.epoch, g.slot, json(&g.topic), g.created, members.len(), items)
        }).collect::<Vec<_>>().join(",");
        let holes = self
            .holes
            .iter()
            .map(|h| {
                format!(
                    "{{\"epoch\":{},\"count\":{},\"created\":{}}}",
                    h.epoch, h.count, h.created
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let review = self
            .particles
            .iter()
            .filter(|p| p.status != "active")
            .map(|p| {
                let chunk = by_id.get(&p.id);
                format!(
                    "{{\"id\":{},\"status\":{},\"reason\":{},\"text\":{},\"source\":{}}}",
                    p.id,
                    json(&p.status),
                    json(&p.reason),
                    json(chunk.map(|c| c.text.as_str()).unwrap_or("")),
                    json(chunk.map(|c| c.source.as_str()).unwrap_or(""))
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let creator = env::var("FIBU_CREATOR").unwrap_or_else(|_| "Yaser Ahmmed Ratul".into());
        format!("{{\"identity\":\"FibU\",\"creator\":{},\"total\":{},\"galaxies\":[{}],\"blackholes\":[{}],\"review\":[{}]}}", json(&creator), self.particles.len(), groups, holes, review)
    }
}

struct Lock(PathBuf);
impl Lock {
    fn acquire(p: &PathBuf) -> Result<Self, String> {
        let mut name = p.as_os_str().to_os_string();
        name.push(".lock");
        let name = PathBuf::from(name);
        for _ in 0..40 {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&name)
            {
                Ok(mut f) => {
                    let _ = writeln!(f, "{}", std::process::id());
                    return Ok(Self(name));
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    std::thread::sleep(Duration::from_millis(50))
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        Err(format!(
            "cosmos busy; if no FibU process is running, inspect {}",
            name.display()
        ))
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn update(cfg: &Config) -> Result<(usize, String), String> {
    let p = path();
    let _lock = Lock::acquire(&p)?;
    let mut state = Cosmos::load(&p)?;
    let data = DataCloud::load(&cfg.data_path);
    let added = state.sync(&data)?;
    if added > 0 {
        state.save(&p)?;
    }
    Ok((added, state.snapshot(&data)))
}

pub(crate) fn terminal_galaxies(
    cfg: &Config,
) -> Result<(Vec<crate::terminal_space::Galaxy>, usize), String> {
    use crate::terminal_space::{Galaxy, Planet, SolarSystem};
    let p = path();
    let _lock = Lock::acquire(&p)?;
    let mut state = Cosmos::load(&p)?;
    let data = DataCloud::load(&cfg.data_path);
    if state.sync(&data)? > 0 {
        state.save(&p)?;
    }
    let chunks: HashMap<_, _> = data.chunks.iter().map(|c| (c.id, c)).collect();
    let mut planets_by_group: HashMap<(u64, u8), Vec<Planet>> = HashMap::new();
    for p in state.particles.iter().filter(|p| p.status == "active") {
        if let Some(c) = chunks.get(&p.id) {
            planets_by_group
                .entry((p.epoch, p.slot))
                .or_default()
                .push(Planet {
                    key: format!("text:{}", p.id),
                    kind: "text",
                    label: c.text.clone(),
                    source: c.source.clone(),
                    dynamic: c.tags.iter().any(|t| {
                        t.eq_ignore_ascii_case("dynamic") || t.eq_ignore_ascii_case("live")
                    }) || c.source.starts_with("live:")
                        || c.source.starts_with("dynamic:"),
                });
        }
    }
    let mut galaxies: Vec<Galaxy> = Vec::new();
    for group in &state.groups {
        let planets = planets_by_group
            .remove(&(group.epoch, group.slot))
            .unwrap_or_default();
        if planets.is_empty() {
            continue;
        }
        if !galaxies.iter().any(|g| g.key == group.epoch) {
            galaxies.push(Galaxy {
                key: group.epoch,
                name: format!("Formation {}", group.epoch),
                systems: Vec::new(),
            });
        }
        let galaxy = galaxies.iter_mut().find(|g| g.key == group.epoch).unwrap();
        galaxy.systems.push(SolarSystem {
            key: format!("{}:{}", group.epoch, group.slot),
            name: group.topic.clone(),
            planets,
        });
    }
    Ok((galaxies, state.holes.len()))
}
fn change(cfg: &Config, id: u64, action: &str, reason: &str) -> Result<(), String> {
    let p = path();
    let _lock = Lock::acquire(&p)?;
    let mut state = Cosmos::load(&p)?;
    if action == "restore" && state.particles.iter().any(|x| x.id == id && x.slot == 0) {
        let data = DataCloud::load(&cfg.data_path);
        let chunk = data
            .chunks
            .iter()
            .find(|c| c.id == id)
            .ok_or("original chunk missing")?;
        let (epoch, slot) = state.new_group(topic(&chunk.text));
        let x = state
            .particles
            .iter_mut()
            .find(|x| x.id == id)
            .ok_or("unknown particle")?;
        x.epoch = epoch;
        x.slot = slot;
    }
    let x = state
        .particles
        .iter_mut()
        .find(|x| x.id == id)
        .ok_or("unknown particle; run cosmos sync first")?;
    if action == "restore" {
        x.status = "active".into();
        x.reason.clear();
    } else {
        x.status = "pending".into();
        x.reason = reason.into();
    }
    state.save(&p)
}
fn reserve_discovery() -> Result<Option<u64>, String> {
    let p = path();
    let _lock = Lock::acquire(&p)?;
    let mut state = Cosmos::load(&p)?;
    let time = now();
    if state.last_discovery != 0 && time.saturating_sub(state.last_discovery) < 60 {
        return Ok(None);
    }
    let cursor = state.cursor;
    state.cursor = state.cursor.wrapping_add(1);
    state.last_discovery = time;
    state.save(&p)?;
    Ok(Some(cursor))
}
fn page(snapshot: &str, live: bool) -> String {
    include_str!("../assets/cosmos.html")
        .replace("__FIBU_SNAPSHOT__", snapshot)
        .replace("__FIBU_LIVE__", if live { "true" } else { "false" })
}
fn serve(cfg: &Config, port: u16) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    println!("FibU cosmos: http://127.0.0.1:{port} (Ctrl+C to stop)");
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { continue };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        let mut buf = [0u8; 2048];
        let Ok(n) = stream.read(&mut buf) else {
            continue;
        };
        let request = String::from_utf8_lossy(&buf[..n]);
        let line = request.lines().next().unwrap_or("");
        let route = line
            .split_whitespace()
            .nth(1)
            .unwrap_or("")
            .split('?')
            .next()
            .unwrap_or("");
        let (status, mime, body) = if !line.starts_with("GET ") {
            ("405 Method Not Allowed", "text/plain", "GET only".into())
        } else if route == "/" || route == "/state" {
            match update(cfg) {
                Ok((_, snapshot)) if route == "/" => {
                    ("200 OK", "text/html; charset=utf-8", page(&snapshot, true))
                }
                Ok((_, snapshot)) => ("200 OK", "application/json; charset=utf-8", snapshot),
                Err(e) => ("500 Internal Server Error", "text/plain", e),
            }
        } else {
            ("404 Not Found", "text/plain", "Not found".into())
        };
        let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n", body.len());
        let _ = stream.write_all(body.as_bytes());
    }
    Ok(())
}
const SEEDS: &[&str] = &[
    "https://www.gutenberg.org/cache/epub/944/pg944.txt",
    "https://www.gutenberg.org/cache/epub/10341/pg10341.txt",
    "https://www.gutenberg.org/cache/epub/11/pg11.txt",
];
pub fn command(cfg: &Config, args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("sync") => {
            let (n, _) = update(cfg)?;
            println!("cosmos: {n} particles indexed");
        }
        Some("seed") => {
            let mut h = Harness::load(&cfg.harness_path);
            for url in SEEDS {
                println!(
                    "{} {url}",
                    if h.register(SourceKind::Url, url) {
                        "registered"
                    } else {
                        "already registered"
                    }
                );
            }
        }
        Some("explore") => {
            let (mut cycles, mut interval) = (1u64, 60000u64);
            let mut discovery = true;
            let mut i = 1;
            while i < args.len() {
                if args[i] == "--registered-only" {
                    discovery = false;
                    i += 1;
                    continue;
                }
                let n = args
                    .get(i + 1)
                    .and_then(|x| x.parse::<u64>().ok())
                    .ok_or("expected numeric option")?;
                match args[i].as_str() {
                    "--cycles" => cycles = n,
                    "--interval-ms" if n >= 1000 => interval = n,
                    _ => {
                        return Err(
                            "usage: cosmos explore [--cycles N] [--interval-ms N >=1000]".into(),
                        )
                    }
                }
                i += 2;
            }
            let mut done = 0u64;
            loop {
                let mut h = Harness::load(&cfg.harness_path);
                let mut data = DataCloud::load(&cfg.data_path);
                if discovery {
                    if let Some(cursor) = reserve_discovery()? {
                        match cosmos_discovery::run(cursor, &mut data) {
                            Ok(report) => println!("{report}"),
                            Err(error) => println!("discovery deferred: {error}"),
                        }
                    }
                }
                println!(
                    "{}",
                    research::step(&mut h, &mut data)
                        .unwrap_or_else(|| "explore: no sources due".into())
                );
                let (n, _) = update(cfg)?;
                println!("cosmos: {n} particles indexed");
                done = done.saturating_add(1);
                if cycles != 0 && done >= cycles {
                    break;
                }
                std::thread::sleep(Duration::from_millis(interval));
            }
        }
        Some("export") => {
            let dest = args.get(1).ok_or("usage: cosmos export <file.html>")?;
            let (_, snapshot) = update(cfg)?;
            fs::write(dest, page(&snapshot, false)).map_err(|e| e.to_string())?;
            println!("exported {dest}");
        }
        Some("serve") => {
            let port = match args.get(1).map(String::as_str) {
                None => 8765,
                Some("--port") => args
                    .get(2)
                    .and_then(|s| s.parse::<u16>().ok())
                    .filter(|p| *p != 0)
                    .ok_or("expected port 1..65535")?,
                _ => return Err("usage: cosmos serve [--port N]".into()),
            };
            serve(cfg, port)?;
        }
        Some("flag") | Some("restore") => {
            let id = args
                .get(1)
                .and_then(|s| s.parse::<u64>().ok())
                .ok_or("usage: cosmos flag <id> <reason> | restore <id>")?;
            let action = args[0].as_str();
            let reason = args.get(2..).unwrap_or_default().join(" ");
            if action == "flag" && reason.trim().is_empty() {
                return Err("flag requires a reason".into());
            }
            change(cfg, id, action, &reason)?;
            println!(
                "particle #{id}: {}",
                if action == "restore" {
                    "restored"
                } else {
                    "marked for review"
                }
            );
        }
        _ => return Err("usage: cosmos sync|seed|explore|serve|export|flag|restore".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Chunk;
    fn cloud(texts: &[&str]) -> DataCloud {
        let mut data = DataCloud::load("");
        data.chunks = texts
            .iter()
            .enumerate()
            .map(|(i, t)| Chunk {
                id: i as u64 + 1,
                text: t.to_string(),
                source: "test".into(),
                tags: vec![],
            })
            .collect();
        data
    }
    #[test]
    fn eleventh_group_quarantines_pending_and_starts_a_formation() {
        let mut c = Cosmos::default();
        for _ in 0..10 {
            c.new_group("Science");
        }
        c.particles.push(Particle {
            id: 1,
            fingerprint: "x".into(),
            epoch: 1,
            slot: 1,
            status: "pending".into(),
            reason: "review".into(),
        });
        assert_eq!(c.new_group("History"), (2, 1));
        assert_eq!(c.particles[0].status, "quarantine");
        assert_eq!(c.holes[0].count, 1);
        assert_eq!(c.groups.len(), 11);
    }
    #[test]
    fn duplicates_conflicts_and_invalid_text_are_reviewed() {
        let mut c = Cosmos::default();
        let data = cloud(&[
            "The ocean is warm today",
            "The ocean is not warm today",
            "The ocean is warm today!",
            "\u{fffd}\u{fffd}\u{fffd}",
        ]);
        assert_eq!(c.sync(&data).unwrap(), 4);
        assert_eq!(c.particles[0].status, "pending");
        assert_eq!(c.particles[1].status, "pending");
        assert_eq!(c.particles[2].status, "pending");
        assert_eq!(c.particles[3].status, "pending");
        assert_eq!(c.sync(&data).unwrap(), 0);
    }
    #[test]
    fn state_roundtrips_and_json_escapes_script_content() {
        let mut c = Cosmos::default();
        let data = cloud(&["History of ancient science <script>"]);
        c.sync(&data).unwrap();
        let p = env::temp_dir().join(format!(
            "fibu-cosmos-test-{}-{}.txt",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        c.save(&p).unwrap();
        let restored = Cosmos::load(&p).unwrap();
        assert_eq!(c.snapshot(&data), restored.snapshot(&data));
        assert!(!restored.snapshot(&data).contains("<script>"));
        fs::remove_file(p).unwrap();
    }
    #[test]
    fn topic_detection_and_changed_ids() {
        assert_eq!(topic("Quantum physics studies particles"), "Science");
        assert_eq!(topic("বাংলা ভাষা"), "Language");
        let mut c = Cosmos::default();
        c.sync(&cloud(&["Ancient history of an empire"])).unwrap();
        assert!(c.sync(&cloud(&["A different text entirely"])).is_err());
    }
    #[test]
    fn binary_payloads_do_not_create_galaxies() {
        let mut c = Cosmos::default();
        c.sync(&cloud(&["01010101010101010101010101010101"]))
            .unwrap();
        assert!(c.groups.is_empty());
        assert_eq!(c.particles[0].status, "pending");
        assert_eq!(c.particles[0].slot, 0);
    }
}
