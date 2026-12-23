//! Mind Cortex: independent continuous workers sharing one Uni-Mind.
#[path = "cortex_source.rs"]
mod source;
#[path = "cortex_unimind.rs"]
mod unimind;

use crate::{config::Config, data::DataCloud, research};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{
    collections::{HashMap, VecDeque},
    env, fs,
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};
use unimind::{hex, unhex, UniMind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Image,
    Video,
    Audio,
}
impl Kind {
    const ALL: [Self; 4] = [Self::Text, Self::Image, Self::Video, Self::Audio];
    fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == s)
    }
    fn index(self) -> usize {
        match self {
            Self::Text => 0,
            Self::Image => 1,
            Self::Video => 2,
            Self::Audio => 3,
        }
    }
    fn categories(self) -> usize {
        match self {
            Self::Text => 1,
            Self::Image | Self::Video => 3,
            Self::Audio => 2,
        }
    }
}
struct Candidate {
    kind: Kind,
    title: String,
    source: String,
    license: String,
    license_url: String,
    artist: String,
    download: Option<String>,
    text: Option<Vec<u8>>,
}
fn root() -> PathBuf {
    env::var_os("FIBU_CORTEX_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| "fibu-cortex".into())
}

pub(crate) fn terminal_galaxy() -> Result<Option<crate::terminal_space::Galaxy>, String> {
    use crate::terminal_space::{Galaxy, Planet, SolarSystem};
    let root = root();
    if !root.join("index.tsv").exists() {
        return Ok(None);
    }
    let mind = UniMind::open(&root)?;
    let mut systems = Vec::new();
    for kind in [Kind::Image, Kind::Video, Kind::Audio] {
        let planets: Vec<_> = mind
            .records
            .iter()
            .filter(|r| r.kind == kind && r.status == "accepted")
            .map(|r| Planet {
                key: format!("media:{}", r.hash),
                kind: kind.name(),
                label: r.title.clone(),
                source: r.source.clone(),
                dynamic: matches!(kind, Kind::Video | Kind::Audio),
            })
            .collect();
        if !planets.is_empty() {
            systems.push(SolarSystem {
                key: format!("media:{}", kind.name()),
                name: kind.name().into(),
                planets,
            });
        }
    }
    Ok((!systems.is_empty()).then_some(Galaxy {
        key: u64::MAX,
        name: "Cortex media".into(),
        systems,
    }))
}
pub(crate) fn terminal_activity() -> usize {
    let root = root();
    if !running(&root) {
        return 0;
    }
    fs::read_to_string(root.join("workers.tsv"))
        .unwrap_or_default()
        .lines()
        .filter(|line| {
            line.split('|')
                .nth(2)
                .is_some_and(|phase| phase != "finished")
        })
        .count()
}
fn lock<T>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>, String> {
    m.lock().map_err(|_| "worker state poisoned".into())
}
struct RunLock(fs::File);
impl RunLock {
    fn acquire(root: &PathBuf) -> Result<Self, String> {
        Self::named(root, "run.lock")
    }
    fn named(root: &PathBuf, name: &str) -> Result<Self, String> {
        fs::create_dir_all(root).map_err(|e| e.to_string())?;
        let mut f = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join(name))
            .map_err(|e| e.to_string())?;
        f.try_lock()
            .map_err(|_| "another process holds the Cortex lock")?;
        f.set_len(0)
            .and_then(|_| writeln!(f, "{}", std::process::id()))
            .map_err(|e| e.to_string())?;
        Ok(Self(f))
    }
}
impl Drop for RunLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

#[derive(Default)]
struct Scheduler {
    next: [u64; 4],
    tokens: HashMap<(usize, usize), String>,
    last: Option<Instant>,
}
impl Scheduler {
    fn load(root: &PathBuf) -> Result<Self, String> {
        let text = match fs::read_to_string(root.join("cursor.tsv")) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut s = Self::default();
        for line in text.lines() {
            let f: Vec<_> = line.split('|').collect();
            match f.as_slice() {
                ["N", k, n] => {
                    let k: usize = k.parse().map_err(|_| "invalid cursor")?;
                    if k >= 4 {
                        return Err("invalid cursor kind".into());
                    }
                    s.next[k] = n.parse().map_err(|_| "invalid cursor")?;
                }
                ["T", k, c, t] => {
                    s.tokens.insert(
                        (
                            k.parse().map_err(|_| "invalid cursor")?,
                            c.parse().map_err(|_| "invalid cursor")?,
                        ),
                        unhex(t)?,
                    );
                }
                _ => return Err("invalid Cortex cursor file".into()),
            }
        }
        Ok(s)
    }
    fn save(&self, root: &PathBuf) -> Result<(), String> {
        let mut lines: Vec<_> = self
            .next
            .iter()
            .enumerate()
            .map(|(k, n)| format!("N|{k}|{n}"))
            .collect();
        for ((k, c), t) in &self.tokens {
            lines.push(format!("T|{k}|{c}|{}", hex(t)));
        }
        let tmp = root.join("cursor.tmp");
        fs::write(&tmp, lines.join("\n"))
            .and_then(|_| fs::rename(tmp, root.join("cursor.tsv")))
            .map_err(|e| e.to_string())
    }
    fn discover(
        &mut self,
        root: &PathBuf,
        kind: Kind,
        gap: Duration,
        max: u64,
    ) -> Result<Option<Candidate>, String> {
        if let Some(last) = self.last {
            if let Some(wait) = gap.checked_sub(last.elapsed()) {
                thread::sleep(wait);
            }
        }
        self.last = Some(Instant::now());
        let k = kind.index();
        let cursor = self.next[k];
        let category = (cursor % kind.categories() as u64) as usize;
        let token = self.tokens.get(&(k, category)).map(String::as_str);
        let result = source::discover(kind, cursor, token, max);
        self.next[k] = cursor.wrapping_add(1);
        if let Ok((_, next)) = &result {
            if let Some(t) = next {
                self.tokens.insert((k, category), t.clone());
            } else {
                self.tokens.remove(&(k, category));
            }
        }
        self.save(root)?;
        result.map(|(c, _)| c)
    }
}
struct Shared {
    mind: UniMind,
    data: DataCloud,
}
struct Worker {
    kind: Kind,
    phase: &'static str,
    cycles: u64,
}
struct Telemetry {
    root: PathBuf,
    workers: Vec<Worker>,
}
impl Telemetry {
    fn new(root: &PathBuf, counts: [usize; 4]) -> Self {
        let workers = Kind::ALL
            .into_iter()
            .flat_map(|kind| {
                (0..counts[kind.index()]).map(move |_| Worker {
                    kind,
                    phase: "queued",
                    cycles: 0,
                })
            })
            .collect();
        Self {
            root: root.clone(),
            workers,
        }
    }
    fn mark(&mut self, id: usize, kind: Kind, phase: &'static str, cycles: u64) {
        self.workers[id] = Worker {
            kind,
            phase,
            cycles,
        };
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let body = self
            .workers
            .iter()
            .enumerate()
            .map(|(i, w)| format!("{i}|{}|{}|{}|{time}", w.kind.name(), w.phase, w.cycles))
            .collect::<Vec<_>>()
            .join("\n");
        let tmp = self.root.join("workers.tmp");
        if let Err(e) =
            fs::write(&tmp, body).and_then(|_| fs::rename(tmp, self.root.join("workers.tsv")))
        {
            eprintln!("worker telemetry: {e}");
        }
    }
}
fn mark(t: &Mutex<Telemetry>, id: usize, kind: Kind, phase: &'static str, cycles: u64) {
    if let Ok(mut t) = t.lock() {
        t.mark(id, kind, phase, cycles);
    }
}
fn running(root: &PathBuf) -> bool {
    let Ok(f) = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(root.join("run.lock"))
    else {
        return false;
    };
    match f.try_lock() {
        Ok(()) => {
            let _ = f.unlock();
            false
        }
        Err(fs::TryLockError::WouldBlock) => true,
        Err(_) => false,
    }
}
fn show_workers(root: &PathBuf) -> Result<bool, String> {
    if !running(root) {
        println!("Mind Cortex workers stopped");
        return Ok(false);
    }
    let body = match fs::read_to_string(root.join("workers.tsv")) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            println!("Mind Cortex workers starting");
            return Ok(true);
        }
        Err(e) => return Err(e.to_string()),
    };
    println!("Mind Cortex workers · live");
    for line in body.lines() {
        let f: Vec<_> = line.split('|').collect();
        if f.len() == 5 {
            println!("  #{} {} · {} · {} cycles", f[0], f[1], f[2], f[3]);
        }
    }
    Ok(true)
}
#[derive(Clone)]
struct Options {
    counts: [usize; 4],
    cycles: u64,
    interval: Duration,
    gap: Duration,
    max: u64,
    adaptive: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            counts: [10, 10, 6, 3],
            cycles: 0,
            interval: Duration::from_secs(60),
            gap: Duration::from_millis(1500),
            max: 16 * 1024 * 1024,
            adaptive: true,
        }
    }
}
impl Options {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut o = Self::default();
        let mut i = 0;
        while i < args.len() {
            let n: u64 = args
                .get(i + 1)
                .ok_or("missing option value")?
                .parse()
                .map_err(|_| "expected numeric option")?;
            match args[i].as_str() {
                "--text" | "--image" | "--video" | "--audio" => {
                    let kind = Kind::parse(&args[i][2..]).ok_or("unknown kind")?;
                    if n > 32 {
                        return Err("at most 32 workers per kind".into());
                    }
                    o.counts[kind.index()] = n as usize;
                }
                "--cycles" => o.cycles = n,
                "--adaptive" if n <= 1 => o.adaptive = n == 1,
                "--interval-ms" if n >= 1000 => o.interval = Duration::from_millis(n),
                "--gap-ms" if n >= 1000 => o.gap = Duration::from_millis(n),
                "--max-mib" if (1..=128).contains(&n) => o.max = n * 1024 * 1024,
                _ => return Err("invalid option or value; see docs/MIND_CORTEX.md".into()),
            }
            i += 2;
        }
        if o.counts.iter().sum::<usize>() == 0 || o.counts.iter().sum::<usize>() > 64 {
            return Err("choose 1 to 64 total workers".into());
        }
        Ok(o)
    }
}
struct Allocation {
    active: [usize; 4],
    enabled: [bool; 4],
    recent: [VecDeque<bool>; 4],
    ratings: [(u64, u64); 4],
}
impl Allocation {
    fn new(counts: [usize; 4]) -> Self {
        Self {
            active: counts,
            enabled: counts.map(|n| n > 0),
            recent: std::array::from_fn(|_| VecDeque::new()),
            ratings: [(0, 0); 4],
        }
    }
    fn refresh_ratings(&mut self, root: &PathBuf) -> Result<(), String> {
        let ratings = Ratings::load(root)?;
        self.ratings = [(0, 0); 4];
        for (kind, good) in ratings.0.values() {
            let entry = &mut self.ratings[kind.index()];
            if *good {
                entry.0 += 1;
            } else {
                entry.1 += 1;
            }
        }
        Ok(())
    }
    fn finish(&mut self, kind: Kind, accepted: bool, may_move: bool) -> Kind {
        let k = kind.index();
        let q = &mut self.recent[k];
        q.push_back(accepted);
        if q.len() > 32 {
            q.pop_front();
        }
        if !may_move || self.active[k] <= 1 || self.recent[k].len() < 8 {
            return kind;
        }
        let score = |i: usize| {
            let q = &self.recent[i];
            let yield_score =
                (q.iter().filter(|v| **v).count() as f64 + 2.0) / (q.len() as f64 + 4.0);
            let (good, bad) = self.ratings[i];
            let quality = (good as f64 + 2.0) / ((good + bad) as f64 + 4.0);
            0.6 * yield_score + 0.4 * quality
        };
        let mut best = k;
        for i in 0..4 {
            if self.enabled[i]
                && self.active[i] < 32
                && self.recent[i].len() >= 8
                && score(i) > score(best) + 0.20
            {
                best = i;
            }
        }
        if best != k {
            self.active[k] -= 1;
            self.active[best] += 1;
            Kind::ALL[best]
        } else {
            kind
        }
    }
}
#[derive(Default)]
struct Ratings(HashMap<String, (Kind, bool)>);
impl Ratings {
    fn load(root: &PathBuf) -> Result<Self, String> {
        let body = match fs::read_to_string(root.join("ratings.tsv")) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut ratings = Self::default();
        for line in body.lines() {
            let f: Vec<_> = line.split('|').collect();
            if f.len() != 3 {
                return Err("invalid Cortex rating".into());
            }
            let kind = Kind::parse(f[1]).ok_or("invalid rating kind")?;
            let good = match f[2] {
                "good" => true,
                "bad" => false,
                _ => return Err("invalid rating".into()),
            };
            ratings.0.insert(f[0].into(), (kind, good));
        }
        Ok(ratings)
    }
    fn save(&self, root: &PathBuf) -> Result<(), String> {
        let body = self
            .0
            .iter()
            .map(|(hash, (kind, good))| {
                format!(
                    "{hash}|{}|{}",
                    kind.name(),
                    if *good { "good" } else { "bad" }
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let tmp = root.join("ratings.tmp");
        fs::write(&tmp, body)
            .and_then(|_| fs::rename(tmp, root.join("ratings.tsv")))
            .map_err(|e| e.to_string())
    }
}
fn work(
    kind: Kind,
    id: usize,
    root: &PathBuf,
    o: &Options,
    scheduler: &Mutex<Scheduler>,
    shared: &Mutex<Shared>,
    telemetry: &Mutex<Telemetry>,
    cycles: u64,
) -> Result<String, String> {
    let Some(candidate) = lock(scheduler)?.discover(root, kind, o.gap, o.max)? else {
        return Ok("no eligible item".into());
    };
    if lock(shared)?.mind.has_source(&candidate.source) {
        return Ok("source already indexed".into());
    }
    mark(telemetry, id, kind, "collecting", cycles);
    let bytes = if let Some(text) = &candidate.text {
        text.clone()
    } else {
        source::download(
            candidate.download.as_deref().ok_or("missing download")?,
            o.max,
        )?
    };
    let temp = root.join(format!("worker-{id}.tmp"));
    mark(telemetry, id, kind, "analyzing", cycles);
    let feature = unimind::feature(kind, &bytes, &temp);
    let exact_only = !feature.available();
    let mut state = lock(shared)?;
    let result = state.mind.insert(&candidate, &bytes, feature)?;
    if kind == Kind::Text && result.starts_with("accepted ") {
        let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
        let pieces = research::chunks(text);
        let (a, d, v) = research::ingest(&pieces, &candidate.source, &mut state.data);
        Ok(format!(
            "{result} · cloud {a} added, {d} duplicates, {v} denied · {}",
            candidate.title
        ))
    } else {
        Ok(format!(
            "{result} · {}{}",
            candidate.title,
            if exact_only {
                " · exact matching only"
            } else {
                ""
            }
        ))
    }
}
fn run(cfg: &Config, args: &[String]) -> Result<(), String> {
    let o = Options::parse(args)?;
    let root = root();
    let _guard = RunLock::acquire(&root)?;
    let scheduler = Arc::new(Mutex::new(Scheduler::load(&root)?));
    let shared = Arc::new(Mutex::new(Shared {
        mind: UniMind::open(&root)?,
        data: DataCloud::load(&cfg.data_path),
    }));
    let allocation = Arc::new(Mutex::new(Allocation::new(o.counts)));
    let telemetry = Arc::new(Mutex::new(Telemetry::new(&root, o.counts)));
    println!(
        "Mind Cortex live · text {} · image {} · video {} · audio {} · Ctrl+C to stop",
        o.counts[0], o.counts[1], o.counts[2], o.counts[3]
    );
    if std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_err()
    {
        eprintln!("ffmpeg unavailable · media uses exact matching only");
    }
    let mut handles = Vec::new();
    let mut id = 0;
    for kind in Kind::ALL {
        for _ in 0..o.counts[kind.index()] {
            let scheduler = Arc::clone(&scheduler);
            let shared = Arc::clone(&shared);
            let root = root.clone();
            let o = o.clone();
            let allocation = Arc::clone(&allocation);
            let telemetry = Arc::clone(&telemetry);
            let worker_id = id;
            id += 1;
            handles.push(thread::spawn(move || {
                let mut cycle = 0u64;
                let mut current = kind;
                let mut since_move = 0u64;
                loop {
                    mark(&telemetry, worker_id, current, "discovering", cycle);
                    let accepted = match work(
                        current, worker_id, &root, &o, &scheduler, &shared, &telemetry, cycle,
                    ) {
                        Ok(report) => {
                            let accepted = report.starts_with("accepted ");
                            println!("[{}:{worker_id}] {report}", current.name());
                            accepted
                        }
                        Err(e) => {
                            eprintln!("[{}:{worker_id}] {e}", current.name());
                            false
                        }
                    };
                    cycle = cycle.saturating_add(1);
                    since_move = since_move.saturating_add(1);
                    if o.adaptive && o.cycles == 0 {
                        if let Ok(mut pool) = allocation.lock() {
                            let _ = pool.refresh_ratings(&root);
                            let next = pool.finish(current, accepted, since_move >= 8);
                            if next != current {
                                println!(
                                    "[worker {worker_id}] {} → {}",
                                    current.name(),
                                    next.name()
                                );
                                current = next;
                                since_move = 0;
                            }
                        }
                    }
                    if o.cycles != 0 && cycle >= o.cycles {
                        mark(&telemetry, worker_id, current, "finished", cycle);
                        break;
                    }
                    mark(&telemetry, worker_id, current, "waiting", cycle);
                    thread::sleep(o.interval);
                }
            }));
        }
    }
    for h in handles {
        h.join().map_err(|_| "Cortex worker stopped unexpectedly")?;
    }
    Ok(())
}
pub fn command(cfg: &Config, args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("run") => run(cfg, &args[1..]),
        Some("status") | Some("review") => {
            let mind = UniMind::open(&root())?;
            if args[0] == "status" {
                for k in Kind::ALL {
                    let count = |status: &str| mind.records.iter().filter(|r| r.kind == k && r.status == status).count();
                    println!("{} · accepted {} · review {} · duplicates {}", k.name(), count("accepted"), count("review"), count("duplicate"));
                }
                println!("store: {}", mind.root.display());
                show_workers(&mind.root)?;
            } else {
                for r in mind.records.iter().filter(|r| r.status == "review") {
                    println!("{} · {} · {} · similar {} · {}", r.hash, r.kind.name(), r.title, r.related, r.source);
                }
            }
            Ok(())
        }
        Some("watch") => {
            let root = root();
            loop {
                if !show_workers(&root)? { break; }
                thread::sleep(Duration::from_secs(2));
            }
            Ok(())
        }
        Some("rate") => {
            let hash = args.get(1).ok_or("usage: cortex rate <hash> good|bad")?;
            let good = match args.get(2).map(String::as_str) {
                Some("good") => true, Some("bad") => false, _ => return Err("usage: cortex rate <hash> good|bad".into()),
            };
            let root = root();
            let mind = UniMind::open(&root)?;
            let record = mind.records.iter().find(|r| &r.hash == hash).ok_or("unknown content hash")?;
            let _guard = RunLock::named(&root, "ratings.lock")?;
            let mut ratings = Ratings::load(&root)?;
            ratings.0.insert(hash.clone(), (record.kind, good));
            ratings.save(&root)?;
            println!("rating saved for {hash}; continuous scheduling uses reviewed quality");
            Ok(())
        }
        Some("accept") => {
            let hash = args.get(1).ok_or("usage: cortex accept <hash>")?;
            let root = root(); let _guard = RunLock::acquire(&root)?;
            UniMind::open(&root)?.accept(hash)?;
            println!("accepted {hash}; run cortex ingest to import accepted text"); Ok(())
        }
        Some("show") | Some("export") => {
            let hash = args.get(1).ok_or("usage: cortex show <hash> | export <hash> <file>")?;
            let mind = UniMind::open(&root())?;
            let r = mind.records.iter().find(|r| &r.hash == hash).ok_or("unknown content hash")?;
            let credits = format!("Title: {}\nCreator: {}\nSource: {}\nLicense: {}\nLicense URL: {}\nStatus: {}\n",
                r.title, r.artist, r.source, r.license, r.license_url, r.status);
            if args[0] == "show" {
                print!("{credits}Blob: {}\n", mind.blob(hash).display());
            } else {
                let dest = PathBuf::from(args.get(2).ok_or("usage: cortex export <hash> <file>")?);
                let mut credit_path = dest.as_os_str().to_os_string(); credit_path.push(".credits.txt");
                let credit_path = PathBuf::from(credit_path);
                let mut output = fs::OpenOptions::new().write(true).create_new(true).open(&dest).map_err(|e| e.to_string())?;
                let mut credit = match fs::OpenOptions::new().write(true).create_new(true).open(&credit_path) {
                    Ok(f) => f, Err(e) => { drop(output); let _ = fs::remove_file(&dest); return Err(e.to_string()); }
                };
                let result = fs::File::open(mind.blob(hash)).and_then(|mut input| std::io::copy(&mut input, &mut output))
                    .and_then(|_| credit.write_all(credits.as_bytes()));
                if let Err(e) = result {
                    drop(output); drop(credit); let _ = fs::remove_file(&dest); let _ = fs::remove_file(&credit_path);
                    return Err(e.to_string());
                }
                println!("exported {} with attribution", dest.display());
            }
            Ok(())
        }
        Some("ingest") => {
            let root = root(); let _guard = RunLock::acquire(&root)?;
            let mind = UniMind::open(&root)?; let mut data = DataCloud::load(&cfg.data_path);
            let (mut added, mut dup, mut denied) = (0,0,0);
            for r in mind.records.iter().filter(|r| r.kind == Kind::Text && r.status == "accepted") {
                let text = fs::read_to_string(mind.blob(&r.hash)).map_err(|e| e.to_string())?;
                let (a,d,v) = research::ingest(&research::chunks(&text), &r.source, &mut data);
                added += a; dup += d; denied += v;
            }
            println!("cloud {added} added, {dup} duplicates, {denied} denied"); Ok(())
        }
        _ => Err("usage: cortex run [options] | status | watch | review | accept <hash> | rate <hash> good|bad | ingest | show <hash> | export <hash> <file>".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn options_validate_worker_limits() {
        let o = Options::parse(&["--text".into(), "2".into(), "--adaptive".into(), "0".into()])
            .unwrap();
        assert_eq!(o.counts, [2, 10, 6, 3]);
        assert!(!o.adaptive);
        assert!(Options::parse(&["--text".into(), "33".into()]).is_err());
        assert!(Options::parse(&["--gap-ms".into(), "1".into()]).is_err());
    }
    #[test]
    fn allocation_moves_only_after_evidence_and_preserves_enabled_roles() {
        let mut p = Allocation::new([3, 2, 0, 1]);
        for _ in 0..8 {
            p.finish(Kind::Text, false, false);
            p.finish(Kind::Image, true, false);
        }
        assert_eq!(p.finish(Kind::Text, false, true), Kind::Image);
        assert_eq!(p.active, [2, 3, 0, 1]);
        assert_eq!(p.finish(Kind::Audio, false, true), Kind::Audio);
        assert_eq!(p.active.iter().sum::<usize>(), 6);
    }
    #[test]
    fn reviewed_quality_influences_allocation() {
        let mut p = Allocation::new([2, 2, 0, 0]);
        for _ in 0..8 {
            p.finish(Kind::Text, true, false);
            p.finish(Kind::Image, true, false);
        }
        p.ratings[0] = (0, 12);
        p.ratings[1] = (12, 0);
        assert_eq!(p.finish(Kind::Text, true, true), Kind::Image);
    }
}
