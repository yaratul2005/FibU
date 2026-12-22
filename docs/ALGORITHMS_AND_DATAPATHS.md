# Algorithms, Datapaths, and Compression Logic

Official definitions for the algorithms and data routes implemented in FibU, and the advanced technology direction behind each choice. If a line of code drifts from this, the code is a bug.

## 1. Algorithms (implemented today)

| Algorithm | Function | Complexity / Tech basis |
|---|---|---|
| FNV-1a hash | DNA fingerprint, rule hash, singularity digest (`dna::fingerprint_of`, `galaxy::fingerprint`) | O(n), 64-bit, stable across machines/languages (identical in C/C++/Rust) |
| 16-bit gene hash | word → gene (`dna::gene`) | FNV folded to 16 bits; cheap feature hashing / Bloom-filter family technique |
| RNA Jaccard matching | RNA match (`dna::rna_match`) | set-intersection/union over complementary gene strands; min-hash-ready |
| Decision scoring | winner among UseRule/UseData/UseMemory/Bootstrap (`decision::decide`) | weighted linear score + auditable trace (precursor to calibrated softmax) |
| Keyword relevance | data search (`data::search`) and orbit distance | term-overlap scoring (foundation for TF-IDF ranking) |
| RLE+literal codec | Black hole compression (`galaxy::compress`) | deterministic, dependency-free entropy prep stage |
| xorshift64* stream | Brain Vault cipher (`brain::vault_lock`) | keyed stream + FNV integrity tag (educational primitive, not AES) |

Advanced direction (roadmap, **not** yet in code): LZ77 dictionary compression, Huffman coding, TF-IDF weighting, and AES-GCM vault. The roadmap is deliberate: each primitive lands only when it can be tested, and the format stays backward-readable when it does.

## 2. Compression logic (FibUEND1 pack)

1. planets (raw texts) → `compress()` each chunk (RLE for runs >=3, literal blocks otherwise)
2. compressed chunks concatenated after header `FIBUEND1|<chunks>|<original bytes>|<digest>|`
3. `digest` = FNV-1a over the whole compressed blob, so any bitflip changes it (tamper evidence)
4. `fibu galaxy verify` recomputes digest + decompresses fully + roundtrips the first byte through bit pack/unpack as a binary-base sanity proof

Small inputs can *grow* (literal-block overhead ~2 bytes). The codec wins on repetitive text (genes packed, run-heavy corpora) and is O(n) both ways.

## 3. Datapaths

```
INTERNET / USER DATA
  ├─ single add (data add / teach / galaxy add / remember)
  ├─ bulk file (fibu import)
  ├─ harness sources (add-file / add-url[provenance])
  └─ Endless Void cycles (fibu void run, BlackSID xxx)
        │
   validate.rs  R1..R6 accept/deny ──deny──▶ errors log (sustain) + problem dictionary ID
        │accept
   dna.rs  genes + fingerprint ── exact/near dup (RNA≥0.90) ▶ refuse, cite original
        │
   ┌────┼────────────┬───────────────┐
 data.rs  learn.rs    galaxy.rs      memory.rs
 (chunks) (rules,     (solar assign  (facts)
           hash+weight) S1..S7)
        │
   decision.rs  per-prompt score trace (rule/data/memory/bootstrap)
        │
   model.rs  bootstrap engine now → GGUF inference (next)
        │
   brain  auto-collect status · galaxy visual · vault lock/unlock
        │
   galaxy collapse → black hole (compress+digest) → THE END pack (FIBUEND1)
```

State files (passed by env vars FIBU_*): fibu-memory/self/rules.txt(+ .obs)/data/galaxy/end, fibu-harness.txt, fibu-void.txt, fibu-errors.txt. All are plain text, human-inspectable, regenerable. `target/release/fibu` is the only binary.

## 4. Endless Void + BlackSID (realtime hunger loop)

```
loop cycle:
  sid = next BlackSID (persisted counter)
  files = gather(roots ∪ harness file sources)  [.txt/.md, sorted, ≤64/cycle]
  for each file: read (errors logged, cycle continues — error sustain)
    lines → import_lines (validate → DNA anti-dup → store)
  persist void counters; print [BLACKS-xxxxxx] report
  sleep 500 ms (endless mode --cycles 0, until Ctrl+C)
```

## 5. Error sustain (smart logic)

- No bad input can crash a loop: failures are logged to fibu-errors.txt (`kind|P-ID|count|message`), identical repeats just increment the counter, count >=5 escalates display severity.
- The problem dictionary (errors.rs, P001..P999) maps each sustained error to cause+fix; `fibu errors diagnose <text>` explains anything.
- Void/harness calls record errors with their P-ID at the point of failure, so `fibu brain` status always shows system health.
