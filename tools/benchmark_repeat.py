"""Run one FibU retrieval benchmark twice and verify stable quality scores."""
import argparse
import re
import subprocess
from pathlib import Path


QUALITY = (
    "correct",
    "wrong",
    "unknown",
    "correct_rate",
    "wrong_rate",
    "unknown_rate",
    "top1_accuracy",
    "mrr",
)


def run(executable, corpus, queries, engine, k):
    command = [
        str(executable),
        "bench",
        "retrieval",
        str(corpus),
        str(queries),
        "--k",
        str(k),
        "--repeat",
        "1",
        "--engine",
        engine,
    ]
    result = subprocess.run(command, check=True, text=True, capture_output=True)
    return result.stdout


def scores(report, k):
    wanted = set(QUALITY)
    result = {}
    for line in report.splitlines():
        for part in line.split(";"):
            for name in re.findall(r"([a-z_]+)=([0-9.]+)", part):
                key, value = name
                if key in wanted:
                    result[key] = value
    recall = re.search(rf"recall@{k}=([0-9.]+)", report)
    if recall:
        result[f"recall@{k}"] = recall.group(1)
    mrr = re.search(rf"mrr@{k}=([0-9.]+)", report)
    if mrr:
        result[f"mrr@{k}"] = mrr.group(1)
    top1 = re.search(r"top1_accuracy=([0-9.]+)", report)
    if top1:
        result["top1_accuracy"] = top1.group(1)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("corpus", type=Path)
    parser.add_argument("queries", type=Path)
    parser.add_argument("--engine", choices=("keyword", "bm25"), default="bm25")
    parser.add_argument("--k", type=int, default=5)
    args = parser.parse_args()
    first_report = run(args.executable, args.corpus, args.queries, args.engine, args.k)
    second_report = run(args.executable, args.corpus, args.queries, args.engine, args.k)
    first = scores(first_report, args.k)
    second = scores(second_report, args.k)
    if first != second:
        raise SystemExit(
            f"Repeated benchmark scores differ:\nfirst={first}\nsecond={second}"
        )
    print(first_report)
    print("REPEAT VERIFIED")
