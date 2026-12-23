//! Model-independent, persistent heartbeat for FibU.
//! Each tick performs at most one local observation or retrieval experiment.
use crate::life_feedback::Feedback;
use crate::life_learning::Learning;
use crate::{
    config::Config, data::DataCloud, galaxy::Galaxy, learn::RuleEngine, memory::Memory,
    r#void::VoidState,
};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Action {
    Start,
    Observe,
    Experiment,
    Rest,
    Reflect,
}

impl Action {
    fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Observe => "observe",
            Self::Experiment => "experiment",
            Self::Rest => "rest",
            Self::Reflect => "reflect",
        }
    }
    fn parse(s: &str) -> Result<Self, String> {
        match s {
            "start" => Ok(Self::Start),
            "observe" => Ok(Self::Observe),
            "experiment" => Ok(Self::Experiment),
            "rest" => Ok(Self::Rest),
            "reflect" => Ok(Self::Reflect),
            _ => Err("invalid life action".into()),
        }
    }
}

#[derive(Debug, Clone)]
struct Life {
    ticks: u64,
    paused: bool,
    energy: u64,
    curiosity: u64,
    mood: u64,
    observations: u64,
    experiments: u64,
    successes: u64,
    rests: u64,
    reflections: u64,
    cursor: u64,
    inventory: [u64; 5],
    action: Action,
    last_hit: Option<bool>,
    updated: u64,
    learning: Learning,
    feedback: Feedback,
}

impl Default for Life {
    fn default() -> Self {
        Self {
            ticks: 0,
            paused: false,
            energy: 100,
            curiosity: 60,
            mood: 50,
            observations: 0,
            experiments: 0,
            successes: 0,
            rests: 0,
            reflections: 0,
            cursor: 0,
            inventory: [0; 5],
            action: Action::Start,
            last_hit: None,
            updated: 0,
            learning: Learning::default(),
            feedback: Feedback::default(),
        }
    }
}

impl Life {
    fn encode(&self) -> String {
        let mut body = format!("version=3\nticks={}\npaused={}\nenergy={}\ncuriosity={}\nmood={}\nobservations={}\nexperiments={}\nsuccesses={}\nrests={}\nreflections={}\ncursor={}\ninventory={},{},{},{},{}\naction={}\nlast_hit={}\nupdated={}\n",
            self.ticks, self.paused, self.energy, self.curiosity, self.mood,
            self.observations, self.experiments, self.successes, self.rests, self.reflections,
            self.cursor, self.inventory[0], self.inventory[1], self.inventory[2],
            self.inventory[3], self.inventory[4], self.action.name(),
            self.last_hit.map(|v| if v { "hit" } else { "miss" }).unwrap_or("none"), self.updated);
        body.push_str(&format!("learning={}\n", self.learning.encode()));
        body.push_str(&format!("feedback={}\n", self.feedback.encode()));
        body
    }

    fn decode(body: &str) -> Result<Self, String> {
        let fields: HashMap<_, _> = body
            .lines()
            .filter_map(|line| line.split_once('='))
            .collect();
        let field = |key: &str| {
            fields
                .get(key)
                .copied()
                .ok_or_else(|| format!("missing life field {key}"))
        };
        let number = |key: &str| {
            field(key)?
                .parse::<u64>()
                .map_err(|_| format!("invalid life field {key}"))
        };
        let version = field("version")?;
        if version != "1" && version != "2" && version != "3" {
            return Err("unsupported life state version".into());
        }
        let learning = if version == "1" {
            Learning::default()
        } else {
            Learning::decode(field("learning")?)?
        };
        let feedback = if version == "3" {
            Feedback::decode(field("feedback")?)?
        } else {
            Feedback::default()
        };
        let inventory: Vec<u64> = field("inventory")?
            .split(',')
            .map(|v| {
                v.parse::<u64>()
                    .map_err(|_| "invalid life inventory".to_string())
            })
            .collect::<Result<_, _>>()?;
        let inventory: [u64; 5] = inventory.try_into().map_err(|_| "invalid life inventory")?;
        let energy = number("energy")?;
        let curiosity = number("curiosity")?;
        let mood = number("mood")?;
        if energy > 100 || curiosity > 100 || mood > 100 {
            return Err("invalid life state range".into());
        }
        let paused = field("paused")?
            .parse::<bool>()
            .map_err(|_| "invalid life pause state")?;
        let last_hit = match field("last_hit")? {
            "hit" => Some(true),
            "miss" => Some(false),
            "none" => None,
            _ => return Err("invalid life experiment result".into()),
        };
        Ok(Self {
            ticks: number("ticks")?,
            paused,
            energy,
            curiosity,
            mood,
            observations: number("observations")?,
            experiments: number("experiments")?,
            successes: number("successes")?,
            rests: number("rests")?,
            reflections: number("reflections")?,
            cursor: number("cursor")?,
            inventory,
            action: Action::parse(field("action")?)?,
            last_hit,
            updated: number("updated")?,
            learning,
            feedback,
        })
    }

    fn load(path: &Path) -> Result<Self, String> {
        match fs::read_to_string(path) {
            Ok(body) => Self::decode(&body),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("cannot read {}: {e}", path.display())),
        }
    }

    fn save(&self, path: &Path) -> Result<(), String> {
        let tmp = suffix(path, &format!(".{}.tmp", std::process::id()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| format!("cannot create {}: {e}", tmp.display()))?;
        let result = (|| -> std::io::Result<()> {
            use std::io::Write;
            file.write_all(self.encode().as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result.map_err(|e| format!("cannot save {}: {e}", path.display()))
    }

    fn status(&self) -> String {
        format!("life: {} · ticks {} · energy {}/100 · curiosity {}/100 · simulated mood {}/100\n  observations {} · experiments {} ({} hits) · rests {} · reflections {}\n  inventory [data,rules,memory,planets,void]={:?} · last {} · updated unix {}\n  {}\n  {}",
            if self.paused { "paused" } else { "ready" }, self.ticks, self.energy, self.curiosity,
            self.mood, self.observations, self.experiments, self.successes, self.rests,
            self.reflections, self.inventory, self.action.name(), self.updated, self.learning.report(), self.feedback.report())
    }

    fn tick(&mut self, inventory: [u64; 5], data: &DataCloud) -> String {
        self.last_hit = None;
        let rest_threshold = if self.mood < 30 { 30 } else { 20 };
        self.action = if self.energy <= rest_threshold {
            Action::Rest
        } else if self.ticks == 0 || self.inventory != inventory {
            Action::Observe
        } else if data.chunks.len() >= 2 && self.curiosity >= 25 {
            Action::Experiment
        } else {
            Action::Reflect
        };
        let detail = match self.action {
            Action::Observe => {
                self.observations += 1;
                self.inventory = inventory;
                self.curiosity = (self.curiosity + 10).min(100);
                "updated local inventory".to_string()
            }
            Action::Experiment => {
                // Retrieve a known chunk using a partial query. This measures lexical
                // retrieval on existing data, and does not establish factual truth.
                let index = (self.cursor % data.chunks.len() as u64) as usize;
                let target = &data.chunks[index];
                let strategy = self.learning.choose();
                let rank = crate::life_learning::trial(data, index, strategy);
                self.learning.record(strategy, rank);
                let hit = rank.is_some();
                self.cursor = self.cursor.wrapping_add(1);
                self.experiments += 1;
                self.last_hit = Some(hit);
                if hit {
                    self.successes += 1;
                    self.curiosity = self.curiosity.saturating_sub(3);
                    self.mood = (self.mood + 4).min(100);
                } else {
                    self.curiosity = (self.curiosity + 5).min(100);
                    self.mood = self.mood.saturating_sub(4);
                }
                format!(
                    "partial-query retrieval ({}) for chunk #{}: {}",
                    strategy.name(),
                    target.id,
                    if hit { "hit@3" } else { "miss@3" }
                )
            }
            Action::Rest => {
                self.rests += 1;
                self.energy = (self.energy + 30).min(100);
                "restored simulated energy".to_string()
            }
            Action::Reflect => {
                self.reflections += 1;
                self.curiosity = (self.curiosity + 2).min(100);
                "reviewed state and increased simulated curiosity".to_string()
            }
            Action::Start => unreachable!(),
        };
        if self.action != Action::Rest {
            self.energy = self.energy.saturating_sub(8);
        }
        self.ticks += 1;
        self.updated = crate::self_state::now_unix();
        format!(
            "heartbeat {} [{}] {detail} · energy {} · curiosity {} · mood {}",
            self.ticks,
            self.action.name(),
            self.energy,
            self.curiosity,
            self.mood
        )
    }
}

fn suffix(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(ending);
    PathBuf::from(name)
}

// Serialize writers across processes. The lock is held only during one tick.
struct Lock(PathBuf);
impl Lock {
    fn acquire(path: &Path) -> Result<Self, String> {
        let lock = suffix(path, ".lock");
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock)
            .map_err(|e| format!("cannot acquire {}: {e}", lock.display()))?;
        Ok(Self(lock))
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn inventory(cfg: &Config, data: &DataCloud) -> [u64; 5] {
    [
        data.chunks.len() as u64,
        RuleEngine::load(&cfg.rules_path).rules.len() as u64,
        Memory::load(&cfg.memory_path).entries.len() as u64,
        Galaxy::load(&cfg.galaxy_path).planet_count() as u64,
        VoidState::load(&cfg.void_path).cycles,
    ]
}

pub fn command(cfg: &Config, args: &[String]) -> Result<(), String> {
    let path = Path::new(&cfg.life_path);
    match args.first().map(String::as_str).unwrap_or("status") {
        "status" if args.len() <= 1 => println!("{}", Life::load(path)?.status()),
        "recall" if args.len() >= 2 => {
            let question = args[1..].join(" ");
            let life = Life::load(path)?;
            println!("{}", life.feedback.recall(&DataCloud::load(&cfg.data_path), &question));
        }
        "feedback" if args.len() >= 3 => {
            let id = args[1].trim_start_matches('#').parse::<u64>().map_err(|_| "invalid chunk id")?;
            let question = args[2..].join(" ");
            let _lock = Lock::acquire(path)?;
            let mut life = Life::load(path)?;
            let report = life.feedback.record(&DataCloud::load(&cfg.data_path), id, &question)?;
            life.save(path)?;
            println!("{report}");
        }
        "evaluate" => {
            let limit = match &args[1..] {
                [] => 100,
                [flag, n] if flag == "--limit" => n.parse::<usize>().ok()
                    .filter(|n| (1..=10_000).contains(n))
                    .ok_or("limit must be 1..10000")?,
                _ => return Err("usage: fibu life evaluate [--limit 1..10000]".into()),
            };
            let data = DataCloud::load(&cfg.data_path);
            println!("{}", crate::life_learning::evaluate(&data, limit));
        }
        "pause" | "resume" if args.len() == 1 => {
            let _lock = Lock::acquire(path)?;
            let mut life = Life::load(path)?;
            life.paused = args[0] == "pause";
            life.save(path)?;
            println!("{}", life.status());
        }
        "run" => {
            let (mut ticks, mut interval) = (10u64, 1000u64);
            let mut i = 1;
            while i < args.len() {
                let value = args.get(i + 1).and_then(|v| v.parse::<u64>().ok())
                    .ok_or("expected numeric value for life run option")?;
                match args[i].as_str() {
                    "--ticks" if (1..=1000).contains(&value) => ticks = value,
                    "--interval-ms" if value <= 60000 => interval = value,
                    _ => return Err("usage: life run [--ticks 1..1000] [--interval-ms 0..60000]".into()),
                }
                i += 2;
            }
            let mut cached_data = None;
            for tick in 0..ticks {
                {
                    let _lock = Lock::acquire(path)?;
                    let mut life = Life::load(path)?;
                    if life.paused { println!("life is paused; use fibu life resume"); break; }
                    let stamp = fs::metadata(&cfg.data_path).ok()
                        .map(|m| (m.len(), m.modified().ok()));
                    if cached_data.as_ref().map(|(s, _): &(_, DataCloud)| s != &stamp).unwrap_or(true) {
                        cached_data = Some((stamp, DataCloud::load(&cfg.data_path)));
                    }
                    let data = &cached_data.as_ref().unwrap().1;
                    let report = life.tick(inventory(cfg, &data), &data);
                    life.save(path)?;
                    println!("{report}");
                }
                if tick + 1 < ticks { std::thread::sleep(std::time::Duration::from_millis(interval)); }
            }
        }
        _ => return Err("usage: fibu life status | pause | resume | recall <question> | feedback <chunk-id> <question> | evaluate [--limit N] | run [--ticks 1..1000] [--interval-ms 0..60000]".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Chunk;

    fn cloud() -> DataCloud {
        let mut data = DataCloud::load("");
        data.chunks = vec![
            Chunk {
                id: 1,
                text: "Mars has a thin atmosphere".into(),
                source: "test".into(),
                tags: vec![],
            },
            Chunk {
                id: 2,
                text: "Venus has a dense atmosphere".into(),
                source: "test".into(),
                tags: vec![],
            },
        ];
        data
    }

    #[test]
    fn heartbeat_observes_experiments_and_rests() {
        let mut life = Life::default();
        let data = cloud();
        let inventory = [2, 0, 0, 0, 0];
        life.tick(inventory, &data);
        assert_eq!(life.action, Action::Observe);
        life.tick(inventory, &data);
        assert_eq!(life.action, Action::Experiment);
        assert_eq!(life.last_hit, Some(true));
        assert_eq!(life.successes, 1);
        life.energy = 10;
        life.tick(inventory, &data);
        assert_eq!(life.action, Action::Rest);
        assert_eq!(life.energy, 40);
        life.curiosity = 0;
        life.tick(inventory, &data);
        assert_eq!(life.action, Action::Reflect);
        life.tick([3, 0, 0, 0, 0], &data);
        assert_eq!(life.action, Action::Observe);
    }

    #[test]
    fn state_roundtrips_and_rejects_invalid_data() {
        let path = std::env::temp_dir().join(format!("fibu-life-test-{}.txt", std::process::id()));
        let _ = fs::remove_file(&path);
        let mut life = Life::default();
        life.tick([2, 0, 0, 0, 0], &cloud());
        life.paused = true;
        life.save(&path).unwrap();
        life.save(&path).unwrap();
        let restored = Life::load(&path).unwrap();
        assert!(restored.paused);
        assert_eq!(restored.ticks, 1);
        assert_eq!(restored.inventory, [2, 0, 0, 0, 0]);
        assert!(Life::decode("version=1").is_err());
        assert!(Life::decode(&life.encode().replace("energy=92", "energy=101")).is_err());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn version_one_state_migrates_without_losing_counters() {
        let life = Life {
            ticks: 12,
            experiments: 5,
            successes: 4,
            ..Life::default()
        };
        let old = life
            .encode()
            .replace("version=3", "version=1")
            .lines()
            .filter(|line| !line.starts_with("learning="))
            .collect::<Vec<_>>()
            .join("\n");
        let restored = Life::decode(&old).unwrap();
        assert_eq!(restored.ticks, 12);
        assert_eq!(restored.experiments, 5);
        assert_eq!(restored.learning.trials, [0, 0]);
        assert!(restored.encode().starts_with("version=3"));
    }

    #[test]
    fn version_two_preserves_synthetic_learning() {
        let mut life = Life::default();
        life.learning
            .record(crate::life_learning::Strategy::Spread, Some(1));
        let old = life
            .encode()
            .replace("version=3", "version=2")
            .lines()
            .filter(|line| !line.starts_with("feedback="))
            .collect::<Vec<_>>()
            .join("\n");
        let restored = Life::decode(&old).unwrap();
        assert_eq!(restored.learning.trials, [0, 1]);
        assert_eq!(restored.feedback.labels, 0);
    }

    #[test]
    fn writers_are_serialized() {
        let path =
            std::env::temp_dir().join(format!("fibu-life-lock-test-{}.txt", std::process::id()));
        let _ = fs::remove_file(suffix(&path, ".lock"));
        let lock = Lock::acquire(&path).unwrap();
        assert!(Lock::acquire(&path).is_err());
        drop(lock);
        assert!(Lock::acquire(&path).is_ok());
    }
}
