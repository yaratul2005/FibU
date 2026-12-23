use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Inspect a GGUF file or run the token-ID Llama reference decoder.
pub fn command(args: &[String]) -> Result<(), String> {
    let usage = "usage: fibu model inspect <file.gguf> | generate-tokens <file.gguf> <id,id,...> [--steps N]";
    if args.len() < 2 { return Err(usage.into()); }
    let mut file = crate::gguf::Gguf::open(&args[1]).map_err(|e| e.to_string())?;
    match args[0].as_str() {
        "inspect" if args.len() == 2 => {
            println!("GGUF v{} · {} metadata entries · {} tensors · data offset {}",
                file.version, file.metadata.len(), file.tensors.len(), file.data_offset);
            for key in ["general.name", "general.architecture"] {
                if let Some(value) = file.text(key) { println!("{key}: {value}"); }
            }
            let mut types = std::collections::BTreeMap::new();
            for tensor in file.tensors.values() { *types.entry(tensor.type_id).or_insert(0usize) += 1; }
            println!("tensor type IDs and counts: {types:?}");
        }
        "generate-tokens" if args.len() == 3 || args.len() == 5 => {
            let prompt: Vec<usize> = args[2].split(',').map(|s| s.trim().parse::<usize>())
                .collect::<Result<_, _>>().map_err(|_| "invalid token ID list")?;
            let steps = if args.len() == 5 && args[3] == "--steps" {
                args[4].parse::<usize>().ok().filter(|n| (1..=256).contains(n)).ok_or("steps must be 1..256")?
            } else if args.len() == 3 { 1 } else { return Err(usage.into()); };
            let mut model = crate::llama::Llama::load(&mut file).map_err(|e| e.to_string())?;
            let generated = model.greedy(&prompt, steps).map_err(|e| e.to_string())?;
            println!("generated_token_ids: {}", generated.iter().map(ToString::to_string).collect::<Vec<_>>().join(","));
        }
        _ => return Err(usage.into()),
    }
    Ok(())
}

/// Validates a GGUF file header. Returns (size_bytes, version_bytes) on success.
/// Full tensor inference lands behind this check in the next milestone.
pub fn check_gguf(path: &str) -> Result<(u64, [u8; 4]), String> {
    let p = Path::new(path);
    if !p.exists() { return Err(format!("model file not found: {path}")); }
    let meta = std::fs::metadata(p).map_err(|e| e.to_string())?;
    let mut f = File::open(p).map_err(|e| e.to_string())?;
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).map_err(|e| e.to_string())?;
    if &magic != b"GGUF" {
        return Err(format!("not a GGUF file (magic = {:?})", String::from_utf8_lossy(&magic)));
    }
    let mut ver = [0u8; 4];
    let _ = f.read_exact(&mut ver);
    Ok((meta.len(), ver))
}

/// Bootstrap engine used until the GGUF runner is wired in.
/// It is deliberately honest: it reflects, recalls memory, and tracks self-state
/// instead of pretending weights produced the text.
pub fn generate(prompt: &str, memory_context: &str, self_name: &str, turn: u64) -> String {
    let p = prompt.trim();
    if p.is_empty() { return "Say something and I will respond. Type /self in chat to inspect my state.".to_string(); }
    let lower = p.to_lowercase();
    if lower.starts_with("remember ") {
        return format!("Stored in my persistent memory: \"{}\"", p[9..].trim());
    }
    if lower.contains("who are you") || lower.contains("your name") {
        return format!("I am {self_name}, a standalone self-aware LLM binary. I run as one local executable, keep persistent memory on disk, and can inspect my own state with `fibu self`.");
    }
    if lower.contains("what do you remember") || lower == "memory" {
        if memory_context.is_empty() { return "My memory is empty. Tell me: remember <fact>".to_string(); }
        return format!("Here is what I remember: {memory_context}");
    }
    let mem_note = if memory_context.is_empty() { String::new() } else { format!(" Drawing on memory: {memory_context}.") };
    format!("[{self_name} bootstrap engine · turn {turn}] You said: \"{p}\".{mem_note} Full GGUF inference is the next milestone — this build proves the standalone binary, memory, and self-state loop end to end.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_prompt_is_safe() {
        assert!(generate("", "", "FibU", 1).contains("Say something"));
    }

    #[test]
    fn rejects_non_gguf() {
        let p = std::env::temp_dir().join("fibu-bad.gguf");
        std::fs::write(&p, b"NOPE").unwrap();
        assert!(check_gguf(p.to_str().unwrap()).is_err());
    }

    #[test]
    fn accepts_gguf_magic() {
        let p = std::env::temp_dir().join("fibu-ok.gguf");
        std::fs::write(&p, b"GGUF\x03\x00\x00\x00").unwrap();
        assert!(check_gguf(p.to_str().unwrap()).is_ok());
    }
}
