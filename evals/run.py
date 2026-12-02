#!/usr/bin/env python3
"""Single-shot eval: asks Claude to write Neon programs and checks their output."""

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
NEON_BIN = os.path.join(REPO_ROOT, "target", "release", "neon")
TASKS_DIR = os.path.join(REPO_ROOT, "evals", "tasks")
RESULTS_DIR = os.path.join(REPO_ROOT, "eval-results")
SKILL_PATH = os.path.join(REPO_ROOT, ".claude", "skills", "writing-neon", "SKILL.md")
TIMEOUT_SECONDS = 10

FENCE = re.compile(r"\A\s*```[^\n]*\n(.*?)\n?```\s*\Z", re.DOTALL)
LOCATION = re.compile(r"\A\[[^\]]*\] ")


def read(path):
    with open(path) as f:
        return f.read()


def fail(message):
    print(message, file=sys.stderr)
    sys.exit(1)


def find_tasks(names):
    available = sorted(os.listdir(TASKS_DIR))
    for name in names:
        if name not in available:
            fail(f"unknown task: {name}")
    return [n for n in available if not names or n in names]


def claude_command(system_prompt, model):
    cmd = ["claude", "-p", "--safe-mode", "--tools", "", "--system-prompt", system_prompt]
    if model:
        cmd += ["--model", model]
    return cmd


def ask_claude(task, system_prompt, prompt, model):
    try:
        with tempfile.TemporaryDirectory() as empty_dir:
            result = subprocess.run(
                claude_command(system_prompt, model),
                input=prompt,
                capture_output=True,
                text=True,
                cwd=empty_dir,
            )
    except OSError as e:
        fail(f"claude call failed for task {task}: {e}")
    if result.returncode != 0:
        output = result.stderr.strip() or result.stdout.strip()
        fail(f"claude call failed for task {task}: {output}")
    return result.stdout


def claude_version():
    try:
        result = subprocess.run(
            ["claude", "--version"], capture_output=True, text=True
        )
    except OSError as e:
        fail(f"claude --version failed: {e}")
    if result.returncode != 0:
        output = result.stderr.strip() or result.stdout.strip()
        fail(f"claude --version failed: {output}")
    return result.stdout.strip()


def unwrap_fence(reply):
    match = FENCE.match(reply)
    return match.group(1) if match else reply


def compile_error_codes(path):
    result = subprocess.run(
        [NEON_BIN, "--check", "--json", path],
        capture_output=True,
        text=True,
        cwd=RESULTS_DIR,
    )
    return ", ".join(e["code"] for e in json.loads(result.stdout))


def first_difference(expected, actual):
    want = expected.rstrip().split("\n")
    got = actual.rstrip().split("\n")
    for i in range(max(len(want), len(got))):
        w = want[i] if i < len(want) else "<missing>"
        g = got[i] if i < len(got) else "<missing>"
        if w != g:
            return f"line {i + 1}: expected {w!r}, got {g!r}"
    return ""


def classify(program_path, expected):
    try:
        result = subprocess.run(
            [NEON_BIN, program_path],
            capture_output=True,
            text=True,
            timeout=TIMEOUT_SECONDS,
            cwd=RESULTS_DIR,
        )
    except subprocess.TimeoutExpired:
        return "timeout", f"over {TIMEOUT_SECONDS}s"
    if result.returncode == 0:
        if result.stdout.rstrip() == expected.rstrip():
            return "pass", ""
        return "wrong output", first_difference(expected, result.stdout)
    if result.returncode == 65:
        return "compile error", compile_error_codes(program_path)
    if result.returncode == 70:
        first = result.stderr.split("\n")[0]
        return "runtime error", LOCATION.sub("", first)
    return f"exit {result.returncode}", result.stderr.strip().split("\n")[0]


def run_task(name, system_prompt, model):
    task_dir = os.path.join(TASKS_DIR, name)
    prompt = read(os.path.join(task_dir, "prompt.md"))
    expected = read(os.path.join(task_dir, "expected.txt"))
    program = unwrap_fence(ask_claude(name, system_prompt, prompt, model))
    program_path = os.path.join(RESULTS_DIR, f"{name}.n")
    with open(program_path, "w") as f:
        f.write(program)
    result, detail = classify(program_path, expected)
    return {"task": name, "result": result, "detail": detail}


def main(argv=None):
    parser = argparse.ArgumentParser(description="Single-shot Neon eval")
    parser.add_argument("names", nargs="*", help="task names to run (default: all)")
    parser.add_argument("--model", help="model passed to claude")
    args = parser.parse_args(argv)

    if not os.path.exists(NEON_BIN):
        fail(f"{NEON_BIN} not found; run `cargo build --release` first")
    tasks = find_tasks(args.names)
    system_prompt = read(SKILL_PATH)
    version = claude_version()
    if os.path.exists(RESULTS_DIR):
        shutil.rmtree(RESULTS_DIR)
    os.makedirs(RESULTS_DIR)

    results = [run_task(name, system_prompt, args.model) for name in tasks]

    report = {
        "model": args.model or "default",
        "claude_version": version,
        "tasks": results,
    }
    with open(os.path.join(RESULTS_DIR, "results.json"), "w") as f:
        json.dump(report, f, indent=2)
    print("| Task | Result | Detail |")
    print("|---|---|---|")
    for r in results:
        detail = r["detail"].replace("|", "\\|")
        print(f"| {r['task']} | {r['result']} | {detail} |")
    passed = sum(r["result"] == "pass" for r in results)
    print(f"\n{passed}/{len(results)} passed")


if __name__ == "__main__":
    main()
