"""Convert a BEIR dataset directory to FibU retrieval benchmark TSV files."""
import argparse
import csv
import json
from collections import defaultdict
from pathlib import Path


def clean(text):
    return " ".join(str(text or "").split())


def read_jsonl(path):
    with path.open(encoding="utf-8") as f:
        for line in f:
            if line.strip():
                yield json.loads(line)


def convert(source, output, split):
    corpus = {}
    for row in read_jsonl(source / "corpus.jsonl"):
        key = str(row["_id"])
        text = clean(" ".join(filter(None, [row.get("title"), row.get("text")])))
        if key in corpus or not text:
            raise ValueError(f"Duplicate or empty document: {key}")
        corpus[key] = text
    ids = {key: i for i, key in enumerate(sorted(corpus), 1)}
    queries = {str(row["_id"]): clean(row["text"])
               for row in read_jsonl(source / "queries.jsonl")}
    relevant = defaultdict(set)
    with (source / "qrels" / f"{split}.tsv").open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f, delimiter="\t"):
            qid, doc = row["query-id"], row["corpus-id"]
            if int(row["score"]) > 0:
                if qid not in queries or doc not in ids or not queries[qid]:
                    raise ValueError(f"Invalid relevance judgment: {qid}, {doc}")
                relevant[qid].add(ids[doc])
    if not ids or not relevant:
        raise ValueError("Corpus or relevance judgments are empty")
    output.mkdir(parents=True, exist_ok=True)
    with (output / "corpus.tsv").open("w", encoding="utf-8", newline="") as f:
        for key, number in ids.items():
            f.write(f"{number}\t{corpus[key]}\n")
    with (output / "queries.tsv").open("w", encoding="utf-8", newline="") as f:
        for qid in sorted(relevant):
            labels = ",".join(str(i) for i in sorted(relevant[qid]))
            f.write(f"{labels}\t{queries[qid]}\n")
    with (output / "document_ids.tsv").open("w", encoding="utf-8", newline="") as f:
        for key, number in ids.items():
            f.write(f"{number}\t{key}\n")
    print(f"Converted {len(ids)} documents and {len(relevant)} labeled queries to {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="BEIR dataset directory")
    parser.add_argument("output", type=Path)
    parser.add_argument("--split", default="test")
    args = parser.parse_args()
    convert(args.source, args.output, args.split)
