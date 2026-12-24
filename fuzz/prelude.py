# Emulates Neon where Python differs. difftest.py inlines this file at the top of each rendered program.
import math
import sys
from decimal import Decimal

I64_MIN = -(2**63)
I64_MAX = 2**63 - 1


class NeonError(Exception):
    pass


class NeonSet:
    """Python's set has no insertion order, which Neon prints."""

    def __init__(self, *items):
        # Python's True equals 1, but Neon keeps a bool apart from a number.
        keyed = {}
        for x in items:
            keyed.setdefault((type(x) is bool, x), x)
        self.items = list(keyed.values())


def neon_str(v):
    if v is None:
        return "nil"
    if v is True:
        return "true"
    if v is False:
        return "false"
    if isinstance(v, float):
        if math.isnan(v):
            return "NaN"
        if math.isinf(v):
            return "inf" if v > 0 else "-inf"
        s = repr(v)
        if "e" in s:
            s = format(Decimal(s), "f")
        return s[:-2] if s.endswith(".0") else s
    if isinstance(v, list):
        return "[" + ", ".join(map(neon_str, v)) + "]"
    if isinstance(v, dict):
        return "{" + ", ".join(f"{neon_str(k)}: {neon_str(x)}" for k, x in v.items()) + "}"
    if isinstance(v, NeonSet):
        return "#{" + ", ".join(map(neon_str, v.items)) + "}"
    return str(v)


def _checked(r, op):
    if not I64_MIN <= r <= I64_MAX:
        raise NeonError(f"integer overflow in {op}")
    return r


def _ints(a, b):
    return type(a) is int and type(b) is int


def n_add(a, b):
    return _checked(a + b, "+") if _ints(a, b) else a + b


def n_sub(a, b):
    return _checked(a - b, "-") if _ints(a, b) else a - b


def n_mul(a, b):
    return _checked(a * b, "*") if _ints(a, b) else a * b


def n_neg(a):
    return _checked(-a, "-") if type(a) is int else -a


def neon_rem(a, b):
    if _ints(a, b):
        if b == 0:
            raise NeonError("modulo by zero")
        r = abs(a) % abs(b)
        return -r if a < 0 else r
    try:
        return math.fmod(a, b)
    except ValueError:
        return math.nan


def n_pow(a, b):
    return _checked(a**b, "**")


def n_div(a, b):
    a, b = float(a), float(b)
    if b == 0:
        if a == 0 or math.isnan(a):
            return math.nan
        return math.copysign(math.inf, a) * math.copysign(1, b)
    return a / b


def n_idx(xs, i):
    if not -len(xs) <= i < len(xs):
        n = i + len(xs) if i < 0 else i
        raise NeonError(f"Array index out of bounds: index {i} (normalized: {n}) on array of length {len(xs)}.")
    return xs[i]


def n_set(xs, i, v):
    n_idx(xs, i)
    xs[i] = v
