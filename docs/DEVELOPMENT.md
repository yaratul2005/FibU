# Developing FibU — guide for open developers and testers

FibU is developed in the open. The lead device cannot run heavy testing,
so **community testing is the test strategy**: if you can build it and run
the checks below, your report counts as real verification. Thank you.

## 1. Build

Requirements: Rust (stable). No other dependencies — the bootstrap build
uses only the standard library and compiles offline.

```bash
git clone https://github.com/yaratul2005/FibU.git
cd FibU
cargo build --release
```

Windows without Visual C++ Build Tools (our own dev machine's situation):

```bash
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu build --release
```

Native C/C++ base model (optional, mirrors the Rust pack format):

```bash
make -C native demo   # needs any C11 compiler
make -C native cpp    # needs any C++17 compiler
```

If you have a C/C++ compiler, please run these and report the result —
the lead device has none, so native builds are currently unverified there.

## 2. Test — the community test protocol

Run the unit suite first:

```bash
cargo test --release        # 96 tests at the current release: 93 pass, 3 ignored
```

Then the smoke checklist (fresh state via temp env files):

```bash
export FIBU_MEMORY=/tmp/m.txt FIBU_SELF=/tmp/s.txt FIBU_RULES=/tmp/r.txt FIBU_DATA=/tmp/d.txt FIBU_GALAXY=/tmp/g.txt
./target/release/fibu self                       # shows rules/data/galaxy lines
./target/release/fibu teach ping "=>" pong      # Learned rule #1
./target/release/fibu ask ping                   # pong
./target/release/fibu decide ping                # UseRule wins the trace
./target/release/fibu validate "water is H2O"    # ACCEPTED
./target/release/fibu validate "hi"              # DENIED (R2: too short)
./target/release/fibu galaxy add stars shine over the ocean
./target/release/fibu galaxy visual              # GALAXY [Expanding]
./target/release/fibu galaxy end                 # THE END ... singularity <digest>
./target/release/fibu galaxy verify              # pack OK
```

Report results with the **Test report** issue template: your OS, Rust
version, the exact commands, and the real output. Passing output quoted
verbatim is worth more than "works for me".

## 3. Enhance — where code goes

| Module | Owns |
|---|---|
| `src/main.rs` | CLI, chat REPL, command wiring |
| `src/validate.rs` | Accept/deny validation engine (R1–R6) |
| `src/learn.rs` | Self-learning rules (taught + auto-learned) |
| `src/data.rs` | Data cloud chunk store and search |
| `src/decision.rs` | Explainable decision scoring |
| `src/galaxy.rs` | Galaxy Model: bits, codec, lifecycle, The End pack |
| `src/model.rs` | GGUF header check + bootstrap engine |
| `src/memory.rs`, `src/self_state.rs`, `src/config.rs` | Facts, identity, env config |
| `native/` | C/C++ base code model (same pack format) |

### House rules

1. **Std-only bootstrap.** No external crates until a milestone explicitly
   adopts one (GGUF inference will be the first). Keeps the binary
   standalone and offline-buildable.
2. **Validation first.** Every new input path must pass `src/validate.rs`;
   never store unvalidated contributor data.
3. **Honesty rule.** Never claim GGUF weights produced text until the
   runner is wired in. Label bootstrap behaviour as bootstrap behaviour.
4. **Tests ship with code.** Every new command or rule gets a unit test
   or a smoke-checklist entry, with real output in the PR.
5. **Formats are contracts.** `fibu-rules.txt`, `fibu-data.txt`,
   `fibu-galaxy.txt`, and the `FIBUEND1` pack stay backward readable.

### Most-wanted enhancements

- GGUF tensor inference behind `model::check_gguf`
- Data cloud sync transport behind `FIBU_CLOUD_URL`
- Canvas/WebGL front-end rendering the galaxy (star/planet/distance model
  in `docs/GALAXY_MODEL.md` maps directly to it)
- Native C/C++ compile verification on Linux/macOS/Windows
- Streaming output and context-window management

## 4. Contribute

1. Fork, branch, make the change, run the full test protocol (section 2).
2. Open a PR with the template: what changed, test output, and any new
   commands demonstrated.
3. For data contributions instead of code, follow
   [DATA_ENRICHMENT.md](DATA_ENRICHMENT.md) — FibU validates and accepts
   or denies data itself.
