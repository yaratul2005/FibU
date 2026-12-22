# Contributing to FibU

Thanks for helping build a standalone, self-aware LLM binary.

## Build

```bash
cargo build --release
cargo run -- self
cargo run -- ask "who are you"
```

On Windows without Visual C++ Build Tools, use the GNU toolchain instead: `rustup toolchain install stable-x86_64-pc-windows-gnu` then `cargo +stable-x86_64-pc-windows-gnu build --release`.\n\nNo external crates are required for the bootstrap build — it compiles offline with the Rust standard library only.

## Guidelines

- Keep the binary standalone: one executable, no server, no required network.
- Keep the bootstrap engine honest: never claim GGUF weights produced text until the runner is actually wired in.
- Add a runnable check for every new command (show the command and its real output in your PR).
- Keep self-state and memory file formats backward readable.

## Roadmap help wanted

- GGUF tensor inference behind `model::check_gguf`
- Streaming token output
- Tool use and goal tracking in the self-state layer
