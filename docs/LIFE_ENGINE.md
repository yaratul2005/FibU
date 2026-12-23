# FibU life engine

The life engine advances a persistent, model-independent heartbeat. It runs
on ordinary CPUs and needs no GGUF model or quantum processor. It is an
experimental computational lifecycle. Its mood and curiosity are simulated
control variables and do not establish subjective feelings.

## Run

```sh
cargo build --release
./target/release/fibu life status
./target/release/fibu data add Mars has a thin atmosphere
./target/release/fibu data add Venus has a dense atmosphere
./target/release/fibu life run --ticks 10 --interval-ms 1000
./target/release/fibu life status
./target/release/fibu life pause
./target/release/fibu life resume
```

Windows users can run `target\release\fibu.exe`. The default run is ten
ticks, one second apart. A run accepts 1 to 1000 ticks and intervals from
0 to 60000 milliseconds. Pause is persisted and checked before every tick.
Resume permits later ticks. A running process exits when it observes pause.
Set `FIBU_LIFE` to choose a state file. The default is `fibu-life.txt`.
After a crash, a leftover `.lock` file can be removed once no FibU life
writer is running. State is written through a temporary file and renamed.

## What a heartbeat does

Each tick chooses one action using the current state.

- Observe records counts of data chunks, rules, memories, planets and Void
  cycles when the inventory changes.
- Experiment queries the local BM25 index with a partial phrase from a
  known chunk and records whether that chunk appears in the top three.
  A hit measures lexical retrieval on existing data. It does not verify truth.
- Rest restores simulated energy when it falls below the threshold.
- Reflect increases simulated curiosity when no experiment is selected.

Energy, curiosity and mood range from 0 to 100. Experiment outcomes adjust
curiosity and mood, and low mood raises the rest threshold. Curiosity also
affects experiment selection. The engine persists counters and cycles through
known chunks. Data is reloaded when its file size or modification time changes.
The remaining inventory is read from the existing state files each tick.

This first engine does not fetch web pages, run arbitrary programs, change
hardware settings, train a language model, or modify source code. It does
not implement a continuously running background service. Use the bounded
run command to control execution.

## Test

```sh
cargo test --release life::
```

The unit tests cover action selection, retrieval feedback, persistence,
invalid state and writer serialization.
