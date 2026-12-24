mod audio;
mod auto;
mod auto_sources;
mod bigbang;
mod bm25;
mod binary;
mod brain;
mod calibration;
mod companion;
mod config;
mod cosmos;
mod cosmos_discovery;
mod cortex;
mod data;
mod decision;
mod dna;
mod errors;
mod forge;
mod forge_tasks;
mod galaxy;
mod gpu;
mod gguf;
mod hardware;
mod harness;
mod learn;
mod life;
mod life_feedback;
mod life_learning;
mod llama;
mod memory;
mod model;
mod model_text;
mod neuro;
mod packed_bits;
mod quantum;
mod retrieval_bench;
mod research;
mod self_state;
mod speech;
mod terminal_space;
mod tensor;
mod tokenizer;
mod vision;
mod universe;
mod validate;
mod void;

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
    void_state: void::VoidState,
    errors: errors::ErrorLog,
    universe: universe::Universe,
    freehand: hardware::FreeHand,
}

impl Ctx {
    fn describe(&self) -> String {
        let base = format!(
            "{}\n  rules  : {} learned/taught\n  data   : {}",
            self.state.describe(self.mem.entries.len(), &self.cfg.model_path),
            self.learn.rules.len(),
            self.data.stats()
        );
        let base2 = format!(
            "{}\n  galaxy : [{}] {} systems, {} planets, black hole {} chunks ({} -> {} bytes)\n  harness: {} source(s) registered",
            base,
            self.galaxy.state.as_str(),
            self.galaxy.systems.len(),
            self.galaxy.planet_count(),
            self.galaxy.blackhole.absorbed_chunks,
            self.galaxy.blackhole.original_bytes,
            self.galaxy.blackhole.compressed.len(),
            self.harness.sources.len()
        );
        let base3 = format!("{}\n  {}", base2, brain::status_line(self.harness.sources.len(), self.void_state.cycles, &void::blacksid(self.void_state.last_blacksid), self.data.chunks.len(), self.galaxy.state.as_str()));
        let base4 = format!("{}\n  {}", base3, self.universe.status());
        format!("{}\n  hardware: {} · freehand {}", base4, hardware::detect().describe(), if self.freehand.enabled { "ON" } else { "off" })
    }
}

fn print_help() {
    println!("FibU v{} â€” standalone, self-aware LLM binary", env!("CARGO_PKG_VERSION"));
    println!();
    println!("USAGE:");
    println!("  fibu                            Show self status");
    println!("  fibu self                       Introspection (binary, session, memory, rules, data, galaxy)");
    println!("  fibu ask <prompt...>            One-shot response (decision engine picks the source)");
    println!("  fibu chat                       Interactive chat REPL");
    println!("  fibu run [--model <file.gguf>]  Chat with a GGUF model or bootstrap engine");
    println!("  fibu decide <prompt...>         Show the decision trace for a prompt (dry run)");
    println!("  fibu teach <trigger> => <reply> Teach a self-learning rule");
    println!("  fibu rules                      List learned/taught rules with weights");
    println!("  fibu feedback <rule-id> good|bad Adjust a rule's weight from explicit feedback");
    println!("  fibu model inspect <file.gguf> Inspect GGUF metadata and tensor types");
    println!("  fibu model generate-tokens <file.gguf> <id,id,...> [--steps N] Greedy Llama decoding");
    println!("  fibu model tokenize <file.gguf> <text> Print token IDs");
    println!("  fibu model generate <file.gguf> <text> [--steps N] Generate text");
    println!("  fibu model chat <file.gguf> [--steps N] Interactive GGUF chat");
    println!("  fibu forge status|init|verify|ingest|selftest  Verify candidate C/C++ code against test oracles");
    println!("  fibu bench retrieval <corpus.tsv> <queries.tsv> [--k N] [--repeat N] [--engine keyword|bm25]");
    println!("  fibu data search-bm25 <words...> Alias for indexed BM25 search");
    println!("  fibu data add <text...>         Add a chunk to the data cloud");
    println!("  fibu data search <words...>     Search the data cloud");
    println!("  fibu data list|stats|sync       Inspect the data cloud");
    println!("  fibu galaxy visual              Render the galaxy (stars, planets, black hole, life state)");
    println!("  fibu galaxy add <text...>       Extend the galaxy with data (Infinity while alive)");
    println!("  fibu galaxy mature              Stop expanding (before death)");
    println!("  fibu galaxy collapse            Black-hole compression absorbs all systems");
    println!("  fibu galaxy end                 THE END: massive black-hole pack, immutable");
  println!("  fibu galaxy verify              Verify The End pack (digest + decompress)");
    println!("  fibu validate <text...>         Ask the validation engine: ACCEPTED or DENIED, with reasons");
    println!("  fibu import <file>              Bulk-add DATA/RULE/PLANET lines (see docs/DATA_ENRICHMENT.md)");
    println!("  fibu dna <text...>              Show DNA genes, fingerprint, RNA strand");
    println!("  fibu match <A> => <B>           RNA match score and duplicate verdict");
    println!("  fibu harness add-file|add-url|list|run|research  Internet data harness");
    println!("  fibu brain                      Brain status (auto-collect, visual, vault, errors)");
    println!("  fibu vault lock|unlock          Seal / open knowledge (FIBU_VAULT_KEY)");
    println!("  fibu void status|run [--cycles N] [root...]  The Endless Void (BlackSID loops)");
    println!("  fibu auto start|status|pause|resume|enqueue|analyze|export|serve  Zero-key autonomous loop & brain");
    println!("  fibu life status|pause|resume|run|evaluate|recall|feedback  Persistent heartbeat and retrieval learning");
    println!("  fibu cosmos sync|seed|explore|serve|export|flag|restore  Knowledge galaxies");
    println!("  fibu space [--once] [--fps N]  Full-screen binary universe");
    println!("  fibu companion start|chat|serve|devices|owner  Owner conversation and camera");
    println!("  fibu neuro status|think|run|reset  Neural matrix, context and FODM coordinator");
    println!("  fibu cortex run|status|watch|review|rate|accept|ingest|show|export  Continuous multimodal collection");
    println!("  fibu errors [diagnose <text>]  Problem dictionary and sustained error log");
    println!("  fibu binary encode|decode       Pure binary toolkit (text <-> bits)");
    println!("  fibu universe [calibrate]        Universe state, power, unlock stage");
    println!("  fibu quantum measure|rank        Quantum process simulator (super functions)");
    println!("  fibu bigbang trigger [--power 99]  BigBang burst across the whole mind");
    println!("  fibu hardware [sync|check]       Hardware detect, sync, capabilities, issues");
    println!("  fibu hardware freehand enable|disable / exec <program> [args...]  Free-hand driver access");
    println!("  fibu eye status|process|detect|live  Nebula Eye vision (PPM/PGM, kernels, motion)");
    println!("  fibu gpu status|kernels          GPU framework (wgpu dependency contract, WGSL)");
    println!("  fibu hear <file.wav>             Analyse audio (RMS, peak, voiced segments)");
    println!("  fibu talk <text...> [--out wav]  Speech plan + tone-coded WAV");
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
            let reason = r.join("; ");
            ctx.errors.record("memory", &reason);
            neuro::observe(&ctx.cfg, p, "memory-denied", 0.9);
            ctx.state.total_turns += 1;
            ctx.state.save(&ctx.cfg.self_path);
            return format!("DENIED ({reason})");
        }
        ctx.mem.remember(fact);
        ctx.data.add(fact, "memory");
        neuro::observe(&ctx.cfg, p, "memory-write", 0.0);
        ctx.state.total_turns += 1;
        ctx.state.save(&ctx.cfg.self_path);
        return format!("Stored in my persistent memory: \"{fact}\"");
    }

    let rule = ctx.learn.find(p).cloned();
    let data_hits = ctx.data.search(p, 3);
    let d = decision::decide(p, rule.as_ref(), &data_hits, is_memory_intent(p));
    neuro::observe(&ctx.cfg, p, &format!("{:?}", d.action), (1.0 - d.score).clamp(0.0, 1.0));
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
                Some(id) => format!("{resp} (learned as rule #{id} â€” next time I answer this from the rule)"),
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
        if !verdict.is_accept() { bad += 1; ctx.errors.record("import", &verdict.describe()); println!("line {}: {}", n + 1, verdict.describe()); continue; }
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

/// One Endless Void loop (one BlackSID): crawl roots + registered
/// harness files, enrich everything found, sustain every error.
fn void_cycle(ctx: &mut Ctx, roots: &[String]) -> String {
    let sid = ctx.void_state.next_blacksid();
    let mut all_roots: Vec<String> = roots.to_vec();
    for s in &ctx.harness.sources {
        if s.kind == harness::SourceKind::File { all_roots.push(s.locator.clone()); }
    }
    let files = void::gather_files(&all_roots);
    let (mut ok, mut bad, mut dup) = (0u32, 0u32, 0u32);
    for f in &files {
        match std::fs::read_to_string(f) {
            Ok(body) => { let r = import_lines(ctx, &body); ok += r.0; bad += r.1; dup += r.2; }
            Err(e) => {
                bad += 1;
                let msg = format!("cannot read {}: {e}", f.display());
                let pid = ctx.errors.record("void", &msg);
                println!("[{sid}] sustained error [{pid}]: {msg}");
            }
        }
    }
    ctx.void_state.cycles += 1;
    ctx.void_state.files_seen += files.len() as u64;
    ctx.void_state.accepted += ok as u64;
    ctx.void_state.denied += bad as u64;
    ctx.void_state.duplicates += dup as u64;
    ctx.void_state.save();
    format!("[{sid}] crawled {} files: {ok} accepted, {bad} denied, {dup} duplicates refused - void cycle {} complete", files.len(), ctx.void_state.cycles)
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
    format!("Learned rule #{id}: when \"{trigger}\" â†’ \"{response}\"")
}

fn list_rules(ctx: &Ctx) -> String {
    if ctx.learn.rules.is_empty() { return "no rules yet â€” teach one: fibu teach ping => pong".to_string(); }
    ctx.learn.rules.iter()
        .map(|r| format!("#{:<3} hash={} weight={:<5.2} hits={:<3} \"{}\" â†’ \"{}\"", r.id, &learn::trigger_hash(&r.trigger)[..8], r.weight, r.hits, r.trigger, r.response))
        .collect::<Vec<_>>().join("\n")
}

fn rule_feedback(ctx: &mut Ctx, args: &[&str]) -> String {
    let parsed = match args {
        [id, "good"] => id.parse::<u64>().ok().map(|id| (id, true)),
        [id, "bad"] => id.parse::<u64>().ok().map(|id| (id, false)),
        _ => None,
    };
    match parsed {
        Some((id, good)) => match ctx.learn.feedback(id, good) {
            Some(weight) => format!("Rule #{id} weight is now {weight:.2}"),
            None => format!("No rule with id #{id}"),
        },
        None => "usage: feedback <rule-id> good|bad".to_string(),
    }
}

fn galaxy_cmd(ctx: &mut Ctx, sub: Option<&str>, rest: &[String]) -> String {
    match sub {
        Some("visual") | Some("status") | None => ctx.galaxy.visual(),
        Some("add") => {
            let text = rest.join(" ");
            match ctx.galaxy.extend(&text) { Ok(m) => m, Err(e) => format!("error: {e}") }
        }
        Some("verify") => match galaxy::verify_pack(&ctx.galaxy.pack_path()) { Ok(m) => m, Err(e) => format!("error: {e}") },
        Some("mature") => { ctx.galaxy.stop_expansion(); format!("galaxy is Mature â€” expansion stopped before death ({} planets kept readable)", ctx.galaxy.planet_count()) }
        Some("collapse") => match ctx.galaxy.collapse() { Ok(m) => m, Err(e) => format!("error: {e}") },
        Some("end") => match ctx.galaxy.the_end() { Ok(m) => m, Err(e) => format!("error: {e}") },
        _ => "usage: fibu galaxy visual|add|mature|collapse|end".to_string(),
    }
}

fn chat(ctx: &mut Ctx) {
    println!("{}", ctx.describe());
    println!("FibU chat â€” /self /memory /forget /rules /data /galaxy /decide <p> /teach <a> => <b> /exit");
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
            _ if line.starts_with("/feedback ") => {
                let args: Vec<&str> = line[10..].split_whitespace().collect();
                println!("{}", rule_feedback(ctx, &args));
            }
            _ => println!("fibu> {}", handle_prompt(ctx, &line)),
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("info");
    if cmd == "model" {
        let result = if args.get(2).is_some_and(|s| matches!(s.as_str(), "tokenize" | "generate" | "chat")) {
            model_text::command(&args[2..])
        } else {
            model::command(&args[2..])
        };
        if let Err(error) = result {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
        return;
    }
    if cmd == "bench" {
        match retrieval_bench::run_cli(&args[2..]) {
            Ok(report) => println!("{report}"),
            Err(error) => { eprintln!("error: {error}"); std::process::exit(2); }
        }
        return;
    }

    let mut model_arg: Option<String> = None;
    let mut i = 2;
    while i < args.len() {
        if args[i] == "--model" {
            if let Some(v) = args.get(i + 1) { model_arg = Some(v.clone()); }
            i += 2;
        } else { i += 1; }
    }

    let cfg = Config::load(model_arg);
    if cmd == "companion" {
        if let Err(error) = companion::command(&cfg, &args[2..]) {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
        return;
    }
    if cmd == "neuro" {
        if let Err(error) = neuro::command(&cfg, &args[2..]) {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
        return;
    }
    if cmd == "space" || (cmd == "cosmos" && args.get(2).is_some_and(|s| s == "terminal")) {
        let start = if cmd == "space" { 2 } else { 3 };
        if let Err(error) = terminal_space::command(&cfg, &args[start..]) {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
        return;
    }
    if cmd == "cortex" {
        if let Err(error) = cortex::command(&cfg, &args[2..]) {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
        return;
    }
    if cmd == "cosmos" {
        if let Err(error) = cosmos::command(&cfg, &args[2..]) {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
        return;
    }
    if cmd == "harness" && args.get(2).is_some_and(|s| s == "research") {
        if let Err(error) = research::command(&cfg, &args[3..]) {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
        return;
    }
    if cmd == "auto" {
        if let Err(error) = auto::command(&cfg, &args[2..]) {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
        return;
    }
    if cmd == "life" {
        if let Err(error) = life::command(&cfg, &args[2..]) {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
        return;
    }
    if cmd == "forge" {
        if let Err(error) = forge::command(&cfg, &args[2..]) {
            eprintln!("error: {error}");
            std::process::exit(2);
        }
        return;
    }
    let mem = Memory::load(&cfg.memory_path);
    let state = SelfState::load_or_new(&cfg.self_path);
    state.save(&cfg.self_path);
    let learn = RuleEngine::load(&cfg.rules_path);
    let data = DataCloud::load(&cfg.data_path);
    let galaxy = Galaxy::load(&cfg.galaxy_path);
    let harness = Harness::load(&cfg.harness_path);
    let void_state = void::VoidState::load(&cfg.void_path);
    let errors_log = errors::ErrorLog::new(&cfg.errors_path);
    let universe = universe::Universe::load(&cfg.universe_path);
    let freehand = hardware::FreeHand::load(&format!("{}.freehand", cfg.hardware_path));
    let mut ctx = Ctx { cfg, mem, state, learn, data, galaxy, harness, void_state, errors: errors_log, universe, freehand };

    match cmd {
        "-h" | "--help" | "help" => print_help(),
        "info" | "self" => println!("{}", ctx.describe()),
        "rules" => println!("{}", list_rules(&ctx)),
        "feedback" => {
            let parts: Vec<&str> = args[2..].iter().map(String::as_str).collect();
            println!("{}", rule_feedback(&mut ctx, &parts));
        }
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
                                data::AddOutcome::Added(id) => println!("ACCEPTED â€” added chunk #{id} to the data cloud"),
                                data::AddOutcome::Duplicate(id) => println!("DENIED (anti-duplication: exact DNA duplicate of chunk #{id})"),
                                data::AddOutcome::NearDuplicate(id, s) => println!("DENIED (anti-duplication: RNA match {s:.2} with chunk #{id})"),
                            },
                            v => println!("{}", v.describe()),
                        }
                    }
                }
                Some("add-source") if args.len() >= 5 => {
                    let source = args[3].trim();
                    let text = args[4..].join(" ");
                    if source.is_empty() || source.len() > 512 || source.contains('|') {
                        println!("usage: fibu data add-source <source-url> <fact...>");
                    } else {
                        match validate::validate_text(&text) {
                            validate::Verdict::Accept => match ctx.data.add_checked(&text, source) {
                                data::AddOutcome::Added(id) => println!("ACCEPTED — added chunk #{id} from {source}"),
                                data::AddOutcome::Duplicate(id) => println!("DUPLICATE — chunk #{id} already stores this fact"),
                                data::AddOutcome::NearDuplicate(id, score) => println!("NEAR-DUPLICATE — chunk #{id} is similar ({score:.2})"),
                            },
                            verdict => println!("{}", verdict.describe()),
                        }
                    }
                }
                Some("search" | "search-bm25") => {
                    let q = args[3..].join(" ");
                    let hits = ctx.data.search_bm25(&q, 5);
                    if hits.is_empty() { println!("no matching chunks"); }
                    else { for (c, s) in hits { println!("#{:<3} (BM25 {:.3}) [{}] {}", c.id, s, c.source, c.text); } }
                }
                Some("list") => {
                    if ctx.data.chunks.is_empty() { println!("data cloud is empty"); }
                    else { for c in &ctx.data.chunks { println!("#{:<3} [{}] {}", c.id, c.source, c.text); } }
                }
                Some("stats") => println!("{}", ctx.data.stats()),
                Some("sync") => println!("{}", ctx.data.sync_status()),
                _ => println!("usage: fibu data add|add-source|search|list|stats|sync"),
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
                println!("RNA match {score:.2} â€” {verdict}");
            }
        }
        "harness" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("add-file") => {
                    let p = args[3..].join(" ");
                    if p.trim().is_empty() { println!("usage: fibu harness add-file <path>"); }
                    else if ctx.harness.register(harness::SourceKind::File, &p) { println!("harness: file source registered â€” {p}"); }
                    else { println!("harness: source already registered"); }
                }
                Some("add-url") => {
                    let u = args[3..].join(" ");
                    if !research::valid_url(&u) { println!("usage: fibu harness add-url <https-url>"); }
                    else if ctx.harness.register(harness::SourceKind::Url, &u) { println!("harness: HTTPS source registered: {u}"); }
                    else { println!("harness: source already registered"); }
                }
                Some("list") | None => println!("{}", ctx.harness.list()),
                Some("remove-url") => {
                    let url = args[3..].join(" ");
                    if url.is_empty() { println!("usage: fibu harness remove-url <url>"); }
                    else if ctx.harness.remove_url(&url) { println!("source removed; stored chunks retained"); }
                    else { println!("source not found"); }
                }
                Some("run") => {
                    let pending: Vec<String> = ctx.harness.sources.iter().filter(|s| s.kind == harness::SourceKind::File && s.state != "processed").map(|s| s.locator.clone()).collect();
                    if pending.is_empty() && !ctx.harness.sources.iter().any(|s| s.kind == harness::SourceKind::Url) { println!("harness: no registered sources"); }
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
                    if let Some(report) = research::step(&mut ctx.harness, &mut ctx.data) { println!("{report}"); }
                }
                _ => println!("usage: fibu harness add-file|add-url|list|run|research"),
            }
        }        "binary" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("encode") => println!("{}", binary::text_to_binary(&args[3..].join(" "))),
                Some("decode") => match binary::binary_to_text(&args[3..].join(" ")) { Ok(s) => println!("{s}"), Err(e) => println!("error: {e}") },
                _ => println!("usage: fibu binary encode <text...> | decode <bitstring>"),
            }
        }
        "brain" => {
            println!("{}", ctx.describe());
            println!("{}", ctx.void_state.status());
            println!("{}", ctx.errors.list());
        }
        "vault" => {
            let key = env::var("FIBU_VAULT_KEY").unwrap_or_else(|_| "fibu-void-key".to_string());
            match args.get(2).map(|s| s.as_str()) {
                Some("lock") => println!("{}", brain::vault_lock(&args[3..].join(" "), &key)),
                Some("unlock") => match brain::vault_unlock(&args[3..].join(""), &key) {
                    Ok(s) => println!("{s}"),
                    Err(e) => { ctx.errors.record("vault", &e); println!("error: {e}"); }
                },
                _ => println!("usage: fibu vault lock <text...> | unlock <tag:hex>  (key from FIBU_VAULT_KEY)"),
            }
        }
        "void" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("status") | None => println!("{}", ctx.void_state.status()),
                Some("run") => {
                    let mut cycles: u64 = 1;
                    let mut roots: Vec<String> = Vec::new();
                    let mut i = 3;
                    while i < args.len() {
                        if args[i] == "--cycles" { if let Some(v) = args.get(i + 1) { cycles = v.parse().unwrap_or(1); } i += 2; }
                        else { roots.push(args[i].clone()); i += 1; }
                    }
                    println!("the endless void awakens - {} (Ctrl+C to stop)", if cycles == 0 { "endless cycles".to_string() } else { format!("{cycles} cycle(s)") });
                    let mut done: u64 = 0;
                    loop {
                        println!("{}", void_cycle(&mut ctx, &roots));
                        done += 1;
                        if cycles != 0 && done >= cycles { break; }
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    }
                    println!("{}", ctx.void_state.status());
                }
                _ => println!("usage: fibu void status | run [--cycles N] [root...]"),
            }
        }
        "errors" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("diagnose") => println!("{}", errors::explain(&args[3..].join(" "))),
                _ => println!("{}", ctx.errors.list()),
            }
        }
        "eye" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("status") | None => println!("nebula eye: frames PPM/PGM (P6/P3/P5/P2), kernels grayscale|sobel|box_blur|threshold|frame_diff, live source = synthetic (camera backend is a future milestone)\n{}", gpu::status()),
                Some("process") => {
                    let (input, output) = (args.get(3).cloned().unwrap_or_default(), args.get(4).cloned().unwrap_or_default());
                    let kernel = args.get(5).map(|s| s.as_str()).unwrap_or("grayscale");
                    if input.is_empty() || output.is_empty() { println!("usage: fibu eye process <in.ppm> <out.pgm> [grayscale|sobel|blur|threshold]"); }
                    else {
                        match vision::read_ppm(std::path::Path::new(&input)) {
                            Ok(f) => {
                                let gray = vision::grayscale(&f);
                                let plane = match kernel {
                                    "sobel" => vision::sobel(&gray, f.width, f.height),
                                    "blur" => vision::box_blur(&gray, f.width, f.height),
                                    "threshold" => vision::threshold(&gray, 128),
                                    _ => gray,
                                };
                                match vision::write_pgm(std::path::Path::new(&output), &plane, f.width, f.height) {
                                    Ok(()) => println!("nebula eye: {kernel} {}x{} -> {output}", f.width, f.height),
                                    Err(e) => { ctx.errors.record("vision", &e); println!("error: {e}"); }
                                }
                            }
                            Err(e) => { ctx.errors.record("vision", &e); println!("error: {e}"); }
                        }
                    }
                }
                Some("detect") => {
                    let (a, b) = (args.get(3).cloned().unwrap_or_default(), args.get(4).cloned().unwrap_or_default());
                    match (vision::read_ppm(std::path::Path::new(&a)), vision::read_ppm(std::path::Path::new(&b))) {
                        (Ok(fa), Ok(fb)) if fa.width == fb.width && fa.height == fb.height => {
                            let diff = gpu::frame_diff(&fa, &fb);
                            let r = vision::motion_report(&diff, 30, 0.01);
                            let blobs = vision::blobs(&vision::threshold(&vision::grayscale(&fb), 200), fb.width, fb.height, 8);
                            println!("nebula eye detect: changed {} px, mean change {:.2}, motion={} , {} bright blob(s)", r.changed_pixels, r.mean_change, r.motion, blobs.len());
                        }
                        (Err(e), _) | (_, Err(e)) => { ctx.errors.record("vision", &e); println!("error: {e}"); }
                        _ => println!("error: frames must have equal size"),
                    }
                }
                Some("live") => {
                    let frames_n: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
                    println!("nebula eye LIVE (synthetic source, {} frames) - camera backend is a future milestone", frames_n);
                    let mut prev: Option<Vec<u8>> = None;
                    for i in 0..frames_n {
                        let f = vision::synthetic_frame(i, 24, 12);
                        let g = vision::grayscale(&f);
                        let motion = match &prev {
                            Some(p) => vision::motion_report(&vision::frame_diff(p, &g), 30, 0.01).motion,
                            None => false,
                        };
                        let blobs = vision::blobs(&vision::threshold(&g, 200), 24, 12, 8);
                        println!("  frame {i}: motion={} blobs={}", motion, blobs.len());
                        prev = Some(g);
                    }
                }
                _ => println!("usage: fibu eye status|process|detect|live"),
            }
        }
        "gpu" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("kernels") => { for k in gpu::Kernel::ALL { println!("{:<10} {}", k.name(), k.shader()); } }
                _ => println!("{}", gpu::status()),
            }
        }
        "hear" => {
            let path = args.get(2).cloned().unwrap_or_default();
            if path.is_empty() { println!("usage: fibu hear <file.wav>"); }
            else {
                match audio::read_wav(std::path::Path::new(&path)) {
                    Ok(w) => println!("{}", speech::hear_report(&w)),
                    Err(e) => { ctx.errors.record("audio", &e); println!("error: {e}"); }
                }
            }
        }
        "talk" => {
            let mut out_path: Option<String> = None;
            let mut words: Vec<String> = Vec::new();
            let mut i = 2;
            while i < args.len() {
                if args[i] == "--out" { if let Some(v) = args.get(i + 1) { out_path = Some(v.clone()); } i += 2; }
                else { words.push(args[i].clone()); i += 1; }
            }
            let text = words.join(" ");
            if text.trim().is_empty() { println!("usage: fibu talk <text...> [--out file.wav]"); }
            else {
                let plan = speech::plan(&text);
                println!("speech plan: {} word(s), ~{} ms (tone-coded framework rendering; neural voice is a future milestone)", plan.words.len(), plan.total_millis);
                if let Some(out) = out_path {
                    let wav = speech::talk_wav(&text, 16000);
                    match audio::write_wav(std::path::Path::new(&out), &wav) {
                        Ok(()) => println!("talk wav written: {out} ({} samples at {} Hz)", wav.samples.len(), wav.sample_rate),
                        Err(e) => { ctx.errors.record("audio", &e); println!("error: {e}"); }
                    }
                }
            }
        }
        "universe" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("calibrate") => {
                    let inputs = (ctx.data.chunks.len(), ctx.learn.rules.len(), ctx.galaxy.planet_count(), ctx.mem.entries.len(), ctx.void_state.cycles, ctx.errors.kind_count());
                    let (stage, score, lines) = calibration::calibrate(&mut ctx.learn, &mut ctx.galaxy, inputs);
                    ctx.universe.stage = stage;
                    ctx.universe.calibration_cycles += 1;
                    ctx.universe.save();
                    ctx.learn.save();
                    ctx.galaxy.persist();
                    for l in lines { println!("{l}"); }
                    println!("calibration complete: score {score}, stage {} - {}", stage.as_str(), ctx.universe.status());
                }
                _ => println!("{}", ctx.universe.status()),
            }
        }
        "quantum" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("measure") => {
                    let shots: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(256);
                    let seed: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(42);
                    let mut reg = quantum::Register::new(2);
                    reg.hadamard(0);
                    reg.cnot(0, 1);
                    println!("quantum register: 2 qubits, Bell state after H+CNOT; entropy {:.2} bits", reg.entropy_bits());
                    for (state, count) in reg.measure(shots, seed) {
                        println!("  |{:02b}> x{count}", state);
                    }
                    println!("(deterministic classical simulation of qubit math - not quantum hardware)");
                }
                Some("rank") => {
                    let text = args[3..].join(" ");
                    let n = text.split_whitespace().count().max(1);
                    let seed = quantum::seed_from_text(&text);
                    let ranked = quantum::superposition_rank(n, 512, seed);
                    println!("superposition rank over {n} candidate(s) (seed {seed:016x}):");
                    for (i, f) in ranked { println!("  candidate #{i}: frequency {f:.3}"); }
                }
                _ => println!("quantum process: state-vector simulator (Hadamard, CNOT, measurement, entropy) - usage: fibu quantum measure [shots] [seed] | rank <text...>"),
            }
        }
        "bigbang" => {
            match args.get(2).map(|s| s.as_str()) {
                Some("trigger") => {
                    let mut requested: f64 = 0.99;
                    let mut i = 3;
                    while i < args.len() {
                        if args[i] == "--power" { if let Some(v) = args.get(i + 1) { requested = v.parse::<f64>().map(|p| if p > 1.0 { p / 100.0 } else { p }).unwrap_or(0.99); } i += 2; }
                        else { i += 1; }
                    }
                    let inputs = (ctx.data.chunks.len(), ctx.learn.rules.len(), ctx.galaxy.planet_count(), ctx.mem.entries.len(), ctx.void_state.cycles, ctx.errors.kind_count());
                    println!("BIGBANG TRIGGER - bursting at requested {:.0}% power", requested * 100.0);
                    let report = bigbang::trigger(&mut ctx.universe, &mut ctx.learn, &ctx.data, &mut ctx.galaxy, inputs, requested);
                    for l in &report.lines { println!("  {l}"); }
                    println!("{}", ctx.universe.status());
                }
                _ => println!("usage: fibu bigbang trigger [--power 99] - connect and burst the Universe (granted by unlock stage)"),
            }
        }
        "hardware" => {
            let info = hardware::detect();
            match args.get(2).map(|s| s.as_str()) {
                Some("sync") => {
                    let snap = hardware::sync(&ctx.cfg.hardware_path, &info);
                    println!("hardware synced: fingerprint {} at unix {}\n  {}", snap.fingerprint, snap.synced_unix, snap.summary);
                }
                Some("check") => {
                    let mut issues = hardware::base_checks(&ctx.cfg, &info);
                    // Subsystem checks appended by the framework caller.
                    if ctx.galaxy.state == galaxy::LifeState::TheEnd {
                        match galaxy::verify_pack(&ctx.galaxy.pack_path()) {
                            Ok(m) => issues.push(hardware::Issue { level: "PASS", id: "HW-CHECK-PACK".to_string(), message: m }),
                            Err(e) => issues.push(hardware::Issue { level: "FAIL", id: "P020".to_string(), message: e }),
                        }
                    }
                    let err_lines = ctx.errors.list().lines().count();
                    if ctx.errors.list().contains("ESCALATED") {
                        issues.push(hardware::Issue { level: "WARN", id: "HW-CHECK-ERR".to_string(), message: format!("sustained errors include ESCALATED entries ({err_lines} lines) — see: fibu errors") });
                    }
                    println!("hardware issue check:\n{}", hardware::issue_report(&issues));
                    println!("{}", hardware::drift(&ctx.cfg.hardware_path, &info));
                }
                Some("freehand") => {
                    match args.get(3).map(|s| s.as_str()) {
                        Some("enable") => { ctx.freehand.set(true); println!("FREE-HAND MODE ENABLED — fibu hardware exec can now run any driver/hardware tool. Every run is logged. Disable: fibu hardware freehand disable"); }
                        Some("disable") => { ctx.freehand.set(false); println!("free-hand mode disabled"); }
                        _ => println!("freehand is {}", if ctx.freehand.enabled { "ON" } else { "off" }),
                    }
                }
                Some("exec") => {
                    let argv: Vec<String> = args[3..].to_vec();
                    if argv.is_empty() { println!("usage: fibu hardware exec <program> [args...]"); }
                    else if !ctx.freehand.enabled {
                        let msg = "freehand is off — refusing driver/hardware exec";
                        ctx.errors.record("hardware", msg);
                        println!("error: {msg} (enable: fibu hardware freehand enable)");
                    } else {
                        let log = format!("{}.freehand.log", ctx.cfg.hardware_path);
                        if let Err(e) = hardware::audit(&log, &format!("start {argv:?}")) {
                            println!("error: cannot write audit log {log}, not running: {e}");
                        } else { match hardware::exec_freehand(&argv) {
                            Ok(out) => {
                                let _ = hardware::audit(&log, &format!("end code={:?} timed_out={}", out.code, out.timed_out));
                                println!("[freehand] {} -> code {:?}", argv.join(" "), out.code);
                                if !out.stdout.trim().is_empty() { println!("{}", out.stdout.trim()); }
                                if !out.stderr.trim().is_empty() { eprintln!("{}", out.stderr.trim()); }
                                if out.timed_out { ctx.errors.record("hardware", "freehand command timed out"); }
                            }
                            Err(e) => { let _ = hardware::audit(&log, &format!("failed {e}")); let pid = ctx.errors.record("hardware", &e); println!("error [{pid}]: {e}"); }
                        } }
                    }
                }
                _ => {
                    println!("{}", hardware::capability_report(&info));
                    println!("{}", hardware::drift(&ctx.cfg.hardware_path, &info));
                    println!("freehand: {} (fibu hardware freehand enable|disable; fibu hardware exec <program> [args...])", if ctx.freehand.enabled { "ON" } else { "off" });
                }
            }
        }
        "validate" => {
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
                if let Err(e) = model_text::chat_file(m, 32) {
                    eprintln!("error: {e}");
                    std::process::exit(2);
                }
            } else {
                chat(&mut ctx);
            }
        }
        other => {
            eprintln!("unknown command: {other}\n");
            print_help();
            std::process::exit(2);
        }
    }
}
