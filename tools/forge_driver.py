#!/usr/bin/env python3
"""FibU forge driver: unattended code-proposal loop for Kaggle.

Proves: a code model proposes C++ function bodies for the tasks in the forge
directory, and the FibU binary (`fibu forge verify`) compiles and tests every
proposal. Only candidates that pass the task's asserts are kept. Failures are
fed back to the model on the next round.

It does NOT prove that FibU writes code. The model writes it; FibU verifies,
keeps and remembers it. Everything is logged under the forge directory.

Secrets: the Hugging Face token is read from the HF_TOKEN environment variable
or the Kaggle secret of the same name. It is passed only to the model loader
and is removed from the environment of every `fibu` subprocess, so candidate
code never sees it. The token is never printed.

Usage (inside the FibU repo, after `cargo build --release`):

    python tools/forge_driver.py --hours 10 --crawl
"""
import argparse
import os
import re
import subprocess
import sys
import time
from pathlib import Path

SECRET_ENV = (
    "HF_TOKEN", "HUGGING_FACE_HUB_TOKEN", "HUGGINGFACE_TOKEN",
    "KAGGLE_KEY", "KAGGLE_USERNAME", "NGROK_AUTHTOKEN",
)
MULTIPL_E = ("nuprl/MultiPL-E", "humaneval-cpp")
DEFAULT_MODEL = "Qwen/Qwen2.5-Coder-1.5B-Instruct"

SYSTEM = (
    "You are a careful C++17 programmer. You complete one function at a time. "
    "Correctness matters more than cleverness; avoid undefined behaviour."
)


def safe_env(extra=None):
    env = {k: v for k, v in os.environ.items() if k not in SECRET_ENV}
    if extra:
        env.update(extra)
    return env


def get_token():
    token = os.environ.get("HF_TOKEN") or os.environ.get("HUGGING_FACE_HUB_TOKEN")
    if token:
        return token
    try:
        from kaggle_secrets import UserSecretsClient  # only exists on Kaggle
        return UserSecretsClient().get_secret("HF_TOKEN")
    except Exception:
        return None


def safe_name(name):
    return re.sub(r"[^A-Za-z0-9_.-]", "_", name).lstrip(".")[:120]


# ----------------------------------------------------------------- tasks

def write_task(forge_dir, name, prompt, tests, source):
    """Write one task in the layout `fibu forge` expects. Returns True if new."""
    name = safe_name(name)
    if not name or not prompt.rstrip().endswith("{") or not tests.lstrip().startswith("}"):
        return False
    task = Path(forge_dir) / "tasks" / name
    if (task / "prompt.cpp").exists():
        return False
    task.mkdir(parents=True, exist_ok=True)
    (task / "prompt.cpp").write_text(prompt if prompt.endswith("\n") else prompt + "\n", encoding="utf-8")
    (task / "tests.cpp").write_text(tests if tests.endswith("\n") else tests + "\n", encoding="utf-8")
    (task / "source.txt").write_text(source + "\n", encoding="utf-8")
    return True


def import_multipl_e(forge_dir, token=None):
    from datasets import load_dataset  # imported lazily: not needed for tests
    repo, config = MULTIPL_E
    rows = load_dataset(repo, config, split="test", token=token)
    source = f"{repo} {config} (derived from openai/openai_humaneval; see the dataset cards for terms)"
    return sum(write_task(forge_dir, r["name"], r["prompt"], r["tests"], source) for r in rows)


def unsolved(forge_dir):
    root = Path(forge_dir)
    tasks = sorted(p.name for p in (root / "tasks").glob("*") if p.is_dir())
    return [t for t in tasks if not (root / "solved" / f"{t}.cpp").exists()]


# ------------------------------------------------------------- candidates

def build_prompt(task_prompt, feedback=None):
    text = (
        "Complete this C++ function. Reply with ONLY the code that goes inside the "
        "function body, after the opening brace. Do not repeat the signature, do not "
        "add #include lines, do not write main, no explanations, no markdown.\n\n"
        "```cpp\n" + task_prompt.rstrip("\n") + "\n```\n"
    )
    if feedback:
        text += "\nYour previous attempt failed:\n```\n" + feedback[:1500] + "\n```\nFix the problem.\n"
    return text


def cut_at_unbalanced_close(text):
    depth = 0
    for i, ch in enumerate(text):
        if ch == "{":
            depth += 1
        elif ch == "}":
            if depth == 0:
                return text[:i]
            depth -= 1
    return text


def function_name(task_prompt):
    lines = [l for l in task_prompt.splitlines() if l.strip()]
    sig = lines[-1] if lines else ""
    found = re.search(r"([A-Za-z_]\w*)\s*\(", sig)
    return found.group(1) if found else None


def extract_body(reply, task_prompt):
    """Turn a model reply into just the function body."""
    text = reply
    fenced = re.search(r"```[A-Za-z+]*\s*\n(.*?)```", text, re.S)
    text = fenced.group(1) if fenced else re.sub(r"```[A-Za-z+]*", "", text)
    name = function_name(task_prompt)
    if name:
        sig = re.search(r"\b" + re.escape(name) + r"\s*\([^;{]*\)\s*(?:const\s*)?\{", text, re.S)
        if sig:
            text = text[sig.end():]
    return cut_at_unbalanced_close(text).strip("\n") + "\n"


def next_candidate_path(cdir):
    cdir.mkdir(parents=True, exist_ok=True)
    nums = [int(p.stem) for p in cdir.glob("*.cpp") if p.stem.isdigit()]
    return cdir / f"{(max(nums) + 1) if nums else 1:03d}.cpp"


def last_failure(cdir):
    logs = sorted(cdir.glob("*.log")) if cdir.exists() else []
    for log in reversed(logs):
        text = log.read_text(encoding="utf-8", errors="replace")
        if text.startswith("FAIL"):
            return text
    return None


# ------------------------------------------------------------------ models

class LocalModel:
    """Loads a causal LM onto the Kaggle GPU(s)."""

    def __init__(self, model_id, token):
        import torch
        from transformers import AutoModelForCausalLM, AutoTokenizer
        self.tok = AutoTokenizer.from_pretrained(model_id, token=token)
        self.model = AutoModelForCausalLM.from_pretrained(
            model_id, token=token, torch_dtype=torch.float16, device_map="auto")

    def complete(self, user_prompt, temperature, max_new_tokens=512):
        messages = [{"role": "system", "content": SYSTEM}, {"role": "user", "content": user_prompt}]
        text = self.tok.apply_chat_template(messages, tokenize=False, add_generation_prompt=True)
        inputs = self.tok(text, return_tensors="pt").to(self.model.device)
        kwargs = dict(max_new_tokens=max_new_tokens, pad_token_id=self.tok.eos_token_id)
        if temperature > 0:
            kwargs.update(do_sample=True, temperature=temperature, top_p=0.95)
        else:
            kwargs.update(do_sample=False)
        out = self.model.generate(**inputs, **kwargs)
        return self.tok.decode(out[0][inputs["input_ids"].shape[1]:], skip_special_tokens=True)


class ApiModel:
    """Uses the Hugging Face Inference API (rate limited)."""

    def __init__(self, model_id, token):
        from huggingface_hub import InferenceClient
        self.client = InferenceClient(model=model_id, token=token)

    def complete(self, user_prompt, temperature, max_new_tokens=512):
        messages = [{"role": "system", "content": SYSTEM}, {"role": "user", "content": user_prompt}]
        reply = self.client.chat_completion(
            messages, max_tokens=max_new_tokens, temperature=max(temperature, 0.01))
        return reply.choices[0].message.content


# ------------------------------------------------------------------ driver

def run_fibu(fibu, forge_dir, *args, timeout=None):
    return subprocess.run(
        [fibu, *args], env=safe_env({"FIBU_FORGE": str(forge_dir)}),
        capture_output=True, text=True, timeout=timeout)


def log(msg):
    print(time.strftime("%H:%M:%S"), msg, flush=True)


def start_crawler(fibu, workdir, interval_ms):
    log("starting `fibu auto start` in the background (public keyless sources)")
    return subprocess.Popen(
        [fibu, "auto", "start", "--interval-ms", str(interval_ms), "--max-chunks", "5000",
         "--export", "brain.html"],
        cwd=workdir, env=safe_env(), stdout=open(Path(workdir) / "fibu-auto.log", "ab"),
        stderr=subprocess.STDOUT)


def stop_crawler(proc):
    if proc is None or proc.poll() is not None:
        return
    proc.terminate()
    try:
        proc.wait(timeout=30)
    except subprocess.TimeoutExpired:
        proc.kill()


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--fibu", default="./target/release/fibu")
    ap.add_argument("--forge-dir", default="/kaggle/working/fibu-forge" if Path("/kaggle").exists() else "fibu-forge")
    ap.add_argument("--model", default=DEFAULT_MODEL)
    ap.add_argument("--backend", choices=["local", "api"], default="local")
    ap.add_argument("--hours", type=float, default=10.0, help="wall-clock budget")
    ap.add_argument("--rounds", type=int, default=8)
    ap.add_argument("--samples", type=int, default=4, help="candidates per task per round")
    ap.add_argument("--no-import", action="store_true", help="only the built-in tasks")
    ap.add_argument("--crawl", action="store_true", help="also run `fibu auto start` in the background")
    ap.add_argument("--crawl-interval-ms", type=int, default=60000)
    args = ap.parse_args(argv)

    forge_dir = Path(args.forge_dir)
    forge_dir.mkdir(parents=True, exist_ok=True)
    deadline = time.time() + args.hours * 3600
    token = get_token()
    log("Hugging Face token: " + ("found" if token else "not found (public datasets still work)"))

    check = run_fibu(args.fibu, forge_dir, "forge", "selftest", timeout=300)
    print(check.stdout + check.stderr)
    if check.returncode != 0:
        log("verifier selftest failed; fix the toolchain before generating anything")
        return 2

    print(run_fibu(args.fibu, forge_dir, "forge", "init").stdout.strip())
    if not args.no_import:
        try:
            log(f"imported {import_multipl_e(forge_dir, token)} task(s) from {MULTIPL_E[0]} {MULTIPL_E[1]}")
        except Exception as exc:  # network or `datasets` missing: keep going with built-ins
            log(f"dataset import skipped: {exc}")

    crawler = start_crawler(args.fibu, os.getcwd(), args.crawl_interval_ms) if args.crawl else None
    try:
        log(f"loading {args.model} ({args.backend})")
        model = (LocalModel if args.backend == "local" else ApiModel)(args.model, token)
        for rnd in range(args.rounds):
            todo = unsolved(forge_dir)
            if not todo or time.time() >= deadline:
                break
            temperature = min(0.2 + 0.15 * rnd, 1.0)
            log(f"round {rnd + 1}/{args.rounds}: {len(todo)} unsolved task(s), temperature {temperature:.2f}")
            for name in todo:
                if time.time() >= deadline:
                    break
                task_prompt = (forge_dir / "tasks" / name / "prompt.cpp").read_text(encoding="utf-8")
                cdir = forge_dir / "candidates" / name
                request = build_prompt(task_prompt, last_failure(cdir))
                for _ in range(args.samples):
                    try:
                        body = extract_body(model.complete(request, temperature), task_prompt)
                    except Exception as exc:
                        log(f"generation failed for {name}: {exc}")
                        break
                    next_candidate_path(cdir).write_text(body, encoding="utf-8")
                result = run_fibu(args.fibu, forge_dir, "forge", "verify")
                log(result.stdout.strip() or result.stderr.strip())
            print(run_fibu(args.fibu, forge_dir, "forge", "status").stdout)
    finally:
        # Stop the crawler first: both write the data cloud, so ingest must run alone.
        stop_crawler(crawler)
        print(run_fibu(args.fibu, forge_dir, "forge", "ingest", timeout=300).stdout)
    print(run_fibu(args.fibu, forge_dir, "forge", "status").stdout)
    return 0


if __name__ == "__main__":
    sys.exit(main())
