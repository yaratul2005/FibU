# FibU tools

| Tool | Purpose |
|---|---|
| `tools/smoke.sh` / `tools/smoke.ps1` | One-command community smoke test: cargo test + binary/validate/void/galaxy lifecycle checks with a fresh temp state |
| `tools/contribute-template.txt` | Starter contribution file for non-code data PRs (see `docs/DATA_ENRICHMENT.md`) |
| `native/` | C/C++ base code for the very same algorithms (bits, galaxy codec, DNA/RNA, binary toolkit) - the framework layer for embedding FibU concepts outside Rust |
| `fibu harness run` / `fibu void run` | Continuous harvesting loops (see `docs/ALGORITHMS_AND_DATAPATHS.md`) |

Adding a tool: keep it dependency-free, make it run with a single command, and state in its header exactly what it proves.
