"""Generate random programs, run each as Neon and as Python, compare them and save mismatches."""

import argparse
import json
import os
import random
import re
import subprocess
import sys
import tempfile
from typing import NamedTuple

FUZZ_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.dirname(FUZZ_DIR)
NEON_BIN = os.path.join(REPO_ROOT, "target", "release", "neon")
FAILURES_DIR = os.path.join(FUZZ_DIR, "difftest-failures")
TIMEOUT_SECONDS = 10
LOCATION = re.compile(r"\A\[[^\]]*\] ")

SMALL_INTS = [1, 2, 3, 7, 10, -1, -5, 100]
EDGE_INTS = [0, 4611686018427387904, 9223372036854775807]
EDGE_RATE = 0.04
FLOATS = ["0.0", "0.5", "1.5", "2.0", "0.1", "0.2", "100.25", "1e20", "1.5e-7"]
WORDS = ["a", "bc", "hello", "x y", ""]
KEYS = ["a", "b", "c"]
CMPS = ["<", "<=", ">", ">=", "==", "!="]
MAX_DEPTH = 3


class Entry(NamedTuple):
    name: str
    kind: str
    mutable: bool
    size: int


class Generator:
    def __init__(self, seed):
        self.rng = random.Random(seed)
        self.scope = []
        self.counter = 0

    def name(self, prefix):
        self.counter += 1
        return f"{prefix}{self.counter}"

    def names(self, kind):
        return [e for e in self.scope if e.kind == kind]

    def program(self):
        return self.block(self.rng.randint(4, 10), 0)

    def block(self, count, nesting):
        mark = len(self.scope)
        stmts = [self.stmt(nesting) for _ in range(count)]
        del self.scope[mark:]
        return stmts

    def stmt(self, nesting):
        r = self.rng
        choice = r.choice(["decl", "decl", "print", "print", "assign", "array", "map", "set", "if", "for"])
        if nesting >= 2 and choice in ("if", "for"):
            choice = "print"
        mutables = [e for e in self.scope if e.mutable]
        arrays, maps = self.names("array"), self.names("map")
        if choice == "assign" and mutables:
            e = r.choice(mutables)
            return ("assign", ("var", e.name), self.expr(e.kind, MAX_DEPTH))
        if choice == "set" and arrays:
            e = r.choice(arrays)
            return ("assign", ("idx", ("var", e.name), self.index(e.size)), self.expr("int", 2))
        if choice == "set" and maps:
            e = r.choice(maps)
            return ("assign", ("mget", e.name, ("str", r.choice(KEYS))), self.expr("int", 2))
        if choice == "array":
            size = r.randint(1, 4)
            name = self.name("a")
            elems = [self.expr("int", 1) for _ in range(size)]
            self.scope.append(Entry(name, "array", False, size))
            return ("decl", "val", name, ("array", elems))
        if choice == "map":
            name = self.name("m")
            pairs = [(("str", k), self.expr("int", 1)) for k in r.sample(KEYS, r.randint(1, 3))]
            self.scope.append(Entry(name, "map", False, 0))
            return ("decl", "val", name, ("map", pairs))
        if choice == "if":
            cond = self.expr("bool", MAX_DEPTH)
            then = self.block(r.randint(1, 3), nesting + 1)
            other = self.block(r.randint(1, 3), nesting + 1) if r.random() < 0.5 else None
            return ("if", cond, then, other)
        if choice == "for":
            lo = r.randint(0, 3)
            hi = r.randint(lo, lo + 4)
            var = self.name("i")
            mark = len(self.scope)
            self.scope.append(Entry(var, "int", False, 0))
            body = self.block(r.randint(1, 3), nesting + 1)
            del self.scope[mark:]
            return ("for", var, lo, hi, r.random() < 0.5, body)
        if choice == "print":
            return ("print", self.printable())
        kind = r.choice(["int", "float", "str", "bool"])
        mutable = r.random() < 0.5 and kind != "bool"
        value = self.expr(kind, MAX_DEPTH)
        name = self.name("v")
        self.scope.append(Entry(name, kind, mutable, 0))
        return ("decl", "var" if mutable else "val", name, value)

    def index(self, size):
        if self.rng.random() < 0.9:
            return ("int", self.rng.randint(-size, size - 1))
        return ("int", self.rng.choice([size, -size - 1]))

    def printable(self):
        r = self.rng
        arrays, maps = self.names("array"), self.names("map")
        pick = r.random()
        if arrays and pick < 0.15:
            return ("var", r.choice(arrays).name)
        if maps and pick < 0.3:
            return ("var", r.choice(maps).name)
        if maps and pick < 0.4:
            return ("mget", r.choice(maps).name, ("str", r.choice(KEYS + ["z"])))
        return self.expr(r.choice(["int", "float", "str", "bool"]), MAX_DEPTH)

    def expr(self, kind, depth):
        if kind == "bool":
            return self.bool_expr(depth)
        if depth <= 0 or self.rng.random() < 0.3:
            return self.leaf(kind)
        return getattr(self, f"{kind}_expr")(depth - 1)

    def int_expr(self, d):
        r = self.rng
        if r.random() < 0.1:
            return ("neg", self.expr("int", d))
        if r.random() < 0.1:
            return ("bin", "**", self.expr("int", d), ("int", r.randint(0, 5)))
        op = r.choice(["+", "-", "*", "%"])
        return ("bin", op, self.expr("int", d), self.expr("int", d))

    def float_expr(self, d):
        r = self.rng
        if r.random() < 0.1:
            return ("neg", self.expr("float", d))
        op = r.choice(["+", "-", "*", "/", "%"])
        left = self.expr("float" if op != "/" else r.choice(["int", "float"]), d)
        return ("bin", op, left, self.expr(r.choice(["int", "float"]), d))

    def str_expr(self, d):
        return ("bin", "+", self.expr("str", d), self.expr("str", d))

    def bool_expr(self, depth):
        r = self.rng
        if depth <= 0 or r.random() < 0.5:
            if r.random() < 0.2:
                return self.leaf("bool")
            if r.random() < 0.2:
                return ("cmp", r.choice(["==", "!="]), self.expr("str", 1), self.expr("str", 1))
            kind = r.choice(["int", "float"])
            return ("cmp", r.choice(CMPS), self.expr(kind, depth - 1), self.expr(r.choice(["int", "float"]), depth - 1))
        if r.random() < 0.2:
            return ("not", self.bool_expr(depth - 1))
        return ("logic", r.choice(["&&", "||"]), self.bool_expr(depth - 1), self.bool_expr(depth - 1))

    def leaf(self, kind):
        r = self.rng
        names = self.names(kind)
        if names and r.random() < 0.5:
            return ("var", r.choice(names).name)
        arrays = self.names("array")
        if kind == "int" and arrays and r.random() < 0.3:
            e = r.choice(arrays)
            return ("idx", ("var", e.name), self.index(e.size))
        if kind == "int":
            return ("int", r.choice(EDGE_INTS if r.random() < EDGE_RATE else SMALL_INTS))
        if kind == "float":
            return ("float", r.choice(FLOATS))
        if kind == "bool":
            return ("bool", r.random() < 0.5)
        return ("str", r.choice(WORDS))


def generate(seed):
    return Generator(seed).program()


def render_neon(program):
    return "\n".join(_stmts(program, 0, _neon_stmt)) + "\n"


def render_python(program):
    with open(os.path.join(FUZZ_DIR, "prelude.py")) as f:
        prelude = f.read()
    body = _stmts(program, 1, _py_stmt)
    return (
        prelude
        + "\n\ntry:\n"
        + "\n".join(body)
        + "\nexcept NeonError as e:\n    sys.stderr.write(f\"{e}\\n\")\n    sys.exit(70)\n"
    )


def _stmts(stmts, indent, stmt):
    lines = []
    for s in stmts:
        lines += ["    " * indent + line for line in stmt(s, lambda b: _stmts(b, 1, stmt))]
    return lines


def _lit(v):
    return f"({v})" if v < 0 else str(v)


def _neon_expr(e):
    match e:
        case ("int", v):
            return _lit(v)
        case ("float", text):
            return text
        case ("str", s):
            return json.dumps(s)
        case ("bool", b):
            return "true" if b else "false"
        case ("var", name):
            return name
        case ("neg", x):
            return f"(-{_neon_expr(x)})"
        case ("not", x):
            return f"(!{_neon_expr(x)})"
        case ("bin" | "cmp" | "logic", op, l, r):
            return f"({_neon_expr(l)} {op} {_neon_expr(r)})"
        case ("idx", base, i):
            return f"{_neon_expr(base)}[{_neon_expr(i)}]"
        case ("mget", name, key):
            return f"{name}[{_neon_expr(key)}]"
        case ("array", elems):
            return "[" + ", ".join(map(_neon_expr, elems)) + "]"
        case ("map", pairs):
            return "{" + ", ".join(f"{_neon_expr(k)}: {_neon_expr(v)}" for k, v in pairs) + "}"
    raise ValueError(e)


PY_CALLS = {"+": "n_add", "-": "n_sub", "*": "n_mul", "%": "neon_rem", "**": "n_pow", "/": "n_div"}
PY_LOGIC = {"&&": "and", "||": "or"}


def _py_expr(e):
    match e:
        case ("int", v):
            return _lit(v)
        case ("float", text):
            return text
        case ("str", s):
            return json.dumps(s)
        case ("bool", b):
            return str(b)
        case ("var", name):
            return name
        case ("neg", x):
            return f"n_neg({_py_expr(x)})"
        case ("not", x):
            return f"(not {_py_expr(x)})"
        case ("bin", op, l, r):
            return f"{PY_CALLS[op]}({_py_expr(l)}, {_py_expr(r)})"
        case ("cmp", op, l, r):
            return f"({_py_expr(l)} {op} {_py_expr(r)})"
        case ("logic", op, l, r):
            return f"({_py_expr(l)} {PY_LOGIC[op]} {_py_expr(r)})"
        case ("idx", base, i):
            return f"n_idx({_py_expr(base)}, {_py_expr(i)})"
        case ("mget", name, key):
            return f"{name}.get({_py_expr(key)})"
        case ("array", elems):
            return "[" + ", ".join(map(_py_expr, elems)) + "]"
        case ("map", pairs):
            return "{" + ", ".join(f"{_py_expr(k)}: {_py_expr(v)}" for k, v in pairs) + "}"
    raise ValueError(e)


def _py_store(target, value):
    match target:
        case ("var", name):
            return f"{name} = {value}"
        case ("idx", base, i):
            return f"n_set({_py_expr(base)}, {_py_expr(i)}, {value})"
        case ("mget", name, key):
            return f"{name}[{_py_expr(key)}] = {value}"
    raise ValueError(target)


def _neon_stmt(s, block):
    match s:
        case ("decl", kw, name, e):
            return [f"{kw} {name} = {_neon_expr(e)}"]
        case ("assign", target, e):
            return [f"{_neon_expr(target)} = {_neon_expr(e)}"]
        case ("print", e):
            return [f"print({_neon_expr(e)})"]
        case ("if", cond, then, other):
            lines = [f"if {_neon_expr(cond)} {{"] + block(then)
            if other:
                lines += ["} else {"] + block(other)
            return lines + ["}"]
        case ("for", var, lo, hi, inclusive, body):
            return [f"for {var} in {lo}{'..=' if inclusive else '..'}{hi} {{"] + block(body) + ["}"]
    raise ValueError(s)


def _py_stmt(s, block):
    match s:
        case ("decl", _, name, e):
            return [f"{name} = {_py_expr(e)}"]
        case ("assign", target, e):
            return [_py_store(target, _py_expr(e))]
        case ("print", e):
            return [f"print(neon_str({_py_expr(e)}))"]
        case ("if", cond, then, other):
            lines = [f"if {_py_expr(cond)}:"] + block(then)
            if other:
                lines += ["else:"] + block(other)
            return lines
        case ("for", var, lo, hi, inclusive, body):
            return [f"for {var} in range({lo}, {hi + 1 if inclusive else hi}):"] + block(body)
    raise ValueError(s)


def fail(message):
    print(message, file=sys.stderr)
    sys.exit(1)


def run_side(cmd):
    try:
        result = subprocess.run(cmd, capture_output=True, text=True, timeout=TIMEOUT_SECONDS)
    except subprocess.TimeoutExpired:
        return {"stdout": "", "error": f"timed out after {TIMEOUT_SECONDS}s", "status": None}
    lines = result.stderr.splitlines()
    error = LOCATION.sub("", lines[0]) if lines else ""
    return {"stdout": result.stdout, "error": error, "status": result.returncode}


def run_program(seed):
    program = generate(seed)
    neon_source, python_source = render_neon(program), render_python(program)
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "program.n")
        with open(path, "w") as f:
            f.write(neon_source)
        neon = run_side([NEON_BIN, path])
    python = run_side(["python3", "-I", "-c", python_source])
    return neon_source, python_source, neon, python


def save_failure(seed, neon_source, python_source, neon, python):
    directory = os.path.join(FAILURES_DIR, str(seed))
    os.makedirs(directory, exist_ok=True)
    report = f"seed: {seed}\n"
    for name, side in (("neon", neon), ("python", python)):
        report += f"\n== {name} ==\nstatus: {side['status']}\nerror: {side['error']}\nstdout:\n{side['stdout']}"
    for name, text in (("program.n", neon_source), ("program.py", python_source), ("result.txt", report)):
        with open(os.path.join(directory, name), "w") as f:
            f.write(text)
    return directory


def main(argv=None):
    parser = argparse.ArgumentParser(description="Run generated programs on Neon and Python and compare them.")
    parser.add_argument("--seed", type=int, default=random.randrange(2**32), help="seed of the first program")
    parser.add_argument("--count", type=int, default=100, help="number of programs")
    args = parser.parse_args(argv)
    if not os.path.exists(NEON_BIN):
        fail(f"{NEON_BIN} not found; run `cargo build --release` first")
    print(f"seed {args.seed}, count {args.count}")
    matched = 0
    for seed in range(args.seed, args.seed + args.count):
        neon_source, python_source, neon, python = run_program(seed)
        if neon == python and neon["status"] is not None:
            matched += 1
            continue
        directory = save_failure(seed, neon_source, python_source, neon, python)
        print(f"MISMATCH seed {seed}, saved to {directory}")
    print(f"{matched}/{args.count} matched")
    return 0 if matched == args.count else 1


if __name__ == "__main__":
    sys.exit(main())
