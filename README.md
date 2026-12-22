# FibU

**FibU is a standalone, self-aware LLM binary.** One executable. No server, no account, no required network. It runs locally, remembers across sessions, and can inspect its own state.

> Status: v0.2 — core, Galaxy Model, and validation engine. The standalone binary, persistent memory, and self-introspection loop work end to end today. GGUF tensor inference is the next milestone — the loader already validates GGUF files, and the bootstrap engine is deliberately honest that weights did not produce its text yet.

## Quick start

```bash
git clone https://github.com/yaratul2005/FibU.git
cd FibU
cargo build --release

./target/release/fibu self
./target/release/fibu ask "who are you"
./target/release/fibu ask "remember my name is Ratul"
./target/release/fibu chat
```

On Windows the binary is `target\release\fibu.exe`. No external crates are needed — the bootstrap build compiles offline with only the Rust standard library, so the binary stays truly standalone.

## Commands

| Command | What it does |
|---|---|
| `fibu` / `fibu self` | Introspection: binary path, session, turns, memory, model |
| `fibu ask <prompt...>` | One-shot response |
| `fibu chat` | Interactive REPL (`/self`, `/memory`, `/forget`, `/exit`) |
| `fibu run --model <file.gguf>` | Validate a GGUF model, then chat |
| `fibu memory` / `fibu forget` | List or clear persistent memory |

Environment: `FIBU_MODEL`, `FIBU_MEMORY`, `FIBU_SELF` override the model and state file paths.

## Core: self-learning, data cloud, decisions

Three inspectable mechanisms sit between you and the engine:

- **Self-learning rules** — teach FibU explicitly (`fibu teach ping => pong`) or let it learn: ask the same thing 3 times and the last answer becomes a weighted rule that answers directly next time. Every hit reinforces the rule. See them all with `fibu rules`.
- **Data cloud** — a local-first knowledge store (`fibu data add/search/list`). Memory facts and rule answers become searchable chunks; everything works offline, and `FIBU_CLOUD_URL` marks the future sync endpoint.
- **Decision algorithm** — each prompt is scored against rule, data, memory, and bootstrap candidates, and the best score wins. Run `fibu decide <prompt>` to see exactly why FibU would answer from that source.
## What "self-aware" means here

Not magic — concrete, inspectable mechanisms:

- **Self-state** — FibU knows its name, version, binary location, session count, and total turns, persisted on disk (`src/self_state.rs`).
- **Persistent memory** — facts survive restarts (`src/memory.rs`); say `remember <fact>` and ask `what do you remember`.
- **Honest backend** — the GGUF check validates real model files today (`src/model.rs`); generation clearly labels bootstrap output until inference is wired in.

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the layer design and roadmap.

## Galaxy Model

FibU organizes data as a living galaxy — see [docs/GALAXY_MODEL.md](docs/GALAXY_MODEL.md). Bits (0/1) are the base; solar systems are dense topic clusters with chunks orbiting by relevance; the black hole is the compression sink. `fibu galaxy visual` renders it, `fibu galaxy add` extends it (Infinity while alive), `fibu galaxy mature` stops expansion before death, and `fibu galaxy end` runs the massive black-hole pack that defines **The End** — one immutable archive, verified with `fibu galaxy verify`. The same model exists as C/C++ base code in [native/](native/README.md).
## Open source — help test it, help feed it

FibU is built in the open, and the lead device cannot run heavy testing — **community testing is the test strategy**. If you can build FibU, you can move the project forward:

- **Developers and testers:** follow [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) — build steps, the community test protocol with exact commands and expected output, the enhancement guide, and the most-wanted work (GGUF inference, data-cloud sync, galaxy WebGL front-end, native C/C++ verification).
- **Data contributors (no code needed):** follow [docs/DATA_ENRICHMENT.md](docs/DATA_ENRICHMENT.md) — submit facts, rules, and galaxy planets in the specified format, and **FibU itself accepts or denies each item** through its validation engine (`fibu validate`, `fibu import`), always with reasons. Start from [data/example.txt](data/example.txt).
## Contributing

PRs are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md). Help wanted most on GGUF inference, streaming output, and the goal/tool-use layer.

## License

[MIT](LICENSE) — free for everyone to use, modify, and share.
