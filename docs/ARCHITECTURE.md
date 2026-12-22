# FibU Architecture

## Goal

One standalone binary that runs a local LLM, remembers across sessions, and can inspect its own state — no server, no account, no required network.

## Layers

1. **Binary / CLI** (`src/main.rs`) — `info`, `self`, `ask`, `chat`, `run`, `memory`, `forget`.
2. **Self-state** (`src/self_state.rs`) — identity, binary path (`current_exe`), session count, total turns. Persisted as key=value in `fibu-self.txt`.
3. **Memory** (`src/memory.rs`) — persistent facts, one per line in `fibu-memory.txt`. `remember <fact>` in chat or `ask` stores a fact.
4. **Model backend** (`src/model.rs`) — `check_gguf` validates the `GGUF` magic and version; `generate` is the bootstrap engine until tensor inference lands.
5. **Config** (`src/config.rs`) — `FIBU_MODEL`, `FIBU_MEMORY`, `FIBU_SELF` env vars plus `--model`.

## Honesty rule

The bootstrap engine labels its output as such. It proves the standalone binary, memory, and introspection loop end to end; it does not fake weight-based generation.

## Next milestones

- Wire GGUF inference behind the validated header check.
- Streaming output and context window management.
- Goals and tool use in the self-state layer.
