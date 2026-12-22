//! Galaxy Model — visual, lifecycle-based data organization.
//! See docs/GALAXY_MODEL.md for the full definitions this code implements.
//!
//! Binary base: everything is bits (0/1) packed into bytes.
//! Infinity: unbounded `extend()` while the galaxy is alive (Expanding).
//! Solar systems: dense clusters — a star (topic) with planets (chunks)
//! orbiting at distance = 1 - relevance.
//! Black hole: compression sink; absorbed data keeps only compressed
//! bytes + a fingerprint beyond the event horizon.
//! Life: Embryo -> Birth -> Expanding -> Mature (stop expanding)
//!       -> Collapsing -> TheEnd (massive black-hole pack, immutable).

use std::fs;
use std::path::{Path, PathBuf};

pub const DENSE_THRESHOLD: usize = 8;

// ---------- binary base (0, 1) ----------

/// Pack bits (each 0 or 1) into bytes, most-significant bit first.
pub fn pack_bits(bits: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for chunk in bits.chunks(8) {
        let mut byte = 0u8;
        for (i, b) in chunk.iter().enumerate() {
            if *b == 1 { byte |= 1 << (7 - i); }
        }
        out.push(byte);
    }
    out
}

/// Unpack bytes back into bits (0/1), `count` bits long.
pub fn unpack_bits(bytes: &[u8], count: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for byte in bytes {
        for i in 0..8 {
            if out.len() >= count { return out; }
            out.push(if byte & (1 << (7 - i)) != 0 { 1 } else { 0 });
        }
    }
    out
}

/// FNV-1a 64-bit fingerprint — the black hole's singularity digest.
pub fn fingerprint(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

// ---------- compression (the black hole codec) ----------

/// Run-length + literal codec. Literal block: [0x00, len, bytes...].
/// Run block: [0xFF, byte, count] for runs of 3 or more.
pub fn compress(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut lit: Vec<u8> = Vec::new();
    let flush = |lit: &mut Vec<u8>, out: &mut Vec<u8>| {
        for chunk in lit.chunks(255) {
            out.push(0x00);
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
        lit.clear();
    };
    let mut i = 0;
    while i < input.len() {
        let mut run = 1;
        while i + run < input.len() && input[i + run] == input[i] && run < 255 { run += 1; }
        if run >= 3 {
            flush(&mut lit, &mut out);
            out.push(0xFF);
            out.push(input[i]);
            out.push(run as u8);
            i += run;
        } else {
            lit.push(input[i]);
            i += 1;
        }
    }
    flush(&mut lit, &mut out);
    out
}

pub fn decompress(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < input.len() {
        match input[i] {
            0x00 => {
                let len = *input.get(i + 1).unwrap_or(&0) as usize;
                out.extend_from_slice(&input[i + 2..(i + 2 + len).min(input.len())]);
                i += 2 + len;
            }
            0xFF => {
                if i + 2 < input.len() {
                    let (b, n) = (input[i + 1], input[i + 2] as usize);
                    out.extend(std::iter::repeat(b).take(n));
                }
                i += 3;
            }
            _ => { out.push(input[i]); i += 1; }
        }
    }
    out
}

// ---------- lifecycle ----------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LifeState { Embryo, Birth, Expanding, Mature, Collapsing, TheEnd }

impl LifeState {
    pub fn as_str(&self) -> &'static str {
        match self { Self::Embryo => "Embryo", Self::Birth => "Birth", Self::Expanding => "Expanding", Self::Mature => "Mature", Self::Collapsing => "Collapsing", Self::TheEnd => "TheEnd" }
    }
    fn parse(s: &str) -> Self {
        match s { "Birth" => Self::Birth, "Expanding" => Self::Expanding, "Mature" => Self::Mature, "Collapsing" => Self::Collapsing, "TheEnd" => Self::TheEnd, _ => Self::Embryo }
    }
}

#[derive(Debug, Clone)]
pub struct Planet { pub text: String, pub distance: f64 }

#[derive(Debug, Clone)]
pub struct SolarSystem { pub star: String, pub planets: Vec<Planet> }

impl SolarSystem {
    pub fn is_dense(&self) -> bool { self.planets.len() >= DENSE_THRESHOLD }
}

#[derive(Debug, Default, Clone)]
pub struct BlackHole {
    pub absorbed_chunks: u64,
    pub original_bytes: u64,
    pub compressed: Vec<u8>,
}

impl BlackHole {
    pub fn absorb(&mut self, text: &str) {
        let bytes = text.as_bytes();
        self.absorbed_chunks += 1;
        self.original_bytes += bytes.len() as u64;
        self.compressed.extend_from_slice(&compress(bytes));
    }
    pub fn digest(&self) -> String { fingerprint(&self.compressed) }
}

fn esc(s: &str) -> String { s.replace('%', "%25").replace('|', "%7C").replace('\n', " ") }
fn unesc(s: &str) -> String { s.replace("%7C", "|").replace("%25", "%") }
fn hex_encode(bytes: &[u8]) -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() }
fn hex_decode(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).filter_map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}
fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).map(|w| w.to_string()).collect()
}

#[derive(Debug)]
pub struct Galaxy {
    pub state: LifeState,
    pub systems: Vec<SolarSystem>,
    pub blackhole: BlackHole,
    path: String,
}

impl Galaxy {
    pub fn load(path: &str) -> Self {
        let mut g = Self { state: LifeState::Embryo, systems: Vec::new(), blackhole: BlackHole::default(), path: path.to_string() };
        if Path::new(path).exists() {
            for line in fs::read_to_string(path).unwrap_or_default().lines() {
                let f: Vec<&str> = line.split('|').collect();
                match f.first().copied() {
                    Some("L") if f.len() == 2 => g.state = LifeState::parse(f[1]),
                    Some("S") if f.len() == 2 => g.systems.push(SolarSystem { star: unesc(f[1]), planets: Vec::new() }),
                    Some("P") if f.len() == 4 => {
                        if let Some(sys) = g.systems.iter_mut().find(|s| s.star == unesc(f[1])) {
                            sys.planets.push(Planet { text: unesc(f[3]), distance: f[2].parse().unwrap_or(0.5) });
                        }
                    }
                    Some("B") if f.len() == 4 => {
                        g.blackhole.absorbed_chunks = f[1].parse().unwrap_or(0);
                        g.blackhole.original_bytes = f[2].parse().unwrap_or(0);
                        g.blackhole.compressed = hex_decode(f[3]);
                    }
                    _ => {}
                }
            }
        }
        g
    }

    fn save(&self) {
        let mut lines = vec![format!("L|{}", self.state.as_str())];
        for s in &self.systems {
            lines.push(format!("S|{}", esc(&s.star)));
            for p in &s.planets { lines.push(format!("P|{}|{:.3}|{}", esc(&s.star), p.distance, esc(&p.text))); }
        }
        lines.push(format!("B|{}|{}|{}", self.blackhole.absorbed_chunks, self.blackhole.original_bytes, hex_encode(&self.blackhole.compressed)));
        let _ = fs::write(&self.path, lines.join("\n"));
    }

    pub fn pack_path(&self) -> PathBuf { Path::new(&self.path).with_extension("end") }

    /// Persist current in-memory state (used after calibration tuning).
    pub fn persist(&self) { self.save(); }

    pub fn planet_count(&self) -> usize { self.systems.iter().map(|s| s.planets.len()).sum() }

    /// Infinity in action: accept data while alive. Stops before death
    /// (Mature) and forever after The End.
    pub fn extend(&mut self, text: &str) -> Result<String, String> {
        match self.state {
            LifeState::Mature => return Err("expansion has stopped (Mature) — the galaxy no longer grows".into()),
            LifeState::Collapsing => return Err("galaxy is collapsing into the black hole".into()),
            LifeState::TheEnd => return Err("the end is final — this galaxy never expands again".into()),
            _ => {}
        }
        let text = text.trim();
        if let crate::validate::Verdict::Deny(reasons) = crate::validate::validate_text(text) {
            return Err(reasons.join("; "));
        }
        // Solar-system rules (docs/DNA_RNA_MODEL.md):
        //   S1 assign to the system with the best RNA match >= threshold
        //   S2 otherwise found a new system, starred by the first keyword
        //   S3 orbit distance = 1 - RNA match (closer = more relevant)
        let dna = crate::dna::Dna::of(text);
        let mut best: Option<(usize, f64)> = None;
        for (i, sys) in self.systems.iter().enumerate() {
            let planet_texts: Vec<String> = sys.planets.iter().map(|p| p.text.clone()).collect();
            let m = crate::dna::best_system_match(&dna, &planet_texts);
            if m >= crate::dna::SYSTEM_MATCH_THRESHOLD && best.map(|(_, s)| m > s).unwrap_or(true) {
                best = Some((i, m));
            }
        }
        let (idx, distance) = match best {
            Some((i, m)) => (i, (1.0 - m).clamp(0.05, 0.95)),
            None => {
                let star = words(text).into_iter().next().unwrap_or_else(|| "core".to_string());
                match self.systems.iter().position(|s| s.star == star) {
                    Some(i) => (i, 0.85),
                    None => { self.systems.push(SolarSystem { star, planets: Vec::new() }); (self.systems.len() - 1, 0.85) }
                }
            }
        };
        let star = self.systems[idx].star.clone();
        self.systems[idx].planets.push(Planet { text: text.to_string(), distance });
        self.state = LifeState::Expanding;
        self.save();
        Ok(format!("planet added to system '{star}' ({} planets{})", self.systems[idx].planets.len(), if self.systems[idx].is_dense() { ", dense" } else { "" }))
    }

    /// Before death, expansion stops by definition.
    pub fn stop_expansion(&mut self) {
        if matches!(self.state, LifeState::Birth | LifeState::Expanding | LifeState::Embryo) {
            self.state = LifeState::Mature;
            self.save();
        }
    }

    /// The massive black hole absorbs every system.
    pub fn collapse(&mut self) -> Result<String, String> {
        if self.state == LifeState::TheEnd { return Err("the end is final".into()); }
        let mut absorbed = 0;
        for sys in self.systems.drain(..) {
            for p in sys.planets { self.blackhole.absorb(&p.text); absorbed += 1; }
        }
        self.state = LifeState::Collapsing;
        self.save();
        Ok(format!("black hole absorbed {absorbed} planets: {} bytes -> {} bytes compressed, digest {}", self.blackhole.original_bytes, self.blackhole.compressed.len(), self.blackhole.digest()))
    }

    /// The End: pack everything into one immutable archive and stop forever.
    pub fn the_end(&mut self) -> Result<String, String> {
        if self.state == LifeState::TheEnd { return Err("already at The End".into()); }
        if !self.systems.is_empty() { let _ = self.collapse()?; }
        let pack = self.pack_path();
        let mut blob = Vec::new();
        blob.extend_from_slice(b"FIBUEND1");
        blob.extend_from_slice(format!("|{}|{}|{}|", self.blackhole.absorbed_chunks, self.blackhole.original_bytes, self.blackhole.digest()).as_bytes());
        blob.extend_from_slice(&self.blackhole.compressed);
        fs::write(&pack, &blob).map_err(|e| e.to_string())?;
        self.state = LifeState::TheEnd;
        self.save();
        Ok(format!("THE END — packed {} chunks ({} bytes -> {} compressed bytes) into {} · singularity {}", self.blackhole.absorbed_chunks, self.blackhole.original_bytes, self.blackhole.compressed.len(), pack.display(), self.blackhole.digest()))
    }

    /// Text visualisation: star at the centre, planets on rings by distance.
    pub fn visual(&self) -> String {
        let mut out = vec![format!("GALAXY [{}] — {} systems, {} planets, black hole: {} chunks, {} -> {} bytes, digest {}", self.state.as_str(), self.systems.len(), self.planet_count(), self.blackhole.absorbed_chunks, self.blackhole.original_bytes, self.blackhole.compressed.len(), self.blackhole.digest())];
        for s in &self.systems {
            out.push(format!(" * {} ({}{})", s.star, s.planets.len(), if s.is_dense() { " planets, DENSE" } else { " planets" }));
            for p in &s.planets {
                let ring = if p.distance < 0.33 { "@" } else if p.distance < 0.66 { "o" } else { "." };
                out.push(format!("   {ring} d={:.2} {}", p.distance, p.text));
            }
        }
        if self.state == LifeState::TheEnd { out.push(" [THE END — immutable pack at ".to_string() + &self.pack_path().display().to_string() + "]"); }
        out.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_pack_roundtrip() {
        let bits = vec![1, 0, 1, 1, 0, 0, 0, 1, 1, 1];
        assert_eq!(unpack_bits(&pack_bits(&bits), bits.len()), bits);
    }

    #[test]
    fn compression_roundtrips() {
        let data = b"aaaaabbbbbFibU FibU FibU \xff\xff\xff literal tail";
        assert_eq!(decompress(&compress(data)), data.to_vec());
    }

    #[test]
    fn full_life_to_the_end() {
        let p = std::env::temp_dir().join(format!("fibu-galaxy-test-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("end"));
        let mut g = Galaxy::load(p.to_str().unwrap());
        for i in 0..9 { g.extend(&format!("stars planet number {i} shines")).unwrap(); }
        assert!(g.systems.iter().any(|s| s.is_dense()));
        g.stop_expansion();
        assert!(g.extend("too late").is_err());
        let msg = g.the_end().unwrap();
        assert!(msg.contains("THE END"));
        assert_eq!(g.state, LifeState::TheEnd);
        assert!(g.extend("never again").is_err());
        assert!(p.with_extension("end").exists());
    }
}

/// Verify a The End pack: magic, singularity fingerprint, and a full
/// decompress round-trip. Also exercises the 0/1 binary base end to end.
pub fn verify_pack(path: &Path) -> Result<String, String> {
    let blob = fs::read(path).map_err(|e| e.to_string())?;
    if !blob.starts_with(b"FIBUEND1") { return Err("not a FibU The End pack (bad magic)".into()); }
    let header_end = {
        let mut seen = 0;
        let mut pos = None;
        for (i, b) in blob.iter().enumerate() {
            if *b == b'|' { seen += 1; if seen == 4 { pos = Some(i + 1); break; } }
        }
        pos.ok_or("corrupt pack header")?
    };
    let header = String::from_utf8_lossy(&blob[..header_end]).to_string();
    let f: Vec<&str> = header.trim_end_matches('|').split('|').collect();
    if f.len() != 4 { return Err("corrupt pack header fields".into()); }
    let (chunks, original, stored_digest) = (f[1], f[2], f[3]);
    let compressed = &blob[header_end..];
    let actual = fingerprint(compressed);
    if actual != stored_digest { return Err(format!("digest mismatch: stored {stored_digest}, actual {actual}")); }
    let restored = decompress(compressed);
    let expected: usize = original.parse().map_err(|_| "bad original size")?;
    if restored.len() != expected { return Err(format!("size mismatch: restored {}, expected {expected}", restored.len())); }
    // Binary base proof: unpack the first pack byte to bits and repack it.
    let bits = unpack_bits(&blob[..1], 8);
    if pack_bits(&bits) != blob[..1].to_vec() { return Err("binary base round-trip failed".into()); }
    Ok(format!("pack OK — {chunks} chunks, {expected} bytes restored, digest {actual} verified, first byte bits {}", bits.iter().map(|b| b.to_string()).collect::<String>()))
}
