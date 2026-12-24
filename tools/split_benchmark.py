"""Split a labeled benchmark into teaching, development, and final TSV files."""
import argparse
import hashlib
from pathlib import Path


def stable_bucket(text):
    digest = hashlib.sha256(text.encode("utf-8")).digest()
    return int.from_bytes(digest[:8], "big") % 100


def split_file(corpus, queries, output, teaching_pct, development_pct):
    corpus_text = corpus.read_text(encoding="utf-8")
    rows = [
        line for line in queries.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]
    buckets = {"teaching": [], "development": [], "final": []}
    for row in rows:
        bucket = stable_bucket(row)
        if bucket < teaching_pct:
            buckets["teaching"].append(row)
        elif bucket < teaching_pct + development_pct:
            buckets["development"].append(row)
        else:
            buckets["final"].append(row)

    output.mkdir(parents=True, exist_ok=True)
    (output / "corpus.tsv").write_text(corpus_text, encoding="utf-8")
    counts = {}
    for name, split_rows in buckets.items():
        path = output / f"{name}.tsv"
        path.write_text("\n".join(split_rows) + ("\n" if split_rows else ""), encoding="utf-8")
        counts[name] = len(split_rows)
    print(
        f"Split {len(rows)} queries: teaching={counts['teaching']}, "
        f"development={counts['development']}, final={counts['final']}"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("queries", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--teaching-pct", type=int, default=50)
    parser.add_argument("--development-pct", type=int, default=25)
    args = parser.parse_args()
    if not 0 < args.teaching_pct < 100:
        raise SystemExit("--teaching-pct must be between 1 and 99")
    if not 0 <= args.development_pct <= 100 - args.teaching_pct:
        raise SystemExit("--development-pct leaves no final split")
    split_file(
        args.corpus,
        args.queries,
        args.output,
        args.teaching_pct,
        args.development_pct,
    )
