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
EXPONENTS = [("int", e) for e in range(-3, 6)] + [("float", t) for t in ["0.5", "2.0", "-1.5", "3.0"]]
SHIFTS = [0, 1, 2, 3, 7, 31, 32, 62, 63]
WORDS = ["a", "bc", "hello", "x y", "", "naïve", "日本語"]
STR_KEYS = [("str", k) for k in "abc"]
NUM_KEYS = [("int", 1), ("int", 2), ("int", 0), ("float", "1.0"), ("float", "2.5"), ("float", "2.0")]
CMPS = ["<", "<=", ">", ">=", "==", "!="]
ARITH = ["+", "-", "*", "%"]
MAX_DEPTH = 3


class Entry(NamedTuple):
    name: str
    kind: str
    mutable: bool
    size: int
    elem: str = "int"
    keys: tuple = ()


class Generator:
    def __init__(self, seed):
        self.rng = random.Random(seed)
        self.scope = []
        self.counter = 0
        self.deleted = set()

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
        choice = r.choice(
            ["decl", "decl", "print", "print", "assign", "update", "update", "array", "map", "aset", "mset", "mdel"]
            + ["if", "for"]
        )
        if nesting >= 2 and choice in ("if", "for"):
            choice = "print"
        mutables = [e for e in self.scope if e.mutable]
        arrays, maps = self.names("array"), self.names("map")
        compound = choice == "update"
        if compound:
            choice = r.choice(["assign", "aset", "mset"])
        if choice == "assign" and mutables:
            e = r.choice(mutables)
            return self.store(compound, ("var", e.name), e.kind)
        if choice == "aset" and arrays:
            e = r.choice(arrays)
            return self.store(compound, ("idx", ("var", e.name), self.index(e.size)), e.elem)
        # A compound write reads the key, so it only targets maps that still hold their declared keys.
        maps = [e for e in maps if e.name not in self.deleted or not compound]
        if choice == "mset" and maps:
            e = r.choice(maps)
            key = r.choice(e.keys) if compound else self.map_key(e)
            return self.store(compound, ("mget", e.name, key), e.elem)
        if choice == "mdel" and maps and nesting == 0:
            e = r.choice(maps)
            self.deleted.add(e.name)
            return ("do", ("mrem", e.name, self.map_key(e)))
        if choice == "array":
            elem = r.choice(["int", "int", "float", "str"])
            size = r.randint(1, 4)
            name = self.name("a")
            elems = [self.element(elem) for _ in range(size)]
            self.scope.append(Entry(name, "array", False, size, elem))
            return ("decl", "val", name, ("array", elems))
        if choice == "map":
            elem = r.choice(["int", "int", "float", "str"])
            if r.random() < 0.5:
                keys = r.sample(STR_KEYS, r.randint(1, 3))
            else:
                keys = [r.choice(NUM_KEYS) for _ in range(r.randint(1, 3))]
            name = self.name("m")
            pairs = [(k, self.element(elem)) for k in keys]
            self.scope.append(Entry(name, "map", False, 0, elem, tuple(dict.fromkeys(keys))))
            return ("decl", "val", name, ("map", pairs))
        if choice == "if":
            if r.random() < 0.8:
                cond = self.expr("bool", MAX_DEPTH)
            else:
                cond = self.expr(r.choice(["int", "float", "str"]), 2)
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
            return ("print", self.printable(nesting))
        kind = r.choice(["int", "float", "str", "bool"])
        mutable = r.random() < 0.5 and kind != "bool"
        value = self.expr(kind, MAX_DEPTH)
        name = self.name("v")
        self.scope.append(Entry(name, kind, mutable, 0))
        return ("decl", "var" if mutable else "val", name, value)

    def store(self, compound, target, kind):
        """A plain or compound write to target, which holds kind."""
        r = self.rng
        if not compound:
            return ("assign", target, self.expr(kind, MAX_DEPTH if target[0] == "var" else 2))
        op = "+" if kind == "str" else r.choice(ARITH)
        if kind != "str" and r.random() < 0.5:
            value = ("int", r.choice(SMALL_INTS))
        else:
            value = self.expr(r.choice(["int", "float"]) if kind == "float" else kind, 2)
        return ("update", op, target, value)

    def element(self, kind):
        if kind == "float" and self.rng.random() < 0.25:
            kind = "int"
        return self.expr(kind, 1)

    def index(self, size):
        pick = self.rng.random()
        if pick < 0.6:
            return ("int", self.rng.randint(-size, size - 1))
        if pick < 0.9:
            return ("bin", "%", self.expr("int", 1), ("int", size))
        return ("int", self.rng.choice([size, -size - 1]))

    def map_key(self, entry):
        pool = STR_KEYS if entry.keys[0][0] == "str" else NUM_KEYS
        return self.rng.choice(entry.keys if self.rng.random() < 0.8 else pool)

    def printable(self, nesting):
        r = self.rng
        arrays, maps = self.names("array"), self.names("map")
        pick = r.random()
        if arrays and pick < 0.15:
            return ("var", r.choice(arrays).name)
        if maps and pick < 0.3:
            return ("var", r.choice(maps).name)
        if maps and pick < 0.4:
            e = r.choice(maps)
            if nesting > 0 or r.random() < 0.5:
                return ("mget", e.name, self.map_key(e))
            self.deleted.add(e.name)
            return ("mrem", e.name, self.map_key(e))
        return self.expr(r.choice(["int", "float", "str", "bool"]), MAX_DEPTH)

    def expr(self, kind, depth):
        if kind == "bool":
            return self.bool_expr(depth)
        if depth <= 0 or self.rng.random() < 0.3:
            return self.leaf(kind)
        return getattr(self, f"{kind}_expr")(depth - 1)

    def int_expr(self, d):
        r = self.rng
        pick = r.random()
        if pick < 0.08:
            return ("neg", self.expr("int", d))
        if pick < 0.16:
            return ("bin", "**", self.expr("int", d), ("int", r.randint(0, 5)))
        if pick < 0.30:
            op = r.choice(["&", "|", "^", "<<", ">>"])
            right = self.expr(r.choice(["int", "float"]), d)
            if op in ("<<", ">>") and r.random() < 0.9:
                right = ("int", r.choice(SHIFTS))
            return ("bin", op, self.expr(r.choice(["int", "float"]), d), right)
        if pick < 0.35:
            return ("bnot", self.expr(r.choice(["int", "float"]), d))
        if pick < 0.42:
            return ("size", self.expr("str", d))
        if pick < 0.50:
            second = self.divisor(d) if r.random() > 0.03 else self.expr("float", d)
            return ("math", "div", self.expr("int", d), second)
        if pick < 0.55:
            return ("math", "mod", self.expr("int", d), self.divisor(d))
        op = r.choice(ARITH)
        return ("bin", op, self.expr("int", d), self.divisor(d) if op == "%" else self.expr("int", d))

    def float_expr(self, d):
        r = self.rng
        pick = r.random()
        if pick < 0.1:
            return ("neg", self.expr("float", d))
        if pick < 0.2:
            return ("bin", "**", self.expr(r.choice(["int", "float"]), d), r.choice(EXPONENTS))
        if pick < 0.27:
            return ("math", "mod", self.expr("float", d), self.expr(r.choice(["int", "float"]), d))
        op = r.choice(["+", "-", "*", "/", "%"])
        left = self.expr("float" if op != "/" else r.choice(["int", "float"]), d)
        return ("bin", op, left, self.expr(r.choice(["int", "float"]), d))

    def str_expr(self, d):
        r = self.rng
        pick = r.random()
        if pick < 0.4:
            return ("bin", "+", self.expr("str", d), self.expr("str", d))
        if pick < 0.6:
            return ("substring", self.expr("str", d), self.bound(d), self.bound(d))
        if pick < 0.8:
            inclusive = r.random() < 0.4
            start = self.bound(d) if r.random() < 0.75 else None
            end = self.bound(d) if inclusive or r.random() < 0.75 else None
            return ("slice", self.expr("str", d), start, end, inclusive)
        s = self.leaf("str")
        if s == ("str", ""):
            s = ("str", "bc")
        if r.random() < 0.9:
            return ("idx", s, ("bin", "%", self.expr("int", d), ("size", s)))
        return ("idx", s, ("int", r.randint(-6, 6)))

    def divisor(self, d):
        """An int that is usually a nonzero literal, to keep division by zero rare."""
        if self.rng.random() < 0.8:
            return ("int", self.rng.choice([n for n in SMALL_INTS if n]))
        return self.expr("int", d)

    def bound(self, d):
        if self.rng.random() < 0.8:
            return ("int", self.rng.randint(-7, 7))
        return self.expr("int", d)

    def bool_expr(self, depth):
        r = self.rng
        if depth <= 0 or r.random() < 0.5:
            pick = r.random()
            arrays = self.names("array")
            numbers = self.names("int") + self.names("float")
            if pick < 0.15:
                return self.leaf("bool")
            if pick < 0.35:
                return ("cmp", r.choice(CMPS), self.expr("str", 1), self.expr("str", 1))
            if pick < 0.5 and arrays:
                e = r.choice(arrays)
                other = ("var", r.choice(arrays).name)
                if r.random() < 0.5:
                    other = ("array", [self.leaf(e.elem) for _ in range(r.randint(0, 3))])
                return ("cmp", r.choice(["==", "!="]), ("var", e.name), other)
            if pick < 0.7 and numbers:
                literal = r.choice([("int", r.choice(SMALL_INTS)), ("float", r.choice(FLOATS))])
                return ("cmp", r.choice(CMPS), ("var", r.choice(numbers).name), literal)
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
        arrays = [e for e in self.names("array") if e.elem == kind]
        if arrays and r.random() < 0.3:
            e = r.choice(arrays)
            return ("idx", ("var", e.name), self.index(e.size))
        maps = [e for e in self.names("map") if e.elem == kind and e.name not in self.deleted]
        if maps and r.random() < 0.2:
            e = r.choice(maps)
            return ("mget", e.name, r.choice(e.keys))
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
    return 'use "std/math"\n' + "\n".join(_stmts(program, 0, _neon_stmt)) + "\n"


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


def _str(s):
    return json.dumps(s, ensure_ascii=False)


def _neon_bound(e):
    return "" if e is None else _neon_expr(e)


def _neon_expr(e):
    match e:
        case ("int", v):
            return _lit(v)
        case ("float", text):
            return text
        case ("str", s):
            return _str(s)
        case ("bool", b):
            return "true" if b else "false"
        case ("var", name):
            return name
        case ("neg", x):
            return f"(-{_neon_expr(x)})"
        case ("bnot", x):
            return f"(~{_neon_expr(x)})"
        case ("not", x):
            return f"(!{_neon_expr(x)})"
        case ("bin" | "cmp" | "logic", op, l, r):
            return f"({_neon_expr(l)} {op} {_neon_expr(r)})"
        case ("math", name, a, b):
            return f"math.{name}({_neon_expr(a)}, {_neon_expr(b)})"
        case ("size", s):
            return f"{_neon_expr(s)}.size()"
        case ("substring", s, a, b):
            return f"{_neon_expr(s)}.substring({_neon_expr(a)}, {_neon_expr(b)})"
        case ("slice", s, start, end, inclusive):
            dots = "..=" if inclusive else ".."
            return f"{_neon_expr(s)}[{_neon_bound(start)}{dots}{_neon_bound(end)}]"
        case ("idx", base, i):
            return f"{_neon_expr(base)}[{_neon_expr(i)}]"
        case ("mget", name, key):
            return f"{name}[{_neon_expr(key)}]"
        case ("mrem", name, key):
            return f"{name}.remove({_neon_expr(key)})"
        case ("array", elems):
            return "[" + ", ".join(map(_neon_expr, elems)) + "]"
        case ("map", pairs):
            return "{" + ", ".join(f"{_neon_expr(k)}: {_neon_expr(v)}" for k, v in pairs) + "}"
    raise ValueError(e)


PY_CALLS = {
    "+": "n_add",
    "-": "n_sub",
    "*": "n_mul",
    "%": "neon_rem",
    "**": "n_pow",
    "/": "n_div",
    "&": "n_and",
    "|": "n_or",
    "^": "n_xor",
    "<<": "n_shl",
    ">>": "n_shr",
}
PY_LOGIC = {"&&": "and", "||": "or"}


def _py_expr(e):
    match e:
        case ("int", v):
            return _lit(v)
        case ("float", text):
            return text
        case ("str", s):
            return _str(s)
        case ("bool", b):
            return str(b)
        case ("var", name):
            return name
        case ("neg", x):
            return f"n_neg({_py_expr(x)})"
        case ("bnot", x):
            return f"n_bnot({_py_expr(x)})"
        case ("not", x):
            return f"(not {_py_expr(x)})"
        case ("bin", op, l, r):
            return f"{PY_CALLS[op]}({_py_expr(l)}, {_py_expr(r)})"
        case ("cmp", "==", l, r):
            return f"n_eq({_py_expr(l)}, {_py_expr(r)})"
        case ("cmp", "!=", l, r):
            return f"(not n_eq({_py_expr(l)}, {_py_expr(r)}))"
        case ("cmp", op, l, r):
            return f"({_py_expr(l)} {op} {_py_expr(r)})"
        case ("logic", op, l, r):
            return f"({_py_expr(l)} {PY_LOGIC[op]} {_py_expr(r)})"
        case ("math", name, a, b):
            return f"math_{name}({_py_expr(a)}, {_py_expr(b)})"
        case ("size", s):
            return f"len({_py_expr(s)})"
        case ("substring", s, a, b):
            return f"n_substring({_py_expr(s)}, {_py_expr(a)}, {_py_expr(b)})"
        case ("slice", s, start, end, inclusive):
            return f"n_slice({_py_expr(s)}, {_py_none(start)}, {_py_none(end)}, {inclusive})"
        case ("idx", base, i):
            return f"n_idx({_py_expr(base)}, {_py_expr(i)})"
        case ("mget", name, key):
            return f"{name}.get({_py_expr(key)})"
        case ("mrem", name, key):
            return f"n_remove({name}, {_py_expr(key)})"
        case ("array", elems):
            return "[" + ", ".join(map(_py_expr, elems)) + "]"
        case ("map", pairs):
            return "{" + ", ".join(f"{_py_expr(k)}: {_py_expr(v)}" for k, v in pairs) + "}"
    raise ValueError(e)


def _py_none(e):
    return "None" if e is None else _py_expr(e)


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
        case ("update", op, target, e):
            return [f"{_neon_expr(target)} {op}= {_neon_expr(e)}"]
        case ("do", e):
            return [_neon_expr(e)]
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
        case ("update", op, target, e):
            return [_py_store(target, f"{PY_CALLS[op]}({_py_expr(target)}, {_py_expr(e)})")]
        case ("do", e):
            return [_py_expr(e)]
        case ("print", e):
            return [f"print(neon_str({_py_expr(e)}))"]
        case ("if", cond, then, other):
            lines = [f"if n_truthy({_py_expr(cond)}):"] + block(then)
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
