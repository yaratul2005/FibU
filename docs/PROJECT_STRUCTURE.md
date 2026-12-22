# FibU Project Structure

The complete map of the repository. Start here to learn where everything
lives, then read [CORE_SYSTEMS.md](CORE_SYSTEMS.md) for what each internal
core does and [TESTING_GUIDE.md](TESTING_GUIDE.md) for how to exercise it.

```text
FibU/
|-- README.md                  Project front page (banner, quick start, commands)
|-- LICENSE                    MIT license
|-- CONTRIBUTING.md            Short contribution rules
|-- Cargo.toml / Cargo.lock    Rust package: fibu v0.5.0, zero external crates
|-- .gitignore                 Ignores target/, model files, runtime state files
|
|-- src/                       THE SHIPPING BINARY (Rust, std-only)
|   |-- main.rs                CLI entry, chat REPL, command wiring, import pipeline
|   |-- config.rs              Env config: FIBU_MODEL/MEMORY/SELF/RULES/DATA/GALAXY/HARNESS/VOID/ERRORS
|   |-- self_state.rs          SELF-STATE CORE: identity, exe path, sessions, turns
|   |-- memory.rs              MEMORY CORE: persistent facts (fibu-memory.txt)
|   |-- learn.rs               SELF-LEARNING CORE: taught + auto-learned rules, hash index
|   |-- data.rs                DATA CLOUD CORE: searchable chunks, DNA anti-duplication
|   |-- decision.rs            DECISION CORE: scored rule/data/memory/bootstrap choice
|   |-- validate.rs            VALIDATION CORE: accept/deny engine (rules R1-R6)
|   |-- dna.rs                 DNA/RNA CORE: genes, fingerprints, RNA match
|   |-- harness.rs             HARNESS CORE: internet data source registry + staging
|   |-- void.rs                ENDLESS VOID CORE: hunger loop state, BlackSID, file crawl
|   |-- brain.rs               BRAIN CORE: auto-collect status, visual state, vault cipher
|   |-- errors.rs              ERROR CORE: problem dictionary (P001-P999), sustain log
|   |-- binary.rs              BINARY CORE: pure binary toolkit (bits, hex, text)
|   |-- galaxy.rs              GALAXY CORE: solar systems, black hole, lifecycle, FIBUEND1 pack
|   |-- model.rs               MODEL CORE: GGUF validation + bootstrap engine
|   |-- vision.rs              NEBULA EYE CORE: image algorithms, motion, blobs, PPM/PGM
|   |-- gpu.rs                 GPU CORE: backend trait, kernel registry, wgpu contract
|   |-- audio.rs               AUDIO CORE: WAV PCM16 IO, RMS, peak, VAD segments
|   `-- speech.rs              SPEECH CORE: speech plans, tone-coded talk, hear reports
|
|-- native/                    C / C++ BASE CODE MODEL (same formats as Rust)
|   |-- include/               galaxy.h/.hpp, dna.h/.hpp, binary.h/.hpp, vision.h/.hpp
|   |-- src/                   galaxy.c/.cpp, dna.c/.cpp, binary.c/.cpp, vision.c/.cpp
|   |-- examples/demo.c        Runnable C demo (bits, codec, DNA, lifecycle)
|   |-- Makefile               make demo / make cpp
|   `-- README.md              Native build notes (needs any C11/C++17 compiler)
|
|-- shaders/                   GPU COMPUTE KERNELS (WGSL, for the wgpu milestone)
|   |-- grayscale.wgsl         Luminance kernel
|   |-- sobel.wgsl             Edge kernel
|   `-- frame_diff.wgsl        Live motion kernel
|
|-- docs/                      KNOWLEDGE BASE (all markdown, shown with the README)
|   |-- PROJECT_STRUCTURE.md   This file: the full map
|   |-- CORE_SYSTEMS.md        Every core: purpose, use, test, learning value
|   |-- TESTING_GUIDE.md       Use + test guidelines per core, community protocol
|   |-- ARCHITECTURE.md        Layer design and prompt flow
|   |-- DEVELOPMENT.md         Developer guide, enhancement rules, most-wanted work
|   |-- DATA_ENRICHMENT.md     Contributor data formats, validation, enrichment method
|   |-- DNA_RNA_MODEL.md       DNA enrichment, hash tech, RNA match, solar rules S1-S7
|   |-- GALAXY_MODEL.md        Infinity, dense solar systems, black hole, life, The End
|   |-- ALGORITHMS_AND_DATAPATHS.md  Algorithm table, datapaths, compression spec
|   |-- NEBULA_EYE.md          Vision, GPU dependency contract, speech/sound frameworks
|   |-- assets/banner.svg      README banner (black/gold/white)
|   |-- assets/architecture-graph.svg  Datapath concept graph
|   |-- assets/mind-map.svg    Connected mind concept graph
|   |-- assets/galaxy-concept.svg    Galaxy + lifecycle concept graph
|   `-- assets/growth-graph.svg      BigBang growth/power concept graph
|
|-- data/
|   `-- example.txt            Sample contributor dataset (fibu import data/example.txt)
|
|-- tools/
|   |-- smoke.sh / smoke.ps1   One-command community smoke tests
|   |-- contribute-template.txt Starter file for data PRs
|   `-- README.md              Tool index
|
`-- .github/
    |-- PULL_REQUEST_TEMPLATE.md
    `-- ISSUE_TEMPLATE/        test-report.md, bug_report.md, data-contribution.md
```

## How the pieces fit (one prompt's journey)

```text
you -> main.rs -> validate -> dna -> decision -> {learn | data | memory | model}
                     |          |          |
                  errors      galaxy    brain (status/vault)
                  (sustain)   (void/harness feed it; black hole ends it)
```

## Runtime state (never committed)

`fibu-*.txt` files and `fibu-galaxy.end` are created next to where you run
the binary (or where the `FIBU_*` env vars point). They are plain text,
human-inspectable, and covered by `.gitignore`.

## Learning path through the structure

1. `README.md` — what FibU is and how to run it.
2. This file — where everything is.
3. `CORE_SYSTEMS.md` — what each core is for and how to test it.
4. `docs/GALAXY_MODEL.md` + `docs/DNA_RNA_MODEL.md` — the two big ideas.
5. `docs/NEBULA_EYE.md` — the sensory frameworks.
6. `native/` — the same ideas at the C/C++ metal level.
