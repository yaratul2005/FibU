//! Audio base — WAV in/out and signal measurements.
//! PCM16 mono WAV read/write, RMS level, and voice-activity segments
//! (energy VAD). This is the hearing datapath the speech layer builds
//! on; no external crates, no fake microphone.

use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Wav {
    pub sample_rate: u32,
    pub samples: Vec<i16>, // mono PCM16
}

pub fn write_wav(path: &Path, wav: &Wav) -> Result<(), String> {
    let data_len = (wav.samples.len() * 2) as u32;
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&wav.sample_rate.to_le_bytes());
    out.extend_from_slice(&(wav.sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in &wav.samples { out.extend_from_slice(&s.to_le_bytes()); }
    fs::write(path, out).map_err(|e| e.to_string())
}

pub fn read_wav(path: &Path) -> Result<Wav, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".into());
    }
    let sample_rate = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
    // Find the data chunk (tolerates extra chunks before it).
    let mut pos = 12usize;
    let mut data: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        if id == b"data" { data = Some(&bytes[pos + 8..(pos + 8 + size).min(bytes.len())]); break; }
        pos += 8 + size + (size % 2);
    }
    let data = data.ok_or("no data chunk")?;
    let samples = data.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    Ok(Wav { sample_rate, samples })
}

/// Root-mean-square level in 0.0..=1.0.
pub fn rms(samples: &[i16]) -> f64 {
    if samples.is_empty() { return 0.0; }
    let mean_sq = samples.iter().map(|s| (*s as f64 / 32768.0).powi(2)).sum::<f64>() / samples.len() as f64;
    mean_sq.sqrt()
}

/// Peak absolute level in 0.0..=1.0.
pub fn peak(samples: &[i16]) -> f64 {
    samples.iter().map(|s| (*s as f64 / 32768.0).abs()).fold(0.0, f64::max)
}

/// Voice-activity segments: (start_sample, end_sample) windows whose
/// 10 ms RMS rises above the threshold.
pub fn vad_segments(wav: &Wav, threshold: f64) -> Vec<(usize, usize)> {
    let win = (wav.sample_rate as usize / 100).max(1);
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<usize> = None;
    let mut i = 0;
    while i < wav.samples.len() {
        let end = (i + win).min(wav.samples.len());
        let active = rms(&wav.samples[i..end]) >= threshold;
        match (active, open) {
            (true, None) => open = Some(i),
            (false, Some(s)) => { out.push((s, i)); open = None; }
            _ => {}
        }
        i = end;
    }
    if let Some(s) = open { out.push((s, wav.samples.len())); }
    out
}

/// One sine tone chunk.
pub fn tone(freq_hz: f64, millis: u32, sample_rate: u32, amplitude: f64) -> Vec<i16> {
    let n = (sample_rate * millis / 1000) as usize;
    (0..n).map(|i| {
        let t = i as f64 / sample_rate as f64;
        ((t * freq_hz * 2.0 * std::f64::consts::PI).sin() * amplitude * 32767.0) as i16
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_roundtrips_and_measures() {
        let p = std::env::temp_dir().join(format!("fibu-audio-test-{}.wav", std::process::id()));
        let wav = Wav { sample_rate: 8000, samples: tone(440.0, 100, 8000, 0.5) };
        write_wav(&p, &wav).unwrap();
        let back = read_wav(&p).unwrap();
        assert_eq!(back.samples.len(), wav.samples.len());
        assert!(rms(&back.samples) > 0.2);
        assert_eq!(vad_segments(&back, 0.05).len(), 1);
    }

    #[test]
    fn silence_has_no_voice() {
        let wav = Wav { sample_rate: 8000, samples: vec![0; 8000] };
        assert!(vad_segments(&wav, 0.05).is_empty());
        assert_eq!(rms(&wav.samples), 0.0);
    }
}
