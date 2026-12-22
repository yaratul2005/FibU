# FibU DNA / RNA Model

The genetics layer of FibU data. DNA drives enrichment, hashing drives
self-learning, RNA drives matching and anti-duplication, and together
they govern how solar systems form from internet-harnessed data.

## DNA — the data enrichment algorithm

Every text is encoded as DNA before it is stored:

1. **Genes.** One 16-bit gene per meaningful word (3+ alphanumeric
   chars), hashed from the word (`gene()` in `src/dna.rs`, `fibu_gene`
   in `native/`). Word order is preserved in the strand.
2. **Fingerprint.** The DNA identity is the FNV-1a 64-bit digest of the
   normalized text (meaningful words joined by spaces), shown as 16 hex
   chars. Inspect any text with `fibu dna <text>`.
3. **Enrichment.** On intake (single add, `fibu import`, harness run),
   each item flows: validate (R1–R6) → DNA encode → anti-duplication →
   store as data chunk, rule response, or galaxy planet. Accepted data
   is therefore always fingerprinted and comparable from birth.

## Hash technology — the self-learning module

Rules are hash-addressed. A trigger's identity is its DNA fingerprint
(`learn::trigger_hash`), so exact rule lookup is a hash hit before any
scanning, and `fibu rules` prints each rule's hash next to its weight
and hit count. Learning updates the weight; the hash keeps identity
stable while behaviour evolves. The black hole uses the same FNV-1a
family for its singularity digest, so one hash technology runs from
bits to The End.

## RNA — the data match

RNA is transcribed from DNA by complementing every gene
(`gene XOR 0x5A5A`). Matching works on RNA strands:

- **RNA match** = Jaccard overlap of two strands' gene sets (0.0–1.0).
- Identical wording → 1.0. Shared vocabulary → partial credit.
  No shared genes → 0.0.
- Try it: `fibu match <text A> => <text B>` prints the score and a
  verdict: EXACT DUPLICATE / NEAR-DUPLICATE / SAME SOLAR SYSTEM /
  RELATED / UNRELATED.

RNA exists because exact hashing is blind to relatives: two sentences
about the same fact rarely share a fingerprint, but their RNA strands
still overlap.

## Anti-duplication rules

| Case | Detection | Result |
|---|---|---|
| Exact duplicate | DNA fingerprint equal | Refused; original chunk cited |
| Near-duplicate | RNA match >= 0.90 | Refused; match score and original cited |
| Fresh data | Below both thresholds | Accepted and stored |

Enforced in `DataCloud::add_checked`, so `fibu data add`, `fibu import`,
and harness runs all refuse duplicates the same way. The original is
always kept; a refusal never deletes anything.

## Rules for solar systems

- **S1 Assignment.** A new planet joins the system whose planets give
  the best RNA match, when that match is >= 0.50.
- **S2 Foundation.** Below 0.50 everywhere, a new system is founded,
  starred by the planet's first meaningful keyword.
- **S3 Distance.** Orbit distance = `1 - RNA match`, clamped to
  0.05–0.95. Closer means more relevant.
- **S4 Density.** A system is DENSE at 8+ planets.
- **S5 Maturity.** At Mature, expansion stops; assignment is closed.
- **S6 Collapse.** The black hole absorbs planets but the lifecycle
  record (counts, bytes, singularity digest) survives outside.
- **S7 The End.** After The End, no assignment ever happens again;
  the pack fingerprint is the system's final DNA record.

## Internet data harness

The harness manages external intake without bypassing any rule:

- `fibu harness add-file <path>` registers a local data file.
- `fibu harness add-url <url>` registers an internet source with
  provenance. Fetching over the network is a future milestone and is
  never faked; today, save internet content to a file and register the
  file, naming the origin in `DATA|<source>|...` lines.
- `fibu harness list` shows sources and states.
- `fibu harness run` stages every pending file source through the full
  pipeline (validate → DNA → anti-dup → store) and marks it processed.

## Combined base code (binary + C + C++)

| Concept | Rust (shipping) | C base | C++ layer |
|---|---|---|---|
| Bits 0/1, packing | `src/galaxy.rs` | `native/src/galaxy.c` | `native/src/galaxy.cpp` |
| Genes, fingerprint | `src/dna.rs` | `native/src/dna.c` | `native/src/dna.cpp` |
| RNA match, anti-dup | `src/dna.rs`, `src/data.rs` | `fibu_rna_match` | `Dna::match`, `nearDuplicateOf` |
| Solar rules S1–S7 | `src/galaxy.rs` | lifecycle enum | `Galaxy`, `bestSystemMatch` |

Formats and thresholds are identical across layers; a fingerprint or
match score computed in C means the same thing in Rust.
