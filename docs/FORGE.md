# Forge: verified C/C++ code collection

The forge lets FibU collect code that has been **compiled and tested**. A producer proposes C++ function bodies. `fibu forge verify` keeps only the ones whose test oracle passes, and `fibu forge ingest` makes them findable in the data cloud.

## What it is and is not

- **FibU does not write the code.** A code model (the Kaggle driver loads one from Hugging Face) or a person writes candidates. FibU is the verifier and the memory.
- Nothing is trained. No model weights change and nothing here is evidence of consciousness. A solved task means one candidate passed that task's asserts.
- **HumanEval is a public benchmark.** Models have probably seen it. Use it as a curriculum with a ready-made oracle, and do not report the pass rate as FibU's capability.
- The screen below is **not a sandbox**. Run candidates only in a disposable environment such as a Kaggle session.

## Layout

All state lives under `FIBU_FORGE` (default `fibu-forge/`).

```text
tasks/<name>/prompt.cpp   includes + doc comment + signature, ends at the opening `{`
tasks/<name>/tests.cpp    starts with the closing `}`, then oracles and main() with asserts
tasks/<name>/source.txt   where the task came from (first line is the label)
candidates/<name>/N.cpp   one proposed function BODY per file (no signature)
candidates/<name>/N.cpp.log   PASS, or FAIL <stage> plus compiler/runtime output
solved/<name>.cpp         the full verified program (prompt + body + tests)
solved.tsv                name|fingerprint|candidate|bytes|unix time|source
ingested.tsv              solved tasks already summarised into the data cloud
```

The layout is the MultiPL-E one, so `nuprl/MultiPL-E` `humaneval-cpp` rows import directly: `prompt` and `tests` map to `prompt.cpp` and `tests.cpp`.

## Commands

| Command | Purpose |
|---|---|
| `fibu forge init` | Write the 10 built-in bit/binary tasks (popcount, bit reverse, power of two, parity, Gray code encode/decode, CRC-32, lowest set bit, next power of two, rotate) |
| `fibu forge verify [--timeout 1..120] [--limit N]` | Screen, compile and run every candidate that has no `.log` yet |
| `fibu forge status` | Task, solved and attempt counts, plus unsolved task names |
| `fibu forge ingest` | Add one short summary chunk per newly solved task to the data cloud |
| `fibu forge selftest` | Prove the verifier on fixtures: a correct body passes, and wrong, hanging, forbidden and escaping bodies are rejected |

Environment: `FIBU_FORGE` (state directory), `CXX` (compiler, default `g++`, then `c++`, then `clang++`), `FIBU_FORGE_SANITIZE=0|1` (AddressSanitizer and UBSan, default on for Linux).

## What verification does

1. **Screen** (`screen_body`): the body must have balanced braces that never close the function early, no preprocessor lines, no line continuations, digraphs, trigraphs or raw strings, and none of these identifiers: `system popen fork exec* socket fopen ofstream ifstream filesystem getenv asm dlopen open main` and a few similar. Comments and string literals are ignored when checking.
2. **Compile** `prompt + body + tests` with `-std=c++17` (plus sanitizers on Linux) in a throwaway directory, with a 120 s limit.
3. **Run** with a wall-clock limit (default 10 s). Output is read through capped buffers, so a program that prints forever cannot fill memory or disk. On Linux the process runs with an empty environment and a 1 MiB file-size limit. On Windows the known token variables are removed.
4. A program that exits 0 passes. It is copied to `solved/` and indexed.

Limits: there is no memory or network isolation, and the screen is a coarse text filter. A hostile candidate could still do damage. The Kaggle driver also removes `HF_TOKEN` and similar names from every `fibu` subprocess, so candidate code never sees the token.

## Kaggle run (no manual input)

Open `notebooks/FibU_Forge_Kaggle.ipynb`, enable Internet and a GPU, add a Kaggle Secret named `HF_TOKEN`, and run all cells. The cells install g++ and Rust, build FibU, run `forge selftest`, and start `tools/forge_driver.py`. The driver:

1. runs `forge selftest` and stops if it fails,
2. writes the built-in tasks and imports `nuprl/MultiPL-E` `humaneval-cpp`,
3. loads a code model (default `Qwen/Qwen2.5-Coder-1.5B-Instruct`; `--model` or `--backend api` change this),
4. loops: ask for bodies, verify them, and retry unsolved tasks with the last failure log in the prompt and a higher temperature,
5. optionally runs `fibu auto start` in the background (`--crawl`), then stops it and runs `forge ingest`, because both write the data cloud and must not run together.

The run stops at the `--hours` budget (default 10, inside Kaggle's session limit), the round limit, or when every task is solved. The notebook clones the public repository, so push this code to the repository first.

## Status

- Rust unit tests cover screening, task layout, path safety and status counting; the model-independent driver functions have Python tests (`tools/test_forge_driver.py`).
- The compile-and-run path needs a C++ compiler. Run `fibu forge selftest` (the notebook does this first) to prove it on your machine.
- The model loading code (`LocalModel`, `ApiModel`) and the Hugging Face dataset import have not been run end to end.
