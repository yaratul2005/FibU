# Autonomous Brain (`fibu auto`) — Public-Source Research

`fibu auto` connects FibU's local cores into a resumable self-learning loop with a live 3D blue/yellow atom brain visualizer. It is software, not a conscious being: “self-learning” means collecting, validating, organizing, and retrieving attributed information, not subjective experience or model-weight training.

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

# Long-running public-source exploration; stop with Ctrl+C or `fibu auto pause`.
# Each cycle queries up to 3 engines for one topic, then waits 60 seconds.
./target/release/fibu auto start --interval-ms 60000 --max-chunks 5000 --export brain.html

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

## Kaggle newborn workflow

Open [notebooks/FibU_Autonomous_Brain_Kaggle.ipynb](../notebooks/FibU_Autonomous_Brain_Kaggle.ipynb) in a Kaggle notebook with Internet enabled. It starts by printing FibU's actual local self-description, then prioritizes questions about FibU, software learning, AI, and evidence about consciousness. It starts an ongoing loop at one topic per minute, exports the brain snapshot after each cycle, and lets you refresh a status/visualization cell or stop politely. Save the `fibu-*.txt` and `fibu-auto.*` files under `/kaggle/working` if you want to resume in another session.

This is not access to or a crawl of the whole internet. The notebook selects Wikipedia, Wikidata, OpenAlex, and arXiv public APIs, queries at most three engines per topic, and caps accepted chunks at 5,000 by default. Sources are attributed and filtered locally; results can still be incomplete or wrong. The loop ends when stopped, the Kaggle kernel ends, or the chunk cap is reached. It does not collect the notebook user's personal identity.

## Environment variables

- `FIBU_AUTO` — main state path (default: `fibu-auto.txt`; companions: `.frontier.tsv`, `.atoms.tsv`).
- `FIBU_SEARXNG_URL` — optional HTTPS endpoint of a self-hosted SearXNG instance for open web search.
- `FIBU_CREATOR` — creator label shown in the brain snapshot.

## Honesty boundary

`fibu auto` performs deterministic lexical/graph learning, cross-source corroboration heuristics, and inspectable rule/memory growth over free public APIs. It does not fine-tune LLM weights or claim biological consciousness.
