# FibU Core Systems

Every internal core of FibU, named and described the same way: what it is,
the knowledge it exists to teach or protect, how you use it, and how you
test it. Test commands assume a release build; see
[TESTING_GUIDE.md](TESTING_GUIDE.md) for the full protocol.

---

## 1. Self-State Core — "Who am I?"
- **Code:** `src/self_state.rs` · **State:** `fibu-self.txt`
- **Purpose:** FibU's identity card: name, version, binary path, session and turn counters. It is the concrete, inspectable meaning of "self-aware" in this project.
- **Use:** `fibu self`
- **Test:** `cargo test --release self_state` (covered via integration flows) and check `fibu self` output shows your binary path.
- **Learn:** self-modelling — a system that can report its own state can be audited, debugged, and trusted.

## 2. Memory Core — "What do I remember?"
- **Code:** `src/memory.rs` · **State:** `fibu-memory.txt`
- **Purpose:** Facts that survive restarts, one per line.
- **Use:** `fibu ask "remember my name is ..."` then `fibu ask "what do you remember"` · `fibu memory` · `fibu forget`
- **Test:** remember in one process, recall in a second process — persistence across processes is the real test.
- **Learn:** durable memory vs. working memory; why state must live outside the process.

## 3. Self-Learning Core — "What have I learned to do?"

Explicit feedback is available with `fibu feedback <rule-id> good` or
`fibu feedback <rule-id> bad`. In chat, use `/feedback <rule-id> good|bad`.
Feedback adjusts the persisted weight by +0.10 or -0.20 within 0.2–5.0.
The decision engine uses that weight when scoring a matching rule. A
low-weight rule can still win when no stronger candidate exists.
- **Code:** `src/learn.rs` · **State:** `fibu-rules.txt` + `fibu-rules.txt.obs`
- **Purpose:** Weighted rules. Taught rules start at 1.0; a prompt seen 3 times auto-promotes its last answer (0.8); every hit reinforces (+0.05). Triggers are hash-addressed by DNA fingerprint.
- **Use:** `fibu teach ping => pong` · `fibu rules` · ask the same question 3 times, then a 4th
- **Test:** `cargo test --release learn` (taught rule, reinforcement, auto-learn, observation persistence)
- **Learn:** reinforcement, habit formation, and why learned behaviour must stay inspectable (every rule is one plain-text line).

## 4. Data Cloud Core — "What do I know?"
- **Code:** `src/data.rs` · **State:** `fibu-data.txt`
- **Purpose:** The searchable knowledge store. Chunks carry source provenance and are protected by DNA anti-duplication.
- **Use:** `fibu data add/search/list/stats/sync`
- **Test:** `cargo test --release data` (dedupe + ranked search)
- **Learn:** knowledge bases, provenance ("who said this?"), and retrieval by relevance.

## 5. Decision Core — "Why did I answer that way?"
- **Code:** `src/decision.rs`
- **Purpose:** Scores Clarify / UseMemory / UseRule / UseData / Bootstrap per prompt and picks the winner — with a printed audit trace.
- **Use:** `fibu decide <your question>`
- **Test:** `cargo test --release decision` (empty prompt, strong rule beats data, bootstrap fallback)
- **Learn:** explainable AI — a decision you cannot trace is a decision you cannot trust or fix.

## 6. Validation Core — "Should I accept this?"
- **Code:** `src/validate.rs`
- **Purpose:** The gatekeeper. Rules R1–R6 accept or deny every contributor input, always with reasons (see [DATA_ENRICHMENT.md](DATA_ENRICHMENT.md)).
- **Use:** `fibu validate <text>` · every add/import/harness/void path passes through it
- **Test:** `cargo test --release validate` (accept, too-short, spam, self-echo rule, contribution parsing)
- **Learn:** input validation as a security and data-quality boundary, not an afterthought.

## 7. DNA/RNA Core — "What is this data, really?"
- **Code:** `src/dna.rs`
- **Purpose:** Data genetics: 16-bit word genes + FNV-1a fingerprint (DNA identity), complementary RNA strands for fuzzy matching, near-duplicate detection at RNA >= 0.90.
- **Use:** `fibu dna <text>` · `fibu match <A> => <B>`
- **Test:** `cargo test --release dna` (exact duplicate, partial match, unrelated, RNA complement)
- **Learn:** hashing, feature encoding, similarity metrics — and why biology is a good metaphor for data lineage. Full spec: [DNA_RNA_MODEL.md](DNA_RNA_MODEL.md).

## 8. Galaxy Core — "Where does knowledge live, and how does it end?"
- **Code:** `src/galaxy.rs` · **State:** `fibu-galaxy.txt`, `fibu-galaxy.end`
- **Purpose:** The living storage universe: bits (0/1) -> dense solar systems (star + orbiting planets, distance = 1 - relevance) -> black-hole compression -> the immutable FIBUEND1 pack called The End. Lifecycle: Embryo, Birth, Expanding (Infinity while alive), Mature (stop before death), Collapsing, TheEnd.
- **Use:** `fibu galaxy visual/add/mature/collapse/end/verify`
- **Test:** `cargo test --release galaxy` (bit packing, compression roundtrip, full life to The End)
- **Learn:** clustering, compression, immutability, and lifecycle design. Full spec: [GALAXY_MODEL.md](GALAXY_MODEL.md).

## 9. Model Core — "What generates answers?"
- **Code:** `src/model.rs`
- **Purpose:** GGUF inspection and CPU Llama text and token-ID generation for supported tensor types. See [GGUF inference](GGUF_INFERENCE.md).
- **Use:** `fibu model chat <file.gguf>` · `fibu run --model <file.gguf>`
- **Test:** `cargo test --release model` (GGUF magic accepted/rejected, empty prompt safe)
- **Learn:** file-format validation and intellectual honesty in AI systems.

## 10. Brain Core — "How healthy is the whole mind?"
- **Code:** `src/brain.rs`
- **Purpose:** The logical layer above the engines: auto-collection status, galaxy visual state, and Vault encryption (keyed stream cipher + integrity tag, educational scope).
- **Use:** `fibu brain` · `fibu vault lock <text>` / `fibu vault unlock <tag:hex>` (key: `FIBU_VAULT_KEY`)
- **Test:** `cargo test --release brain` (vault roundtrip, wrong-key rejection)
- **Learn:** system health aggregation and why encryption needs integrity, not just secrecy.

## Neural Logic Runtime — "What is active right now?"

- **Code:** src/neuro.rs · **State:** fibu-neuro.tsv or the path in FIBU_NEURO
- **Purpose:** Eight-node recurrent matrix, binary activation pattern, prompt context routing, bounded working-memory fingerprints, a decision-confidence wave, simulated quantum units, and local self-repair/error counts.
- **Use:** fibu neuro status · fibu neuro think prompt · fibu neuro run
- **Scope:** The quantum units reuse FibU's classical simulator. The wave and matrix are inspectable state indicators. The fixer owns only the neural-state file and values.
- **Learn:** recurrent matrix updates, bounded state, uncertainty-aware routing, and fault containment. See [NEURO_RUNTIME.md](NEURO_RUNTIME.md).

## 11. Endless Void Core — "What keeps me hungry?"
- **Code:** `src/void.rs` · **State:** `fibu-void.txt`
- **Purpose:** The realtime hunger loop. Each cycle is a **BlackSID** (`BLACKS-000001`...): crawl harness files + roots, enrich everything (validate -> DNA -> anti-dup), sustain errors, persist counters. `--cycles 0` loops until Ctrl+C.
- **Use:** `fibu void status` · `fibu void run [--cycles N] [root...]`
- **Test:** `cargo test --release void` (BlackSID format, state reload) + run 2 cycles over a folder and watch cycle 2 refuse cycle 1's duplicates
- **Learn:** crawlers, idempotent pipelines, and loops that survive bad input.

## 12. Harness Core — "Where does outside data enter?"
- **Code:** `src/harness.rs` · **State:** `fibu-harness.txt`
- **Purpose:** Managed intake of local files and registered HTTPS text sources. The research runner records source URLs and refreshes sources periodically. See [Internet research](INTERNET_RESEARCH.md).
- **Use:** `fibu harness add-file/add-url/list/run/research`
- **Test:** `cargo test --release harness` (source de-duplication) + register the sample file and `run` it
- **Learn:** ETL pipelines and honest capability boundaries.

## 13. Error Core — "What went wrong, and what is the fix?"
- **Code:** `src/errors.rs` · **State:** `fibu-errors.txt`
- **Purpose:** Smart error logic: a problem dictionary (P001–P999) mapping failures to cause + fix, and an error-sustain log where repeats increment counters (>= 5 escalates) instead of crashing anything.
- **Use:** `fibu errors` · `fibu errors diagnose <error text>`
- **Test:** `cargo test --release errors` (dictionary diagnosis, repeat counting)
- **Learn:** observability and graceful degradation — systems that explain their failures get fixed faster.

## 14. Binary Core — "What is everything made of?"
- **Code:** `src/binary.rs` (mirrored in `native/` BinaryKit)
- **Purpose:** The pure binary foundation: text <-> bits, bytes <-> hex, MSB-first packing. Every layer above ultimately speaks this.
- **Use:** `fibu binary encode <text>` / `fibu binary decode <bitstring>`
- **Test:** `cargo test --release binary` (roundtrips, malformed input rejection)
- **Learn:** bits, bytes, encodings — the ground floor of all computing.

## 15. Nebula Eye Core — "What do I see?"
- **Code:** `src/vision.rs` (mirrored in `native/` NebulaEye)
- **Purpose:** Image processing: luminance, Sobel edges, box blur, threshold, frame-diff motion, blob detection; PPM/PGM image IO; a live loop over a synthetic source until a camera backend lands.
- **Use:** `fibu eye process <in.ppm> <out.pgm> sobel` · `fibu eye detect <a.ppm> <b.ppm>` · `fibu eye live`
- **Test:** `cargo test --release vision` (edges, motion + blobs, PPM roundtrip)
- **Learn:** digital images as numbers, convolution kernels, and change detection. Spec: [NEBULA_EYE.md](NEBULA_EYE.md).

## 16. GPU Core — "How would this run faster?"
- **Code:** `src/gpu.rs` + `shaders/*.wgsl`
- **Purpose:** The acceleration contract: `GpuBackend` trait, five kernels, real WGSL compute shaders, and a mandatory real dependency (wgpu) before anything may call itself GPU. Until then: CPU reference backend, reported plainly.
- **Use:** `fibu gpu status` · `fibu gpu kernels`
- **Test:** `cargo test --release gpu` (CPU kernel execution, kernel registry completeness)
- **Learn:** GPU computing models, kernel/host boundaries, and honest capability reporting.

## 17. Audio + Speech Cores — "What do I hear, and how do I speak?"
- **Code:** `src/audio.rs`, `src/speech.rs`
- **Purpose:** Hearing: WAV (PCM16) parsing, RMS/peak levels, voice-activity segments. Speaking: text -> speech plan -> tone-coded WAV (framework renderer, labelled as such; neural voice is a future milestone).
- **Use:** `fibu hear <file.wav>` · `fibu talk <text> [--out file.wav]`
- **Test:** `cargo test --release audio` / `cargo test --release speech` (WAV roundtrip, silence, talk->hear loop)
- **Learn:** digital audio, signal energy, and text-to-speech pipeline stages.

## 18. Universe System — "How does the whole mind grow?"
- **Code:** `src/universe.rs`, `src/quantum.rs`, `src/calibration.rs`, `src/bigbang.rs` - **State:** `fibu-universe.txt`
- **Purpose:** The standalone coordinator over every core: power level, self-development unlock stages (Locked -> Universe), calibration units CU-1..CU-3, a simulated quantum process (state vectors, superposition, entanglement, anneal picks), and the BigBang trigger that bursts across rules, galaxy, and data at the granted power - 99% only at full unlock.
- **Use:** `fibu universe [calibrate]` - `fibu quantum measure/rank` - `fibu bigbang trigger [--power 99]`
- **Test:** `cargo test --release quantum`, `... calibration`, `... universe`, `... bigbang` (grant caps, Bell state, stage scoring, state persistence)
- **Learn:** coordination, calibration, earned capability unlocks, and quantum-inspired computing - with honest simulation scope. Full spec: [UNIVERSE_BIGBANG.md](UNIVERSE_BIGBANG.md).

## 19. Hardware System - "What machine do I live on?"
- **Code:** `src/hardware.rs` - **State:** `fibu-hardware.txt` (+ `.freehand` flag)
- **Purpose:** Auto-detection (OS, arch, cores, host), hardware sync snapshots with DNA-fingerprint drift detection, a capabilities registry (HW-CPU..HW-FREE with honest AVAILABLE/DEGRADED/UNAVAILABLE), an issue-check framework, and free-hand mode: guarded, logged, 30s-capped execution of any driver/hardware tool, off by default.
- **Use:** `fibu hardware [sync|check]` - `fibu hardware freehand enable|disable` - `fibu hardware exec <program> [args...]`
- **Test:** `cargo test --release hardware` (detection, freehand toggle, sync roundtrip) + the freehand refuse/enable/exec/disable flow
- **Learn:** device abstraction, drift detection, capability honesty, and power-with-guardrails design. Full spec: [HARDWARE_SYNC.md](HARDWARE_SYNC.md).
