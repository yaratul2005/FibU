//! Speech layer — talk (out) and hear (in) frameworks.
//!
//! Talk: text -> speech plan (word chunks with estimated durations and
//! pitch classes) -> ToneTalker renders the plan as a tone-coded WAV.
//! The tone rendering is a framework placeholder with the full datapath
//! (plan -> samples -> WAV file) working end to end; it is labelled
//! tone-coded speech, never claimed to be a human voice model.
//!
//! Hear: WAV -> RMS/peak/VAD analysis (audio.rs). Live microphone and
//! neural STT/TTS are trait boundaries defined here for the milestone
//! that vendors real models.

use crate::audio::{self, Wav};

#[derive(Debug, Clone)]
pub struct SpeechPlan {
    pub words: Vec<String>,
    pub total_millis: u64,
}

pub fn plan(text: &str) -> SpeechPlan {
    let words: Vec<String> = text.split_whitespace().map(|w| w.to_string()).collect();
    // ~450 ms per word at a steady teaching pace, plus word-length time.
    let total = words.iter().map(|w| 300 + (w.chars().count() as u64) * 40).sum();
    SpeechPlan { words, total_millis: total }
}

fn word_freq(word: &str) -> f64 {
    // Deterministic pitch class from the word hash: 180-420 Hz.
    let mut h: u32 = 0x811c9dc5;
    for b in word.to_lowercase().as_bytes() { h ^= *b as u32; h = h.wrapping_mul(0x01000193); }
    180.0 + (h % 240) as f64
}

/// Render a speech plan as tone-coded audio (one tone per word).
pub fn talk_wav(text: &str, sample_rate: u32) -> Wav {
    let p = plan(text);
    let mut samples: Vec<i16> = Vec::new();
    for w in &p.words {
        let millis = (300 + (w.chars().count() as u32) * 40).min(900);
        samples.extend(audio::tone(word_freq(w), millis, sample_rate, 0.45));
        samples.extend(vec![0i16; (sample_rate / 20) as usize]); // 50 ms gap
    }
    Wav { sample_rate, samples }
}

/// Analyse incoming audio for the hear path.
pub fn hear_report(wav: &Wav) -> String {
    let segs = audio::vad_segments(wav, 0.05);
    let voiced_ms: u64 = segs.iter().map(|(s, e)| ((*e - *s) as u64 * 1000) / wav.sample_rate as u64).sum();
    format!("hear: {:.2}s at {} Hz, RMS {:.3}, peak {:.3}, {} voiced segment(s), ~{} ms voiced", wav.samples.len() as f64 / wav.sample_rate as f64, wav.sample_rate, audio::rms(&wav.samples), audio::peak(&wav.samples), segs.len(), voiced_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_and_talk_produce_audio() {
        let p = plan("hello fibu world");
        assert_eq!(p.words.len(), 3);
        let wav = talk_wav("hello fibu world", 8000);
        assert!(wav.samples.len() > 8000);
        assert!(hear_report(&wav).contains("voiced segment"));
    }
}
