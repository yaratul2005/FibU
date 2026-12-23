# FibU Architecture

## Goal

One standalone binary that runs a local LLM, remembers across sessions, and can inspect its own state — no server, no account, no required network.

## Layers

1. **Binary / CLI** (`src/main.rs`) — `self`, `ask`, `chat`, `run`, `decide`, `teach`, `rules`, `data`, `memory`.
2. **Self-state** (`src/self_state.rs`) — identity, binary path (`current_exe`), session count, total turns. Persisted in `fibu-self.txt`.
3. **Memory** (`src/memory.rs`) — persistent facts, one per line in `fibu-memory.txt`.
4. **Self-learning rules** (`src/learn.rs`) — explicit rules `id|trigger|response|weight|hits` in `fibu-rules.txt`. Taught rules start at weight 1.0; a prompt observed 3 times auto-promotes its last response into a rule (weight 0.8). Every rule hit reinforces the weight (+0.05, cap 5.0).
5. **Data cloud** (`src/data.rs`) — local-first unified store: memory facts, rule responses, and added documents become searchable chunks `id|source|tags|text` in `fibu-data.txt`, ranked by word overlap. `FIBU_CLOUD_URL` marks where remote sync plugs in; offline is the default.
6. **Decision algorithm** (`src/decision.rs`) — explainable action selection. Candidates (Clarify, UseMemory, UseRule, UseData, Bootstrap) are scored per prompt and the max wins; `fibu decide <prompt>` prints the full scoring trace.
7. **Model backend** (`src/model.rs`, `src/gguf.rs`, `src/tensor.rs`, `src/llama.rs`) — a CPU Llama decoder supports token-ID generation for a subset of GGUF tensors. Text chat still uses the bootstrap engine. See [GGUF inference](GGUF_INFERENCE.md).

## How a prompt flows

```
prompt → remember? → store fact + data chunk
       → decision::decide (rule / data / memory / bootstrap scores)
       → answer from the winning source
       → rule hit? reinforce weight · new prompt? observe for auto-learning
```

## Honesty rule

The bootstrap engine labels its output as such. Learned rules and data chunks are real, inspectable behaviour; weight-based GGUF generation is not faked.

## Next milestones

- Add tokenization and decoding to connect GGUF inference to text chat.
- Remote sync transport for the data cloud behind `FIBU_CLOUD_URL`.
- Streaming output, context window management, goals and tool use.
