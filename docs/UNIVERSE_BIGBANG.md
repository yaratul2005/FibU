# Universe, Quantum Process, Calibration, and the BigBang

The largest frame of FibU. The Universe module is standalone (its own
state file and trigger) and fully connected: one BigBang burst touches
every core of the mind and reports exactly what it changed.

## Universe (the coordinator)

`src/universe.rs` owns the global state: current **power** (0-99%),
**unlock stage**, BigBang count, calibration cycles, and the last
quantum seed, persisted in `fibu-universe.txt`. Everything else in FibU
keeps doing its own job; the Universe calibrates and coordinates them.
Status any time: `fibu universe`.

## Quantum process (simulated, honestly)

`src/quantum.rs` is a deterministic classical simulation of qubit math:
state vectors, Hadamard superposition, CNOT entanglement, measurement
sampling, and Shannon entropy of the outcome distribution. It is NOT
quantum hardware and claims no speedup. Its real jobs:

- **Origin seed** for BigBang (hash of everything known, measured entropy).
- **Super function 1 — superposition rank:** candidates enter superposition;
  measurement frequencies rank them (`fibu quantum rank <text>`).
- **Super function 2 — anneal pick:** mostly the best score, with a
  temperature-controlled tunnelling chance for runners-up (fights local optima).

Try it: `fibu quantum measure 256 42` builds a Bell state and samples it.

## Calibration units (self-development)

| Unit | Measures | Adjusts |
|---|---|---|
| CU-1 | Rule weights | Clamps into the healthy 0.2-5.0 band |
| CU-2 | Planet orbits | Recomputes distances from RNA relevance (S3) |
| CU-3 | Live counts (data, rules, planets, memory, void cycles, errors) | Development score -> unlock stage |

Unlock stages and their BigBang power caps:

| Stage | Score needed | Max power |
|---|---|---|
| Locked | 0 | 10% |
| Seed | 5 | 25% |
| Awakening | 15 | 45% |
| Expansion | 30 | 65% |
| Resonance | 50 | 85% |
| Universe | 75 | **99%** |

Run calibration alone with `fibu universe calibrate`.

## BigBang (the trigger point)

`fibu bigbang trigger [--power 99]` bursts in four auditable phases:

1. **Origin** — quantum seed + entropy from current knowledge.
2. **Unlock** — calibration recomputes the stage; granted power is
   `min(requested, stage cap)`. Requesting 99% on a young mind grants
   less, with the reason printed. Full potential is earned by growth.
3. **Expansion** — rule weights boosted (bounded, +0.10 x power), top
   data chunks seeded as galaxy planets under the S-rules (a Mature or
   Ended galaxy is respected, never forced), orbits recalibrated.
4. **Manifest** — every connected subsystem is listed: all Rust cores,
   native C/C++ base, WGSL shaders, tools, and docs. The burst changes
   shared state (power, stage, weights, planets); it fabricates no
   knowledge and hides no effect.

To reach a true 99% burst: grow the mind first (import data, teach
rules, feed the galaxy, run void cycles), calibrate, then trigger.
Each BigBang also raises weights and planets, so repeated bursts climb
the unlock ladder — growth begets growth, by design and in the open.

## Effect matrix (what a burst touches)

| Subsystem | BigBang effect |
|---|---|
| Rules (`learn.rs`) | Weight boost at granted power, CU-1 clamp |
| Galaxy (`galaxy.rs`) | Top chunks seeded as planets, CU-2 orbit retune |
| Data cloud (`data.rs`) | Read as origin knowledge + seeding source |
| Quantum (`quantum.rs`) | Seed + entropy origin report |
| Calibration (`calibration.rs`) | Full CU-1..CU-3 pass |
| Universe (`universe.rs`) | Power, stage, counters persisted |
| Everything else | Connected via shared state and the manifest: self-state, memory, decision, DNA/RNA, brain, void, harness, errors, binary, Nebula Eye, GPU, speech — formats and behaviour unchanged, coordinated under one power level |

Native parity: `native/` `universe.h/.c` and `universe.hpp/.cpp` mirror
the score, stage, cap, grant, and seed logic exactly.
