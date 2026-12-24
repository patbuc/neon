"""Generate a random program tree from a seed and render it as Neon and as Python."""

import json
import os
import random
from typing import NamedTuple

FUZZ_DIR = os.path.dirname(os.path.abspath(__file__))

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
    size: int  # an array's length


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
            return ("assign", e.name, self.expr(e.kind, MAX_DEPTH))
        if choice == "set" and arrays:
            e = r.choice(arrays)
            return ("aset", e.name, self.index(e.size), self.expr("int", 2))
        if choice == "set" and maps:
            return ("mset", r.choice(maps).name, r.choice(KEYS), self.expr("int", 2))
        if choice == "array":
            size = r.randint(1, 4)
            name = self.name("a")
            elems = [self.expr("int", 1) for _ in range(size)]
            self.scope.append(Entry(name, "array", False, size))
            return ("decl", "val", name, ("array", elems))
        if choice == "map":
            name = self.name("m")
            pairs = [(k, self.expr("int", 1)) for k in r.sample(KEYS, r.randint(1, 3))]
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
            return self.rng.randint(-size, size - 1)
        return self.rng.choice([size, -size - 1])

    def printable(self):
        r = self.rng
        arrays, maps = self.names("array"), self.names("map")
        pick = r.random()
        if arrays and pick < 0.15:
            return ("var", r.choice(arrays).name)
        if maps and pick < 0.3:
            return ("var", r.choice(maps).name)
        if maps and pick < 0.4:
            return ("mget", r.choice(maps).name, r.choice(KEYS + ["z"]))
        return self.expr(r.choice(["int", "float", "str", "bool"]), MAX_DEPTH)

    def expr(self, kind, depth):
        r = self.rng
        if kind == "bool":
            return self.bool_expr(depth)
        if depth <= 0 or r.random() < 0.3:
            return self.leaf(kind)
        if kind == "str":
            return ("bin", "+", self.expr("str", depth - 1), self.expr("str", depth - 1))
        if kind == "int":
            if r.random() < 0.1:
                return ("neg", self.expr("int", depth - 1))
            if r.random() < 0.1:
                return ("bin", "**", self.expr("int", depth - 1), ("int", r.randint(0, 5)))
            op = r.choice(["+", "-", "*", "%"])
            return ("bin", op, self.expr("int", depth - 1), self.expr("int", depth - 1))
        if r.random() < 0.1:
            return ("neg", self.expr("float", depth - 1))
        op = r.choice(["+", "-", "*", "/", "%"])
        left = self.expr("float" if op != "/" else r.choice(["int", "float"]), depth - 1)
        return ("bin", op, left, self.expr(r.choice(["int", "float"]), depth - 1))

    def bool_expr(self, depth):
        r = self.rng
        if depth <= 0 or r.random() < 0.5:
            if r.random() < 0.2:
                names = self.names("bool")
                if names and r.random() < 0.5:
                    return ("var", r.choice(names).name)
                return ("bool", r.random() < 0.5)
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
            return ("idx", e.name, self.index(e.size))
        if kind == "int":
            return ("int", r.choice(EDGE_INTS if r.random() < EDGE_RATE else SMALL_INTS))
        if kind == "float":
            return ("float", r.choice(FLOATS))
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
        case ("idx", name, i):
            return f"{name}[{_neon_expr(('int', i))}]"
        case ("mget", name, key):
            return f"{name}[{json.dumps(key)}]"
        case ("array", elems):
            return "[" + ", ".join(map(_neon_expr, elems)) + "]"
        case ("map", pairs):
            return "{" + ", ".join(f"{json.dumps(k)}: {_neon_expr(v)}" for k, v in pairs) + "}"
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
        case ("idx", name, i):
            return f"n_idx({name}, {i})"
        case ("mget", name, key):
            return f"{name}.get({json.dumps(key)})"
        case ("array", elems):
            return "[" + ", ".join(map(_py_expr, elems)) + "]"
        case ("map", pairs):
            return "{" + ", ".join(f"{json.dumps(k)}: {_py_expr(v)}" for k, v in pairs) + "}"
    raise ValueError(e)


def _neon_stmt(s, block):
    match s:
        case ("decl", kw, name, e):
            return [f"{kw} {name} = {_neon_expr(e)}"]
        case ("assign", name, e):
            return [f"{name} = {_neon_expr(e)}"]
        case ("aset", name, i, e):
            return [f"{name}[{_neon_expr(('int', i))}] = {_neon_expr(e)}"]
        case ("mset", name, key, e):
            return [f"{name}[{json.dumps(key)}] = {_neon_expr(e)}"]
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
        case ("decl", _, name, e) | ("assign", name, e):
            return [f"{name} = {_py_expr(e)}"]
        case ("aset", name, i, e):
            return [f"n_set({name}, {i}, {_py_expr(e)})"]
        case ("mset", name, key, e):
            return [f"{name}[{json.dumps(key)}] = {_py_expr(e)}"]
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
