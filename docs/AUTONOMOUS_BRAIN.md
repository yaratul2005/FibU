# Autonomous Brain (`fibu auto`) — Zero Paid APIs

`fibu auto` connects FibU's local cores into one closed, resumable, zero-paid-API self-learning loop with a live 3D blue/yellow atom brain visualizer.

## How the loop works

```text
frontier queue (topics, Wikipedia links, extracted concepts, user gaps)
  -> search open keyless APIs (Wikipedia EN/BN, Wikidata, OpenAlex, arXiv, harness URLs, optional SearXNG)
  -> validate (R1..R6) & DNA/RNA anti-duplication
  -> analyze (cross-source corroboration, negation/number conflict check, definition extraction)
  -> harness & learn (DataCloud, Galaxy, Void BlackSID, Yellow -> Blue promotion, low-weight Rules)
  -> visualize (live /api/brain or standalone HTML5 snapshot)
```

## Color model

- **Static atoms** — immutable, DNA-fingerprinted knowledge chunks with source URLs.
- **Yellow (new harnessing stage)** — pending frontier topics on tilted outer orbital rings and newly collected single-source atoms.
- **Blue (persona & consolidated mind)** — atoms corroborated by **2+ independent source domains**, promoted rules, persistent owner memory, and reinforced clusters.
- **Quarantine (pink/red)** — overlapping claims with negation flips or conflicting numbers, held out of rule promotion for review.
- **Golden core** — synthesis hub displaying active cycles and state.

## Zero-paid-API sources

| Engine | API | What it adds |
|---|---|---|
| `wikipedia-en` / `wikipedia-bn` | MediaWiki search API | Extracts, revision URLs, internal **links** for graph hopping |
| `wikidata` | `wbsearchentities` | Structured entity descriptions |
| `openalex` | OpenAlex Works API | Academic papers + reconstructed abstracts |
| `arxiv` | arXiv Atom XML API | Physics, math, CS, and AI paper summaries |
| `searxng` | Optional `FIBU_SEARXNG_URL` | Self-hosted general web metasearch (no API key) |
| `harness` | Registered HTTPS URLs | Plain-text sources managed by `fibu harness` |

No paid API keys are required. FibU uses the optional system `curl` executable, honors timeouts/size limits, and never bypasses CAPTCHAs, paywalls, or anti-bot gates.

## Commands

```sh
# Build with optional C/C++ native packed-bits kernel
cargo build --release --features native-bits

# ONE COMMAND — zero manual input, infinite multi-engine self-enrichment loop!
# Each cycle queries up to 3 independent keyless engines on the same topic,
# cross-checks them to turn yellow atoms blue, extracts new leads, and auto-updates brain.html.
./target/release/fibu auto start --export brain.html

# Bounded test run (e.g. 10 cycles) or stop anytime with Ctrl+C / pause
./target/release/fibu auto start --cycles 10 --interval-ms 3000 --export brain.html
./target/release/fibu auto status
./target/release/fibu auto pause
./target/release/fibu auto resume

# Optional: steer curiosity manually if you want a specific topic prioritized
./target/release/fibu auto enqueue "general relativity"

# Optional: analyze existing local data or run offline
./target/release/fibu auto analyze
./target/release/fibu auto run --local data/example.txt

# Visualize live in a browser or export a standalone Kaggle HTML snapshot
./target/release/fibu auto serve --port 8766
./target/release/fibu auto export brain.html
```

## Kaggle workflow

Open [notebooks/FibU_Autonomous_Brain_Kaggle.ipynb](../notebooks/FibU_Autonomous_Brain_Kaggle.ipynb) in a Kaggle notebook with Internet enabled to build, run `fibu auto`, and display the interactive `brain.html` inline. Save `fibu-*.txt` and `fibu-auto.*` files as notebook outputs to keep your brain's memory between sessions.

## Environment variables

- `FIBU_AUTO` — main state path (default: `fibu-auto.txt`; companions: `.frontier.tsv`, `.atoms.tsv`).
- `FIBU_SEARXNG_URL` — optional HTTPS endpoint of a self-hosted SearXNG instance for open web search.
- `FIBU_CREATOR` — creator label shown in the brain snapshot.

## Honesty boundary

`fibu auto` performs deterministic lexical/graph learning, cross-source corroboration heuristics, and inspectable rule/memory growth over free public APIs. It does not fine-tune LLM weights or claim biological consciousness.
