mod config;
mod data;
mod decision;
mod dna;
mod galaxy;
mod harness;
mod learn;
mod memory;
mod model;
mod self_state;
mod validate;

use config::Config;
use data::DataCloud;
use decision::Action;
use galaxy::Galaxy;
use harness::Harness;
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
    galaxy: Galaxy,
    harness: Harness,
}

impl Ctx {
    fn describe(&self) -> String {
        let base = format!(
            "{}\n  rules  : {} learned/taught\n  data   : {}",
            self.state.describe(self.mem.entries.len(), &self.cfg.model_path),
            self.learn.rules.len(),
            self.data.stats()
        );
        format!(
            "{}\n  galaxy : [{}] {} systems, {} planets, black hole {} chunks ({} -> {} bytes)\n  harness: {} source(s) registered",
            base,
            self.galaxy.state.as_str(),
            self.galaxy.systems.len(),
            self.galaxy.planet_count(),
            self.galaxy.blackhole.absorbed_chunks,
            self.galaxy.blackhole.original_bytes,
            self.galaxy.blackhole.compressed.len(),
            self.harness.sources.len()
        )
    }
}

fn print_help() {
    println!("FibU v{} — standalone, self-aware LLM binary", env!("CARGO_PKG_VERSION"));
    println!();
    println!("USAGE:");
    println!("  fibu                            Show self status");
    println!("  fibu self                       Introspection (binary, session, memory, rules, data, galaxy)");
    println!("  fibu ask <prompt...>            One-shot response (decision engine picks the source)");
    println!("  fibu chat                       Interactive chat REPL");
    println!("  fibu run [--model <file.gguf>]  Validate model (if given) then chat");
    println!("  fibu decide <prompt...>         Show the decision trace for a prompt (dry run)");
    println!("  fibu teach <trigger> => <reply> Teach a self-learning rule");
    println!("  fibu rules                      List learned/taught rules with weights");
    println!("  fibu data add <text...>         Add a chunk to the data cloud");
    println!("  fibu data search <words...>     Search the data cloud");
    println!("  fibu data list|stats|sync       Inspect the data cloud");
    println!("  fibu galaxy visual              Render the galaxy (stars, planets, black hole, life state)");
    println!("  fibu galaxy add <text...>       Extend the galaxy with data (Infinity while alive)");
    println!("  fibu galaxy mature              Stop expanding (before death)");
    println!("  fibu galaxy collapse            Black-hole compression absorbs all systems");
    println!("  fibu galaxy end                 THE END: massive black-hole pack, immutable");
  println!("  fibu galaxy verify              Verify The End pack (digest + decompress)");
    println!("  fibu memory | fibu forget       List or clear persistent memory");
    println!();
    println!("ENV: FIBU_MODEL FIBU_MEMORY FIBU_SELF FIBU_RULES FIBU_DATA FIBU_GALAXY FIBU_CLOUD_URL");
    println!("CHAT: /self /memory /forget /rules /data /galaxy /decide <p> /teach <a> => <b> /exit");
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
        if let validate::Verdict::Deny(r) = validate::validate_text(fact) {
            ctx.state.total_turns += 1;
            ctx.state.save(&ctx.cfg.self_path);
            return format!("DENIED ({})", r.join("; "));
        }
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

/// Shared enrichment pipeline: parse -> validate -> DNA anti-duplication
/// -> store. Used by `fibu import` and the harness. Prints per-line
/// denials; returns (accepted, denied, duplicates_refused).
fn import_lines(ctx: &mut Ctx, body: &str) -> (u32, u32, u32) {
    let (mut ok, mut bad, mut dup) = (0u32, 0u32, 0u32);
    for (n, line) in body.lines().enumerate() {
        let raw = line.trim_start_matches('\u{FEFF}').trim();
        if raw.is_empty() || raw.starts_with('#') { continue; }
        let Some(c) = validate::parse_contribution(line) else { bad += 1; println!("line {}: DENIED (unrecognized format - expected DATA|source|text, RULE|trigger|response, or PLANET|text)", n + 1); continue };
        let verdict = match &c {
            validate::Contribution::Data { text, .. } => validate::validate_text(text),
            validate::Contribution::Rule { trigger, response } => validate::validate_rule(trigger, response),
            validate::Contribution::Planet { text } => validate::validate_text(text),
        };
        if !verdict.is_accept() { bad += 1; println!("line {}: {}", n + 1, verdict.describe()); continue; }
        match c {
            validate::Contribution::Data { source, text } => match ctx.data.add_checked(&text, &source) {
                data::AddOutcome::Added(_) => ok += 1,
                data::AddOutcome::Duplicate(id) => { dup += 1; println!("line {}: DENIED (anti-duplication: exact DNA duplicate of chunk #{id})", n + 1); }
                data::AddOutcome::NearDuplicate(id, s) => { dup += 1; println!("line {}: DENIED (anti-duplication: RNA match {s:.2} with chunk #{id})", n + 1); }
            },
            validate::Contribution::Rule { trigger, response } => { ctx.learn.teach(&trigger, &response); ctx.data.add(&response, "rule"); ok += 1; }
            validate::Contribution::Planet { text } => {
                if let Err(e) = ctx.galaxy.extend(&text) { bad += 1; println!("line {}: DENIED ({e})", n + 1); } else { ok += 1; }
            }
        }
    }
    (ok, bad, dup)
}
fn teach_from_text(ctx: &mut Ctx, text: &str) -> String {
    let mut parts = text.splitn(2, "=>");
    let (trigger, response) = (parts.next().unwrap_or("").trim(), parts.next().unwrap_or("").trim());
    if trigger.is_empty() || response.is_empty() {
        return "usage: teach <trigger> => <response>".to_string();
    }
    match validate::validate_rule(trigger, response) {
        validate::Verdict::Accept => {}
        v => return v.describe(),
    }
    let id = ctx.learn.teach(trigger, response);
    ctx.data.add(response, "rule");
    format!("Learned rule #{id}: when \"{trigger}\" → \"{response}\"")
}

fn list_rules(ctx: &Ctx) -> String {
    if ctx.learn.rules.is_empty() { return "no rules yet — teach one: fibu teach ping => pong".to_string(); }
    ctx.learn.rules.iter()
        .map(|r| format!("#{:<3} hash={} weight={:<5.2} hits={:<3} \"{}\" → \"{}\"", r.id, &learn::trigger_hash(&r.trigger)[..8], r.weight, r.hits, r.trigger, r.response))
        .collect::<Vec<_>>().join("\n")
}

fn galaxy_cmd(ctx: &mut Ctx, sub: Option<&str>, rest: &[String]) -> String {
    match sub {
        Some("visual") | Some("status") | None => ctx.galaxy.visual(),
        Some("add") => {
            let text = rest.join(" ");
            match ctx.galaxy.extend(&text) { Ok(m) => m, Err(e) => format!("error: {e}") }
        }
        Some("verify") => match galaxy::verify_pack(&ctx.galaxy.pack_path()) { Ok(m) => m, Err(e) => format!("error: {e}") },
        Some("mature") => { ctx.galaxy.stop_expansion(); format!("galaxy is Mature — expansion stopped before death ({} planets kept readable)", ctx.galaxy.planet_count()) }
        Some("collapse") => match ctx.galaxy.collapse() { Ok(m) => m, Err(e) => format!("error: {e}") },
        Some("end") => match ctx.galaxy.the_end() { Ok(m) => m, Err(e) => format!("error: {e}") },
        _ => "usage: fibu galaxy visual|add|mature|collapse|end".to_string(),
    }
}

fn chat(ctx: &mut Ctx) {
    println!("{}", ctx.describe());
    println!("FibU chat — /self /memory /forget /rules /data /galaxy /decide <p> /teach <a> => <b> /exit");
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
            "/galaxy" => println!("{}", ctx.galaxy.visual()),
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
    let galaxy = Galaxy::load(&cfg.galaxy_path);
    let harness = Harness::load(&cfg.harness_path);
    let mut ctx = Ctx { cfg, mem, state, learn, data, galaxy, harness };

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
        "galaxy" => {
            let sub = args.get(2).map(|s| s.as_str());
            let rest: Vec<String> = if args.len() > 3 { args[3..].to_vec() } else { Vec::new() };
            println!("{}", galaxy_cmd(&mut ctx, sub, &rest));
        }
        "data" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("add") => {
                    let text = args[3..].join(" ");
                    if text.trim().is_empty() { println!("usage: fibu data add <text...>"); }
                    else {
                        match validate::validate_text(&text) {
                            validate::Verdict::Accept => match ctx.data.add_checked(&text, "user") {
                                data::AddOutcome::Added(id) => println!("ACCEPTED — added chunk #{id} to the data cloud"),
                                data::AddOutcome::Duplicate(id) => println!("DENIED (anti-duplication: exact DNA duplicate of chunk #{id})"),
                                data::AddOutcome::NearDuplicate(id, s) => println!("DENIED (anti-duplication: RNA match {s:.2} with chunk #{id})"),
                            },
                            v => println!("{}", v.describe()),
                        }
                    }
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
        "dna" => {
            let text = args[2..].join(" ");
            if text.trim().is_empty() { println!("usage: fibu dna <text...>"); }
            else {
                let d = dna::Dna::of(&text);
                let rna: Vec<String> = dna::rna_of(&d).iter().map(|g| format!("{g:04x}")).collect();
                println!("DNA fingerprint: {}\n  genes: {}\n  rna  : {}", d.fingerprint, d.short(), rna.join("-"));
            }
        }
        "match" => {
            let text = args[2..].join(" ");
            let mut parts = text.splitn(2, "=>");
            let (a, b) = (parts.next().unwrap_or("").trim(), parts.next().unwrap_or("").trim());
            if a.is_empty() || b.is_empty() { println!("usage: fibu match <text A> => <text B>"); }
            else {
                let (da, db) = (dna::Dna::of(a), dna::Dna::of(b));
                let score = dna::rna_match(&da, &db);
                let verdict = if dna::is_exact_duplicate(&da, &db) { "EXACT DUPLICATE" } else if score >= dna::NEAR_DUPLICATE_THRESHOLD { "NEAR-DUPLICATE" } else if score >= dna::SYSTEM_MATCH_THRESHOLD { "SAME SOLAR SYSTEM" } else if score > 0.0 { "RELATED" } else { "UNRELATED" };
                println!("RNA match {score:.2} — {verdict}");
            }
        }
        "harness" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("add-file") => {
                    let p = args[3..].join(" ");
                    if p.trim().is_empty() { println!("usage: fibu harness add-file <path>"); }
                    else if ctx.harness.register(harness::SourceKind::File, &p) { println!("harness: file source registered — {p}"); }
                    else { println!("harness: source already registered"); }
                }
                Some("add-url") => {
                    let u = args[3..].join(" ");
                    if u.trim().is_empty() { println!("usage: fibu harness add-url <url>"); }
                    else if ctx.harness.register(harness::SourceKind::Url, &u) { println!("harness: URL source registered with provenance — {u} (network fetch is a future milestone; save content as a file to enrich now)"); }
                    else { println!("harness: source already registered"); }
                }
                Some("list") | None => println!("{}", ctx.harness.list()),
                Some("run") => {
                    let pending: Vec<String> = ctx.harness.sources.iter().filter(|s| s.kind == harness::SourceKind::File && s.state != "processed").map(|s| s.locator.clone()).collect();
                    if pending.is_empty() { println!("harness: no pending file sources (URL sources await the fetch milestone)"); }
                    for p in pending {
                        match std::fs::read_to_string(&p) {
                            Ok(body) => {
                                let (ok, bad, dup) = import_lines(&mut ctx, &body);
                                println!("harness [{p}]: {ok} accepted, {bad} denied, {dup} duplicates refused");
                                ctx.harness.mark_processed(&p);
                            }
                            Err(e) => println!("harness [{p}]: error: {e}"),
                        }
                    }
                }
                _ => println!("usage: fibu harness add-file|add-url|list|run"),
            }
        }        "validate" => {
            let text = args[2..].join(" ");
            if text.trim().is_empty() { println!("usage: fibu validate <text...>"); } else { println!("{}", validate::validate_text(&text).describe()); }
        }
        "import" => {
            let path = args.get(2).cloned().unwrap_or_default();
            match std::fs::read_to_string(&path) {
                Ok(body) => {
                    let (ok, bad, dup) = import_lines(&mut ctx, &body);
                    println!("import complete: {ok} accepted, {bad} denied, {dup} duplicates refused");
                }
                Err(e) => { eprintln!("error: cannot read {path}: {e}"); std::process::exit(2); }
            }
        }        "memory" => {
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
