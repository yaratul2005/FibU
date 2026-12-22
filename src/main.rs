mod config;
mod memory;
mod model;
mod self_state;

use config::Config;
use memory::Memory;
use self_state::SelfState;
use std::env;
use std::io::{self, BufRead, Write};

fn print_help() {
    println!("FibU v{} — standalone, self-aware LLM binary", env!("CARGO_PKG_VERSION"));
    println!();
    println!("USAGE:");
    println!("  fibu                          Show self status");
    println!("  fibu info                     Show self status");
    println!("  fibu self                     Introspection (binary, session, memory, model)");
    println!("  fibu ask <prompt...>          One-shot response");
    println!("  fibu chat                     Interactive chat REPL");
    println!("  fibu run [--model <file.gguf>]  Validate model (if given) then chat");
    println!("  fibu memory                   List persistent memory");
    println!("  fibu forget                   Clear persistent memory");
    println!();
    println!("ENV:");
    println!("  FIBU_MODEL=<path.gguf>  FIBU_MEMORY=<file>  FIBU_SELF=<file>");
    println!();
    println!("CHAT COMMANDS: /self  /memory  /forget  /exit");
}

fn handle_prompt(prompt: &str, mem: &mut Memory, state: &mut SelfState, cfg: &Config) -> String {
    let p = prompt.trim();
    if let Some(rest) = p.strip_prefix("remember ") {
        mem.remember(rest);
        state.total_turns += 1;
        state.save(&cfg.self_path);
        return format!("Stored in my persistent memory: \"{}\"", rest.trim());
    }
    state.total_turns += 1;
    state.save(&cfg.self_path);
    model::generate(p, &mem.context(5), &state.name, state.total_turns)
}

fn chat(cfg: &Config, mem: &mut Memory, state: &mut SelfState) {
    println!("{}", state.describe(mem.entries.len(), &cfg.model_path));
    println!("FibU chat — type /self, /memory, /forget, /exit");
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    loop {
        print!("you> ");
        let _ = stdout.flush();
        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 { break; }
        let line = line.trim().to_string();
        match line.as_str() {
            "" => continue,
            "/exit" | "/quit" => break,
            "/self" => println!("{}", state.describe(mem.entries.len(), &cfg.model_path)),
            "/memory" => println!("{}", if mem.entries.is_empty() { "memory is empty".to_string() } else { mem.entries.join("\n") }),
            "/forget" => { mem.forget_all(); println!("memory cleared"); }
            _ => println!("fibu> {}", handle_prompt(&line, mem, state, cfg)),
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("info");

    // Extract --model <path> anywhere after the subcommand.
    let mut model_arg: Option<String> = None;
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--model" {
            if let Some(v) = args.get(i + 1) { model_arg = Some(v.clone()); }
            i += 2;
        } else { i += 1; }
    }

    let cfg = Config::load(model_arg);
    let mut mem = Memory::load(&cfg.memory_path);
    let mut state = SelfState::load_or_new(&cfg.self_path);
    state.save(&cfg.self_path);

    match cmd {
        "-h" | "--help" | "help" => print_help(),
        "info" | "self" => println!("{}", state.describe(mem.entries.len(), &cfg.model_path)),
        "memory" => {
            if mem.entries.is_empty() { println!("memory is empty"); } else { for e in &mem.entries { println!("- {e}"); } }
        }
        "forget" => { mem.forget_all(); println!("memory cleared"); }
        "ask" => {
            let prompt = args[2..].iter().filter(|a| *a != "--model").cloned().collect::<Vec<_>>().join(" ");
            // Strip the model path value if present.
            let prompt = prompt.replace(cfg.model_path.as_deref().unwrap_or("\0"), "").trim().to_string();
            if prompt.is_empty() { println!("usage: fibu ask <prompt...>"); } else { println!("{}", handle_prompt(&prompt, &mut mem, &mut state, &cfg)); }
        }
        "chat" => chat(&cfg, &mut mem, &mut state),
        "run" => {
            if let Some(m) = &cfg.model_path {
                match model::check_gguf(m) {
                    Ok((size, ver)) => println!("GGUF OK: {m} ({} bytes, version bytes {:?}) — runner wiring is the next milestone.", size, ver),
                    Err(e) => { eprintln!("error: {e}"); std::process::exit(2); }
                }
            }
            chat(&cfg, &mut mem, &mut state);
        }
        other => {
            eprintln!("unknown command: {other}\n");
            print_help();
            std::process::exit(2);
        }
    }
}
