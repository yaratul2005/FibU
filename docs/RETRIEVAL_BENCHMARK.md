# Retrieval benchmark

The benchmark evaluates the original keyword search and the BM25 index
used by the data cloud. It does not modify the cloud or train a model.

## Run the included smoke example

From the repository root, run

```sh
cargo run --release -- bench retrieval data/bench/corpus.tsv data/bench/queries.tsv --k 5 --repeat 20
```

The included 30 short, hand-written documents and 25 queries verify the
workflow. They are deliberately small and lexically aligned. Their scores
cannot establish retrieval quality on a general corpus.

## Evaluate your own text

Use UTF-8 TSV files with literal tab separators. Blank lines and lines
starting with `#` are ignored. Each corpus row contains a unique unsigned
integer ID and one document. Each query row contains one or more relevant
corpus IDs separated by commas, followed by the query text.

```text
# corpus.tsv (the gap is a tab)
1	Mars has a thin atmosphere.
2	Venus has a thick atmosphere.
```

```text
# queries.tsv (the gap is a tab)
1	Mars atmosphere
1,2	planet atmosphere
```

Supply paths to your files in the same command. For Kaggle, attach a dataset
and use its paths under `/kaggle/input`. Start with 1,000 documents and
increase the size as resources allow. Use independently labeled queries
representative of your intended use.

## Run on SciFact

The converter supports the BEIR directory format. SciFact is a scientific
claim retrieval dataset with roughly 5,000 documents. See the
[BEIR dataset instructions](https://github.com/beir-cellar/beir/wiki/Datasets-available)
and [SciFact dataset card](https://huggingface.co/datasets/BeIR/scifact)
for attribution and dataset terms.

In a Kaggle Python notebook, with Internet enabled and the FibU repository
as the current directory, download and convert the test split with

```python
from pathlib import Path
from urllib.request import urlretrieve
from zipfile import ZipFile
import subprocess

base = Path("/kaggle/working/beir")
base.mkdir(parents=True, exist_ok=True)
archive = base / "scifact.zip"
urlretrieve("https://public.ukp.informatik.tu-darmstadt.de/thakur/BEIR/datasets/scifact.zip", archive)
with ZipFile(archive) as z:
    z.extractall(base)
subprocess.run(["python3", "tools/prepare_beir.py", str(base / "scifact"),
                str(base / "converted"), "--split", "test"], check=True)
```

Then run the benchmark with

```python
!cargo run --release -- bench retrieval /kaggle/working/beir/converted/corpus.tsv /kaggle/working/beir/converted/queries.tsv --k 5 --repeat 1
```

This is a full corpus scan per query and can take several minutes. Save the
output with the notebook version. The converter keeps a document ID map.

## Initial baseline

A local Windows release build on the SciFact test split produced the
following results with `--k 5 --repeat 1` using title and text together.

| Metric | Result |
|---|---:|
| Documents | 5,183 |
| Queries | 300 |
| Top-1 accuracy | 0.3700 |
| Recall@5 | 0.5197 |
| MRR@5 | 0.4352 |
| Mean latency | 188.428 ms |
| P95 latency | 236.951 ms |

BM25 on the same machine and split reached top-1 accuracy 0.5467,
recall@5 0.7243 and MRR@5 0.6241. Mean warm latency was 0.394 ms,
p95 was 0.628 ms, and index construction took 289.261 ms. Search latency
excludes index construction.

These timings describe one machine and one run. Run on Kaggle to obtain a
separate baseline before comparing performance changes.

## Read the report

- `top1_accuracy` is the fraction of queries with a relevant first result.
- `recall@k` is the mean fraction of labeled relevant documents retrieved.
- `mrr@k` is the mean reciprocal rank of the first relevant result, or zero
  if none appears in the first k results.
- Latency measures search calls after one warm-up and quality pass. The
  report includes mean, median and 95th percentile milliseconds.
- Throughput covers the timed loop. Peak RSS is the whole process high-water
  mark on Linux when available. Text bytes count UTF-8 text only.

The default benchmark engine is `keyword` for historical comparisons.
Use `--engine bm25` for indexed ranking. The report separates index build
time from warm search latency. The benchmark loads the corpus and queries
into memory and retains one timing per search. The native-bits feature
does not change either retrieval engine.

The data cloud builds its BM25 index lazily and invalidates it after a
chunk is added. `fibu data search` displays BM25 scores. Prompt decisions
use BM25-ranked results and retain word overlap for confidence scoring.
The index is rebuilt on each process start when first searched.

To compare engines on Kaggle, append `--engine bm25` to the benchmark
command above. Use `--engine keyword` for the original full scan.

## Phase 1 split and repeat protocol

Use an independently labeled corpus and query TSV. Keep at least 200
questions in the total benchmark and represent unanswerable questions with
`-` in the relevance-ID column.

Split a corpus and query file deterministically:

```sh
python3 tools/split_benchmark.py data/bench/corpus.tsv data/bench/queries.tsv data/bench/split
```

This creates a shared corpus plus teaching (50%), development (25%), and
final (25%) query files. The final file must not be used for learning or
tuning.

Run the BM25 baseline and repeat the quality check:

```sh
python3 tools/benchmark_repeat.py target/release/fibu \
  data/bench/split/corpus.tsv data/bench/split/final.tsv --engine bm25 --k 5
```

The repeat tool requires both quality passes to produce identical correct,
wrong, unknown, top-1, recall, and MRR scores. On Windows, use
`target\release\fibu.exe`. Report the baseline and every rerun; latency is
machine-dependent and should not be treated as a quality gain.

## Phase 1 local baseline

The SciFact BEIR split has 5,183 documents and 300 official test queries.
Training/development tuning must use the official 809-query train split,
with the test split kept untouched for the final check.

Measured on Windows with the BM25 engine at `k=5`, `repeat=1`:

| Metric | Result |
|---|---:|
| Correct | 164 (54.67%) |
| Wrong | 136 (45.33%) |
| Unknown | 0 |
| Top-1 accuracy | 0.5467 |
| Recall@5 | 0.7243 |
| MRR@5 | 0.6241 |

Two identical benchmark runs produced the same quality scores. This baseline
is a fixed reference until a later phase changes retrieval behavior.
