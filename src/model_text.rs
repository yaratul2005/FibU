//! Text commands for the supported Llama SentencePiece decoder.
use crate::gguf::Gguf;
use crate::llama::Llama;
use crate::tokenizer::Tokenizer;
use std::io::{self, BufRead, Write};

fn load(path: &str) -> Result<(Tokenizer, Llama), String> {
    let mut file = Gguf::open(path).map_err(|e| e.to_string())?;
    let tokenizer = Tokenizer::load(&file).map_err(|e| e.to_string())?;
    let model = Llama::load(&mut file).map_err(|e| e.to_string())?;
    if tokenizer.len() != model.vocab_size() {
        return Err("tokenizer and model vocabulary sizes differ".into());
    }
    Ok((tokenizer, model))
}

fn steps_option(args: &[String], default: usize) -> Result<usize, String> {
    match args {
        [] => Ok(default),
        [flag, n] if flag == "--steps" => n
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=256).contains(n))
            .ok_or_else(|| "steps must be 1..256".into()),
        _ => Err("expected [--steps N]".into()),
    }
}

pub fn command(args: &[String]) -> Result<(), String> {
    let usage = "usage: model tokenize <file> <text> | generate <file> <text> [--steps N] | chat <file> [--steps N]";
    if args.len() < 2 {
        return Err(usage.into());
    }
    match args[0].as_str() {
        "tokenize" if args.len() >= 3 => {
            let file = Gguf::open(&args[1]).map_err(|e| e.to_string())?;
            let tokenizer = Tokenizer::load(&file).map_err(|e| e.to_string())?;
            let ids = tokenizer
                .encode(&args[2..].join(" "), true)
                .map_err(|e| e.to_string())?;
            println!(
                "{}",
                ids.iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
        "generate" if args.len() >= 3 => {
            let split = args[2..]
                .iter()
                .position(|s| s == "--steps")
                .map(|i| i + 2)
                .unwrap_or(args.len());
            if split == 2 {
                return Err(usage.into());
            }
            let steps = steps_option(&args[split..], 32)?;
            let (tokenizer, mut model) = load(&args[1])?;
            let prompt = tokenizer
                .encode(&args[2..split].join(" "), true)
                .map_err(|e| e.to_string())?;
            let generated = model
                .greedy_until(&prompt, steps, tokenizer.eos)
                .map_err(|e| e.to_string())?;
            println!(
                "{}",
                tokenizer.decode(&generated).map_err(|e| e.to_string())?
            );
        }
        "chat" => chat_file(&args[1], steps_option(&args[2..], 32)?)?,
        _ => return Err(usage.into()),
    }
    Ok(())
}

/// Plain transcript chat for base models. Re-encode the transcript each turn.
pub fn chat_file(path: &str, requested_steps: usize) -> Result<(), String> {
    let (tokenizer, mut model) = load(path)?;
    let context = model.context_size();
    let steps = requested_steps.min(context.saturating_sub(1).max(1));
    let prompt_limit = context - (steps - 1);
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut history = String::new();
    println!("GGUF chat (plain transcript). Type /exit to quit.");
    loop {
        print!("you> ");
        stdout.flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        if stdin
            .lock()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?
            == 0
        {
            break;
        }
        let line = line.trim();
        if line == "/exit" || line == "/quit" {
            break;
        }
        if line.is_empty() {
            continue;
        }
        history.push_str(&format!("User: {line}\nAssistant:"));
        let mut ids = tokenizer
            .encode(&history, true)
            .map_err(|e| e.to_string())?;
        if ids.len() > prompt_limit {
            let keep_bos = prompt_limit > 1 && ids.first().copied() == tokenizer.bos;
            let tail = prompt_limit - usize::from(keep_bos);
            let mut truncated = if keep_bos { vec![ids[0]] } else { Vec::new() };
            truncated.extend_from_slice(&ids[ids.len() - tail..]);
            ids = truncated;
        }
        let generated = model
            .greedy_until(&ids, steps, tokenizer.eos)
            .map_err(|e| e.to_string())?;
        let reply = tokenizer.decode(&generated).map_err(|e| e.to_string())?;
        println!("fibu> {}", reply.trim_start());
        history.push_str(&reply);
        history.push('\n');
    }
    Ok(())
}
