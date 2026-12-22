mod config;
mod data;
mod decision;
mod learn;
mod memory;
mod model;
mod self_state;

use config::Config;
use data::DataCloud;
use decision::Action;
use learn::RuleEngine;
use memory::Memory;
use self_state::SelfState;
use std::env;
use std::io::{self, BufRead, Write};

struct Ctx {
    cfg: Config,
    mem: Memory,
    state: SelfState,
    learn: RuleEngine,
    data: DataCloud,
}

impl Ctx {
    fn describe(&self) -> String {
        format!(
            "{}\n  rules  : {} learned/taught\n  data   : {}",
            self.state.describe(self.mem.entries.len(), &self.cfg.model_path),
            self.learn.rules.len(),
            self.data.stats()
        )
    }
}

fn print_help() {
    println!("FibU v{} — standalone, self-aware LLM binary", env!("CARGO_PKG_VERSION"));
    println!();
    println!("USAGE:");
    println!("  fibu                            Show self status");
    println!("  fibu self                       Introspection (binary, session, memory, rules, data)");
    println!("  fibu ask <prompt...>            One-shot response (decision engine picks the source)");
    println!("  fibu chat                       Interactive chat REPL");
    println!("  fibu run [--model <file.gguf>]  Validate model (if given) then chat");
    println!("  fibu decide <prompt...>         Show the decision trace for a prompt (dry run)");
    println!("  fibu teach <trigger> => <reply> Teach a self-learning rule");
    println!("  fibu rules                      List learned/taught rules with weights");
    println!("  fibu data add <text...>         Add a chunk to the data cloud");
    println!("  fibu data search <words...>     Search the data cloud");
    println!("  fibu data list|stats|sync       Inspect the data cloud");
    println!("  fibu memory | fibu forget       List or clear persistent memory");
    println!();
    println!("ENV: FIBU_MODEL FIBU_MEMORY FIBU_SELF FIBU_RULES FIBU_DATA FIBU_CLOUD_URL");
    println!("CHAT: /self /memory /forget /rules /data /decide <p> /teach <a> => <b> /exit");
}

fn is_memory_intent(p: &str) -> bool {
    let l = p.to_lowercase();
    l.contains("what do you remember") || l.trim() == "memory"
}

fn handle_prompt(ctx: &mut Ctx, prompt: &str) -> String {
    let p = prompt.trim();
    // Explicit memory write bypasses the decision layer and feeds the data cloud.
    if let Some(rest) = p.strip_prefix("remember ") {
        let fact = rest.trim();
        ctx.mem.remember(fact);
        ctx.data.add(fact, "memory");
        ctx.state.total_turns += 1;
        ctx.state.save(&ctx.cfg.self_path);
        return format!("Stored in my persistent memory: \"{fact}\"");
    }

    let rule = ctx.learn.find(p).cloned();
    let data_hits = ctx.data.search(p, 3);
    let d = decision::decide(p, rule.as_ref(), &data_hits, is_memory_intent(p));
    ctx.state.total_turns += 1;
    ctx.state.save(&ctx.cfg.self_path);

    match d.action {
        Action::UseRule(id) => {
            let resp = ctx.learn.rules.iter().find(|r| r.id == id).map(|r| r.response.clone()).unwrap_or_default();
            ctx.learn.reinforce(id);
            resp
        }
        Action::UseData(id) => {
            match ctx.data.chunks.iter().find(|c| c.id == id) {
                Some(c) => format!("From my data cloud: {} (source: {})", c.text, c.source),
                None => model::generate(p, &ctx.mem.context(5), &ctx.state.name, ctx.state.total_turns),
            }
        }
        Action::UseMemory => {
            if ctx.mem.entries.is_empty() { "My memory is empty. Tell me: remember <fact>".to_string() }
            else { format!("Here is what I remember: {}", ctx.mem.context(20)) }
        }
        Action::Clarify => model::generate(p, &ctx.mem.context(5), &ctx.state.name, ctx.state.total_turns),
        Action::Bootstrap => {
            let resp = model::generate(p, &ctx.mem.context(5), &ctx.state.name, ctx.state.total_turns);
            match ctx.learn.observe(p, &resp) {
                Some(id) => format!("{resp} (learned as rule #{id} — next time I answer this from the rule)"),
                None => resp,
            }
        }
    }
}

fn teach_from_text(ctx: &mut Ctx, text: &str) -> String {
    let mut parts = text.splitn(2, "=>");
    let (trigger, response) = (parts.next().unwrap_or("").trim(), parts.next().unwrap_or("").trim());
    if trigger.is_empty() || response.is_empty() {
        return "usage: teach <trigger> => <response>".to_string();
    }
    let id = ctx.learn.teach(trigger, response);
    ctx.data.add(response, "rule");
    format!("Learned rule #{id}: when \"{trigger}\" → \"{response}\"")
}

fn list_rules(ctx: &Ctx) -> String {
    if ctx.learn.rules.is_empty() { return "no rules yet — teach one: fibu teach ping => pong".to_string(); }
    ctx.learn.rules.iter()
        .map(|r| format!("#{:<3} weight={:<5.2} hits={:<3} \"{}\" → \"{}\"", r.id, r.weight, r.hits, r.trigger, r.response))
        .collect::<Vec<_>>().join("\n")
}

fn chat(ctx: &mut Ctx) {
    println!("{}", ctx.describe());
    println!("FibU chat — /self /memory /forget /rules /data /decide <p> /teach <a> => <b> /exit");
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
            "/self" => println!("{}", ctx.describe()),
            "/memory" => println!("{}", if ctx.mem.entries.is_empty() { "memory is empty".to_string() } else { ctx.mem.entries.join("\n") }),
            "/forget" => { ctx.mem.forget_all(); println!("memory cleared"); }
            "/rules" => println!("{}", list_rules(ctx)),
            "/data" => println!("{}\n{}", ctx.data.stats(), ctx.data.sync_status()),
            _ if line.starts_with("/decide ") => {
                let p = &line[8..];
                let rule = ctx.learn.find(p).cloned();
                let hits = ctx.data.search(p, 3);
                let d = decision::decide(p, rule.as_ref(), &hits, is_memory_intent(p));
                println!("{}", d.trace.join("\n"));
            }
            _ if line.starts_with("/teach ") => println!("{}", teach_from_text(ctx, &line[7..])),
            _ => println!("fibu> {}", handle_prompt(ctx, &line)),
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("info");

    let mut model_arg: Option<String> = None;
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--model" {
            if let Some(v) = args.get(i + 1) { model_arg = Some(v.clone()); }
            i += 2;
        } else { i += 1; }
    }

    let cfg = Config::load(model_arg);
    let mem = Memory::load(&cfg.memory_path);
    let state = SelfState::load_or_new(&cfg.self_path);
    state.save(&cfg.self_path);
    let learn = RuleEngine::load(&cfg.rules_path);
    let data = DataCloud::load(&cfg.data_path);
    let mut ctx = Ctx { cfg, mem, state, learn, data };

    match cmd {
        "-h" | "--help" | "help" => print_help(),
        "info" | "self" => println!("{}", ctx.describe()),
        "rules" => println!("{}", list_rules(&ctx)),
        "teach" => {
            let text = args[2..].join(" ");
            println!("{}", teach_from_text(&mut ctx, &text));
        }
        "decide" => {
            let p = args[2..].join(" ");
            if p.trim().is_empty() { println!("usage: fibu decide <prompt...>"); }
            else {
                let rule = ctx.learn.find(&p).cloned();
                let hits = ctx.data.search(&p, 3);
                let d = decision::decide(&p, rule.as_ref(), &hits, is_memory_intent(&p));
                println!("{}", d.trace.join("\n"));
            }
        }
        "data" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("add") => {
                    let text = args[3..].join(" ");
                    if text.trim().is_empty() { println!("usage: fibu data add <text...>"); }
                    else { let id = ctx.data.add(&text, "user"); println!("added chunk #{id} to the data cloud"); }
                }
                Some("search") => {
                    let q = args[3..].join(" ");
                    let hits = ctx.data.search(&q, 5);
                    if hits.is_empty() { println!("no matching chunks"); }
                    else { for (c, s) in hits { println!("#{:<3} ({} match) [{}] {}", c.id, s, c.source, c.text); } }
                }
                Some("list") => {
                    if ctx.data.chunks.is_empty() { println!("data cloud is empty"); }
                    else { for c in &ctx.data.chunks { println!("#{:<3} [{}] {}", c.id, c.source, c.text); } }
                }
                Some("stats") => println!("{}", ctx.data.stats()),
                Some("sync") => println!("{}", ctx.data.sync_status()),
                _ => println!("usage: fibu data add|search|list|stats|sync"),
            }
        }
        "memory" => {
            if ctx.mem.entries.is_empty() { println!("memory is empty"); } else { for e in &ctx.mem.entries { println!("- {e}"); } }
        }
        "forget" => { ctx.mem.forget_all(); println!("memory cleared"); }
        "ask" => {
            let prompt = args[2..].iter().filter(|a| *a != "--model").cloned().collect::<Vec<_>>().join(" ");
            let prompt = prompt.replace(ctx.cfg.model_path.as_deref().unwrap_or("\0"), "").trim().to_string();
            if prompt.is_empty() { println!("usage: fibu ask <prompt...>"); } else { println!("{}", handle_prompt(&mut ctx, &prompt)); }
        }
        "chat" => chat(&mut ctx),
        "run" => {
            if let Some(m) = &ctx.cfg.model_path.clone() {
                match model::check_gguf(m) {
                    Ok((size, ver)) => println!("GGUF OK: {m} ({size} bytes, version bytes {ver:?}) — runner wiring is the next milestone."),
                    Err(e) => { eprintln!("error: {e}"); std::process::exit(2); }
                }
            }
            chat(&mut ctx);
        }
        other => {
            eprintln!("unknown command: {other}\n");
            print_help();
            std::process::exit(2);
        }
    }
}
