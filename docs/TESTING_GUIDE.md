# FibU Use and Testing Guide

How to use every part of FibU, and how to prove it works. FibU's lead
device cannot run heavy testing, so this guide IS the project's test
strategy: anyone who runs these steps and posts the output has tested
FibU for real. Report via the **Test report** issue template.

## Ground rules

1. **Always test with fresh state.** Point the `FIBU_*` env vars at a
   temp folder so results are reproducible and your real data is safe.
2. **Quote real output.** "It worked" proves nothing; the commands below
   say exactly what correct output looks like.
3. **A failure is a gift.** Paste the first failing command with full
   output into a bug report — do not skip or soften it.

## Step 0 — Build and unit tests (every core at once)

```bash
cargo test --release            # expect: 39 passed; 0 failed
cargo build --release           # binary: target/release/fibu[.exe]
```

Windows without Visual C++ tools: prefix both with the GNU toolchain
(`cargo +stable-x86_64-pc-windows-gnu ...`, see DEVELOPMENT.md).

One-command alternative: `bash tools/smoke.sh` (Linux/macOS) or
`powershell tools/smoke.ps1` (Windows) runs Steps 0–4 automatically.

## Step 1 — Identity, memory, learning, decisions

```bash
export FIBU_MEMORY=/tmp/m.txt FIBU_SELF=/tmp/s.txt FIBU_RULES=/tmp/r.txt FIBU_DATA=/tmp/d.txt
fibu self                                   # binary path, session, rules/data/galaxy lines
fibu ask "remember my name is Tester"
fibu ask "what do you remember"             # recalls the fact (new process = real persistence)
fibu teach ping "=>" pong
fibu ask ping                               # pong, answered by the rule
fibu rules                                  # rule listed with hash=..., weight grows per hit
fibu decide ping                            # trace shows UseRule beating Bootstrap
fibu ask "zebra question"                   # x3 in a row; 3rd says "learned as rule"
fibu ask "zebra question"                   # 4th: answered from the auto-learned rule
```

Per-core unit filters: `cargo test --release learn`, `... decision`,
`... data`.

## Step 2 — Validation, DNA, anti-duplication, import

```bash
fibu validate "water is made of hydrogen and oxygen"   # ACCEPTED
fibu validate "hi"                                     # DENIED (R2/R3 with reasons)
fibu dna "the capital of France is Paris"              # fingerprint + genes + RNA
fibu match "the capital of France is Paris" "=>" "The capital of France is Paris!"   # EXACT DUPLICATE
fibu data add "the capital of France is Paris"         # ACCEPTED chunk #N
fibu data add "The capital of France is Paris!"        # DENIED exact DNA duplicate of #N
fibu import data/example.txt                           # accepted/denied/duplicates summary
```

Unit filters: `cargo test --release validate`, `... dna`.

## Step 3 — Galaxy lifecycle and The End

```bash
export FIBU_GALAXY=/tmp/g.txt
fibu galaxy add stars shine over the ocean
fibu galaxy add stars collapse into light
fibu galaxy visual                  # GALAXY [Expanding], star + planets with distances
fibu galaxy mature                  # expansion stops
fibu galaxy add too late            # error: expansion has stopped (P021 explains it)
fibu galaxy collapse                # black hole absorbs, digest printed
fibu galaxy end                     # THE END pack written
fibu galaxy verify                  # pack OK, digest verified
fibu galaxy add never again         # error: the end is final (P020)
```

Unit filter: `cargo test --release galaxy`.

## Step 4 — Brain, Endless Void, errors

```bash
export FIBU_HARNESS=/tmp/h.txt FIBU_VOID=/tmp/v.txt FIBU_ERRORS=/tmp/e.txt
mkdir -p /tmp/corpus
printf "DATA|test|the sun rises in the east\nPLANET|ocean waves carry old songs\n" > /tmp/corpus/a.txt
fibu void run --cycles 2 /tmp/corpus   # BLACKS-000001 enriches; BLACKS-000002 refuses duplicates, sustains
fibu void status                       # counters persisted across processes
fibu brain                             # describe + void status + error log on one screen
fibu errors                            # sustained errors with P-IDs and counts
fibu errors diagnose "the end is final"  # P020 cause + fix in plain language
fibu vault lock "secret knowledge"     # sealed tag:hex (key FIBU_VAULT_KEY)
fibu binary encode FibU                # 01000110 ... and decode reverses it
```

Unit filters: `cargo test --release void`, `... errors`, `... brain`,
`... binary`, `... harness`.

## Step 5 — Nebula Eye, GPU, speech

```bash
fibu gpu status                        # honest backend report (cpu-reference today)
fibu gpu kernels                       # kernel registry + shader files
fibu eye live 4                        # synthetic live loop: motion=true after frame 0
fibu eye process in.ppm edges.pgm sobel   # needs a PPM; generate one in any image tool
fibu eye detect before.ppm after.ppm   # changed pixels, motion verdict, blob count
fibu talk hello fibu --out /tmp/talk.wav
fibu hear /tmp/talk.wav                # RMS/peak + voiced segments ~= the talk plan duration
```

Unit filters: `cargo test --release vision`, `... gpu`, `... audio`,
`... speech`.

## Native C/C++ (needs a C11/C++17 compiler — the lead device has none)

```bash
make -C native demo     # bit roundtrip, codec, DNA/RNA, lifecycle: all OK lines
make -C native cpp      # C++ layer objects build
./native/fibu_demo
```

If you have a compiler, this is the single most valuable test you can
contribute. Paste the full output into a Test report.

## What "good" looks like — acceptance summary

| Area | Passing evidence |
|---|---|
| Unit suite | `39 passed; 0 failed` |
| Learning | 4th identical ask answered from the rule |
| Anti-dup | 2nd identical `data add` DENIED, original cited |
| Galaxy | `galaxy verify` prints `pack OK` after `galaxy end` |
| Void | Cycle 2 refuses cycle 1's data as duplicates |
| Errors | `fibu errors` lists sustained P-IDs, diagnose explains them |
| Vision | `eye live` reports `motion=true`, `eye detect` counts changes |
| Speech | `hear` voiced ms roughly equals the `talk` plan |

## Step 6 - Universe, quantum, BigBang

```bash
export FIBU_UNIVERSE=/tmp/u.txt
fibu quantum measure 256 42          # Bell state: |00> and |11> dominate; entropy 1.00 bit
fibu universe                        # power 0%, stage Locked at first
fibu universe calibrate              # CU-1..CU-3 report + stage from live counts
fibu bigbang trigger --power 99      # granted = min(99%, stage cap); young minds grant less, with the reason printed
# Grow the mind (import data, teach rules, feed galaxy, run void cycles), calibrate, trigger again:
fibu bigbang trigger --power 99      # at Universe stage (score 75+): BIGBANG complete at 99% power
fibu universe                        # power 99%, stage Universe
```

Unit filters: `cargo test --release quantum`, `... calibration`, `... universe`, `... bigbang`.
