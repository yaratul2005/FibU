<p align="center">
  <img src="docs/assets/banner.svg" alt="FibU — Standalone Self-Aware LLM Binary" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.7.0-1d6f5f?style=flat-square" alt="Version 0.2.0">
  <img src="https://img.shields.io/badge/language-Rust-d9a441?style=flat-square" alt="Rust">
  <img src="https://img.shields.io/badge/base%20model-C%20%2F%20C%2B%2B-405149?style=flat-square" alt="C and C++ base model">
  <img src="https://img.shields.io/badge/license-MIT-1d6f5f?style=flat-square" alt="MIT License">
  <img src="https://img.shields.io/badge/status-open%20source-d9a441?style=flat-square" alt="Open Source">
</p>

# FibU

The optional [Owner Companion](docs/OWNER_COMPANION.md) adds voice conversation, camera observations and source-linked research on Windows and Kaggle. Its Kaggle notebook can host a live galaxy web view through an authenticated ngrok HTTPS tunnel.

### Owner Companion on Windows and Kaggle

On Windows, build and start voice conversation and local camera observation with

```powershell
cargo build --release
python -m pip install opencv-python
.\target\release\fibu.exe companion start --internet --camera 0
```

For Kaggle, open and run the [FibU Owner Companion notebook](notebooks/FibU_Owner_Companion_Kaggle.ipynb) in a private interactive session with Internet enabled. Save a rotated ngrok token in Kaggle Secrets under the label `ngrokauth`; the notebook reads it without printing it and displays a private HTTPS pairing link. The full-screen voice-first galaxy supports English and Bangla recognition and displays no chat transcript. Spoken owner approval and corrections become persistent response examples for exact repeat questions. This adapts response memory; it does not fine-tune a language model. Unanswered topics can trigger concurrent Wikipedia, Wikidata and OpenAlex lookups. Camera frames go to Kaggle for in-memory analysis. See the [companion guide](docs/OWNER_COMPANION.md) for the learning loop and data files.

```python
!git clone https://github.com/yaratul2005/FibU.git
%cd FibU
!cargo build --release
```

```python
import subprocess

result = subprocess.run(
    ["./target/release/fibu", "companion", "chat", "--internet"],
    input="My name is Ratul\nTell me about quantum physics\nTell me more\nexit\n",
    text=True,
    capture_output=True,
)
print(result.stdout)
print(result.stderr)
```

Omit `--internet` for local-only topic retrieval. Notebook sessions can be temporary, so preserve the owner file and other desired state if you need them after the session ends. See the [companion guide](docs/OWNER_COMPANION.md) for commands and privacy details.

The optional [Knowledge Cosmos](docs/COSMOS.md) adds an animated webview, internet exploration, topic galaxies and reversible black-hole review.

The optional [Mind Cortex](docs/MIND_CORTEX.md) collects text, images, video and audio with continuous workers and a shared Uni-Mind index.

The [Terminal Universe](docs/TERMINAL_UNIVERSE.md) displays this knowledge as a full-screen, zoomable binary vortex.

The [Forge](docs/FORGE.md) compiles and tests candidate C/C++ code from a code model and keeps only what passes, with an unattended [Kaggle notebook](notebooks/FibU_Forge_Kaggle.ipynb). FibU verifies and remembers the code; it does not write it.

**FibU is a standalone artificial-life research playground.** One executable. No server. No account. No required network. It runs locally, remembers across sessions, learns explicit rules, stores knowledge in a local data cloud, organizes data as a living galaxy, and can inspect its own state.

> **Created and maintained by [Yaser Ahmmed Ratul](https://yaratul.com)** · Bangladesh · Portfolio: [yaratul.com](https://yaratul.com)

> **Current status:** v0.7. FibU includes persistent memory, rules, indexed retrieval, and a CPU Llama decoder for supported GGUF tensors. A model-independent heartbeat is available through `fibu life`. Optional GGUF text generation and chat are available through `fibu model`. See the [GGUF guide](docs/GGUF_INFERENCE.md).

---

## Contents

- [Why FibU](#why-fibu)
- [Quick Start](#quick-start)
- [Core Systems](#core-systems)
- [Galaxy Model](#galaxy-model)
- [Commands](#commands)
- [Data Enrichment](#data-enrichment)
- [Development](#development)
- [Project Structure](#project-structure)
- [Roadmap](#roadmap)
- [Author](#author)
- [License](#license)

## Documentation Map

The full project context lives in Markdown beside this README:

- [docs/PROJECT_STRUCTURE.md](docs/PROJECT_STRUCTURE.md) - **start here**: the complete repository map, every directory and file explained.
- [docs/CORE_SYSTEMS.md](docs/CORE_SYSTEMS.md) - every internal core by name (Self-State, Memory, Self-Learning, Data Cloud, Decision, Validation, DNA/RNA, Galaxy, Model, Brain, Endless Void, Harness, Errors, Binary, Nebula Eye, GPU, Speech/Audio): purpose, knowledge value, use, and test for each.
- [docs/TESTING_GUIDE.md](docs/TESTING_GUIDE.md) - use and test guidelines: exact commands, expected output, and the acceptance summary for community testers.
- [docs/UNIVERSE_BIGBANG.md](docs/UNIVERSE_BIGBANG.md)
- [docs/HARDWARE_SYNC.md](docs/HARDWARE_SYNC.md) - hardware sync, auto-detection, capabilities, issue checks, and guarded free-hand driver access. - the Universe coordinator, simulated quantum process, calibration units, unlock stages, and the BigBang trigger (99% power at full unlock).
- [docs/NEURO_RUNTIME.md](docs/NEURO_RUNTIME.md) - realtime neural matrix, context routing, possibility scores and scoped self-repair.
- Deep specs: [Architecture](docs/ARCHITECTURE.md) - [Development](docs/DEVELOPMENT.md) - [Data Enrichment](docs/DATA_ENRICHMENT.md) - [DNA/RNA Model](docs/DNA_RNA_MODEL.md) - [Galaxy Model](docs/GALAXY_MODEL.md) - [Algorithms and Datapaths](docs/ALGORITHMS_AND_DATAPATHS.md) - [Nebula Eye](docs/NEBULA_EYE.md)

## Visual System

<p align="center">
  <img src="docs/assets/architecture-graph.svg" alt="FibU datapath concept graph" width="100%">
</p>

<p align="center">
  <img src="docs/assets/mind-map.svg" alt="FibU connected mind concept graph" width="100%">
</p>

> The visual language of FibU is black, gold, and white: black for the void, gold for energy and value, white for clarity. Every graph maps to real code and commands in the sections below.

## Why FibU

FibU is an open experiment in building a small AI system that behaves like a living local organism instead of a stateless prompt box.

- **Standalone by design** — the bootstrap build uses only the Rust standard library, so it compiles offline and produces one binary.
- **Self-aware in concrete terms** — FibU knows its binary path, version, session count, turn count, memory, rules, data, and galaxy state.
- **Self-learning rules** — teach it directly, or let repeated prompts promote answers into weighted rules.
- **Explainable decisions** — `fibu decide` prints the score trace behind rule, data, memory, or bootstrap answers.
- **Validation before storage** — contributor data is accepted or denied by rules R1–R6, with reasons.
- **Galaxy memory model** — data becomes dense solar systems, then black-hole compression, then a final immutable **The End** pack.

Sensory frameworks (Nebula Eye vision, GPU contract with WGSL kernels, speech and sound) are defined in [docs/NEBULA_EYE.md](docs/NEBULA_EYE.md).

## Life engine

FibU's [life engine](docs/LIFE_ENGINE.md) runs a persistent heartbeat on a
CPU without a language model. It observes local state, tests retrieval,
and adjusts simulated energy, curiosity and mood. These variables guide
its next action. The engine currently runs bounded sessions.
Use `fibu life recall` and `fibu life feedback` to evaluate retrieval on
your own questions and retain relevance judgments.

```bash
./target/release/fibu life run --ticks 10 --interval-ms 1000
./target/release/fibu life status
```

## Quick Start

```bash
git clone https://github.com/yaratul2005/FibU.git
cd FibU
cargo build --release

./target/release/fibu self
./target/release/fibu ask "who are you"
./target/release/fibu ask "remember my project is FibU"
./target/release/fibu chat
```

On Windows, the binary is `target\release\fibu.exe`.

Windows without Visual C++ Build Tools:

```bash
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu build --release
```

Run the test suite:

```bash
cargo test --release
```

At the time of writing, the suite contains over 90 unit tests covering validation, learning, memory decisions, GGUF checks, data search, bit packing, compression, DNA/RNA matching, anti-duplication, the harness registry, the Endless Void hunger loop with BlackSID counters, error sustain, the vault cipher, the pure binary toolkit, the Nebula Eye vision/GPU/speech frameworks, the Universe coordinator with quantum process, calibration units, and the BigBang trigger, hardware sync with free-hand driver access, and the full galaxy lifecycle.

Full algorithmic definitions, datapaths, and the compression spec live in [docs/ALGORITHMS_AND_DATAPATHS.md](docs/ALGORITHMS_AND_DATAPATHS.md).

## Core Systems

FibU is layered so every behaviour can be inspected from the terminal.

| Layer | Module | Responsibility |
|---|---|---|
| Self-state | `src/self_state.rs` | Identity, binary path, sessions, turns |
| Memory | `src/memory.rs` | Persistent facts across restarts |
| Rules | `src/learn.rs` | Taught and auto-learned weighted rules |
| Data cloud | `src/data.rs` | Searchable local-first chunk store |
| Decisions | `src/decision.rs` | Explainable action scoring |
| Validation | `src/validate.rs` | Accept / deny contributor data |
| DNA / RNA | `src/dna.rs` | Genes, fingerprints, RNA match, anti-duplication |
| Harness | `src/harness.rs` | Internet data intake registry and staging |
| Galaxy | `src/galaxy.rs` | Solar systems, black hole, lifecycle, The End |
| Brain | `src/brain.rs` | Auto-collect status, visual, vault encryption |
| Endless Void | `src/void.rs` | Hunger loop, BlackSID cycles, bounded crawl |
| Errors | `src/errors.rs` | Problem dictionary + error sustain log |
| Binary | `src/binary.rs` | Pure binary toolkit (text <-> bits, hex)
| Nebula Eye | `src/vision.rs` | Image algorithms, motion, blobs, PPM/PGM |
| GPU | `src/gpu.rs` | Backend trait, kernels, wgpu dependency contract |
| Speech/Audio | `src/speech.rs`, `src/audio.rs` | Talk plans, tone WAV, hear analysis (RMS/VAD)
| Quantum | `src/quantum.rs` | Simulated qubit process, super functions |
| Calibration | `src/calibration.rs` | CU-1..CU-3 self-development tuning |
| Universe | `src/universe.rs` | Power, unlock stage, BigBang history |
| BigBang | `src/bigbang.rs` | Whole-mind burst trigger and manifest |
| Hardware | `src/hardware.rs` | Detection, sync, capabilities, free-hand exec |
| Model | `src/model.rs` | GGUF validation and bootstrap engine |

A normal prompt flows like this:

```text
prompt
  -> remember? store fact + data chunk
  -> validate contributor input
  -> decision scores: rule / data / memory / bootstrap
  -> neural matrix records context, activation, uncertainty and chosen route
  -> answer from the winning source
  -> reinforce a rule hit, or observe for future auto-learning
```

Read the full design in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Galaxy Model

The Galaxy Model turns storage into a visual lifecycle. Bits `0` and `1` are the base. Data chunks become planets orbiting stars. Dense clusters are solar systems. The black hole is the compression sink. Life expands while alive, stops before death, collapses, and ends in one packed archive.

```text
Embryo -> Birth -> Expanding -> Mature -> Collapsing -> TheEnd
 bits      seed     Infinity ON   stop       black hole    final pack
```

```bash
fibu galaxy add stars shine over the ocean
fibu galaxy visual
fibu galaxy mature
fibu galaxy collapse
fibu galaxy end
fibu galaxy verify
```

<p align="center">
  <img src="docs/assets/galaxy-concept.svg" alt="FibU galaxy concept graph" width="100%">
</p>

Full definitions live in [docs/GALAXY_MODEL.md](docs/GALAXY_MODEL.md). The same pack format is mirrored in the C/C++ base code under [native/](native/README.md).

## Commands

| Command | Purpose |
|---|---|
| fibu neuro status/think/run/reset | Inspect the recurrent brain matrix, live context, simulated quantum units, FODM and self-repair |
| `fibu self` | Show identity, memory, rules, data, and galaxy state |
| `fibu ask <prompt...>` | Ask one question |
| `fibu chat` | Start the interactive REPL |
| `fibu decide <prompt...>` | Print the decision score trace |
| `fibu teach <trigger> => <reply>` | Teach a rule |
| `fibu rules` | List rules with weight and hit count |
| `fibu feedback <rule-id> good` or `bad` | Adjust a rule's weight from explicit feedback |
| `fibu data add <text...>` | Add a validated data chunk |
| `fibu data search <words...>` | Search the data cloud |
| `fibu validate <text...>` | Ask if data would be accepted |
| `fibu dna <text...>` | Show DNA genes, fingerprint, RNA strand |
| `fibu match <A> => <B>` | RNA match score and duplicate verdict |
| `fibu harness ...` | Register and run internet data sources |
| `fibu brain` | Brain status: auto-collect, visual, vault, errors |
| `fibu void run [--cycles N]` | Endless Void hunger loop (BlackSID cycles) |
| `fibu vault lock/unlock` | Vault encryption for knowledge chunks |
| `fibu errors [diagnose]` | Problem dictionary + sustained errors |
| `fibu binary encode/decode` | Pure binary conversion toolkit |
| `fibu eye ...` | Nebula Eye: process, detect, live (synthetic source) |
| `fibu gpu status/kernels` | GPU framework and WGSL kernel registry |
| `fibu hear <wav>` / `fibu talk` | Audio analysis / speech plan + tone WAV |
| `fibu universe [calibrate]` | Universe power and unlock stage |
| `fibu quantum measure/rank` | Quantum simulator and super functions |
| `fibu bigbang trigger [--power 99]` | Whole-mind burst at granted power |
| `fibu hardware ...` | Detect, sync, capabilities, issue check, free-hand |
| `fibu import <file>` | Import `DATA` / `RULE` / `PLANET` lines |
| `fibu galaxy visual` | Render the galaxy as terminal text |
| `fibu galaxy end` | Create The End pack |
| `fibu galaxy verify` | Verify digest and decompression |
| `fibu memory` / `fibu forget` | Inspect or clear persistent memory |
| `fibu run --model <file.gguf>` | Chat with a supported GGUF model |
| `fibu life status/run/pause/resume` | Inspect and control the persistent heartbeat |
| `fibu forge status/init/verify/ingest/selftest` | Verify candidate C/C++ code against test oracles and keep what passes |

Useful environment variables: `FIBU_MODEL`, `FIBU_MEMORY`, `FIBU_SELF`, `FIBU_RULES`, `FIBU_DATA`, `FIBU_GALAXY`, `FIBU_HARNESS`, and `FIBU_CLOUD_URL`.

Neural state defaults to fibu-neuro.tsv. Set FIBU_NEURO to choose a different state file.

## Universe and BigBang at a Glance

<p align="center">
  <img src="docs/assets/growth-graph.svg" alt="FibU BigBang growth graph" width="100%">
</p>

The Universe coordinator calibrates the whole mind and unlocks BigBang power by growth stage. A young mind requesting 99% receives only its earned cap; a fully grown Universe-stage mind bursts at the full 99%. See [docs/UNIVERSE_BIGBANG.md](docs/UNIVERSE_BIGBANG.md).

## Internet research

Register public HTTPS text sources and run periodic intake with the [research guide](docs/INTERNET_RESEARCH.md). The runner uses curl and preserves source URLs.

## The Endless Void, Brain, and Errors

- **Endless Void** (`fibu void run [--cycles N] [root...]`) - the realtime hunger loop: cycles through registered harness files + given roots, enriches everything via validate -> DNA -> anti-dup, persists counters, and never dies on bad data. Each loop is a **BlackSID** (`BLACKS-000001`, ...). `--cycles 0` loops until Ctrl+C.
- **Brain** (`fibu brain`) - one-screen health: auto-collection status, galaxy visual state, vault readiness, and the sustained-error report.
- **Vault encryption** (`fibu vault lock/unlock`, key from `FIBU_VAULT_KEY`) - educational xorshift stream cipher with integrity tag; honest scope note in `src/brain.rs`.
- **Smart errors** (`fibu errors`, `fibu errors diagnose <text>`) - problem dictionary (P001-P999) with cause and fix for every sustained error, plus an append-only error log with escalation counters.

## Data Enrichment

Anyone can feed FibU data without writing code. FibU validates every item itself and answers `ACCEPTED` or `DENIED` with reasons.

```text
DATA|source|the capital of France is Paris
RULE|capital of France|Paris
PLANET|stars shine over the ocean at night
```

```bash
fibu import data/example.txt
```

The complete method, validation table, examples, and quality rules are in [docs/DATA_ENRICHMENT.md](docs/DATA_ENRICHMENT.md).

## Development

The [GGUF CPU inference guide](docs/GGUF_INFERENCE.md) covers optional text and token-ID generation, supported formats and current limitations.

Evaluate keyword retrieval with the [retrieval benchmark](docs/RETRIEVAL_BENCHMARK.md).

FibU is developed in the open. The lead device cannot run heavy testing, so community testing is part of the project design.

- **Developers:** start with [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).
- **Testers:** run the community test protocol and open a Test Report issue.
- **Data contributors:** follow [docs/DATA_ENRICHMENT.md](docs/DATA_ENRICHMENT.md).
- **Native developers:** try the C/C++ model in [native/](native/README.md).

Most wanted work:

1. Expand the life engine with evaluated experiments and persistent learning.
2. Data-cloud sync transport behind `FIBU_CLOUD_URL`.
3. Canvas or WebGL galaxy front-end for visual development.
4. Compile verification for the native C/C++ base on Linux, macOS, and Windows.
5. Streaming output and context-window management.

## Project Structure

```text
FibU/
|-- Cargo.toml
|-- README.md
|-- LICENSE
|-- CONTRIBUTING.md
|-- data/
|   `-- example.txt
|-- docs/
|   |-- ARCHITECTURE.md
|   |-- DNA_RNA_MODEL.md
|   |-- DEVELOPMENT.md
|   |-- DATA_ENRICHMENT.md
|   |-- GALAXY_MODEL.md
|   |-- ALGORITHMS_AND_DATAPATHS.md
|   |-- NEBULA_EYE.md
|   |-- UNIVERSE_BIGBANG.md
|   |-- HARDWARE_SYNC.md
|   `-- assets/banner.svg
|-- native/
|   |-- include/galaxy.h
|   |-- include/galaxy.hpp
|   |-- src/galaxy.c
|   |-- src/galaxy.cpp
|   `-- examples/demo.c
`-- src/
    |-- main.rs
    |-- config.rs
    |-- self_state.rs
    |-- memory.rs
    |-- learn.rs
    |-- data.rs
    |-- decision.rs
    |-- validate.rs
    |-- dna.rs
    |-- harness.rs
    |-- galaxy.rs
    |-- binary.rs
    |-- brain.rs
    |-- void.rs
    |-- errors.rs
    |-- vision.rs
    |-- gpu.rs
    |-- audio.rs
    |-- speech.rs
    |-- quantum.rs
    |-- calibration.rs
    |-- universe.rs
    |-- bigbang.rs
    |-- hardware.rs
    `-- model.rs
```

## Roadmap

- [x] Standalone Rust binary with zero external crates
- [x] Persistent memory and self-state
- [x] Self-learning and auto-learning rules
- [x] Data cloud with decision traces
- [x] Validation engine for contributor data
- [x] Galaxy Model with black-hole compression and The End pack
- [x] C/C++ base code model
- [x] DNA/RNA enrichment, hashing, anti-duplication, internet data harness
- [x] Brain (auto-collect, visual, vault), Endless Void + BlackSID loops
- [x] Smart error dictionary + error sustain
- [x] Nebula Eye base frameworks (vision, GPU contract, speech/sound)
- [x] Universe coordinator, quantum process, calibration, BigBang (99%)
- [x] Hardware sync, capabilities, issue checks, free-hand mode
- [x] Optional GGUF text inference for supported Llama models
- [x] Model-independent heartbeat and local retrieval experiments
- [ ] Data-cloud remote sync
- [ ] Galaxy WebGL / canvas visual front-end
- [ ] Tool use, goals, and long-running autonomous sessions

## Author

**Yaser Ahmmed Ratul**  
Bangladesh  
Portfolio: [yaratul.com](https://yaratul.com)  
GitHub: [yaratul2005](https://github.com/yaratul2005)

FibU is created and maintained by Yaser Ahmmed Ratul as an open-source research project from Bangladesh.

## License

[MIT](LICENSE) — free for everyone to use, modify, and share.
