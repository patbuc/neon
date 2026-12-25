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


def _type_name(v):
    return "nil" if v is None else "string" if isinstance(v, str) else "number"


def _numbers(op, a, b):
    if any(v is None or isinstance(v, str) for v in (a, b)):
        raise NeonError(f"Operands of '{op}' must be numbers, got {_type_name(a)} and {_type_name(b)}")


def n_add(a, b):
    if _ints(a, b):
        return _checked(a + b, "+")
    if a is None or b is None or isinstance(a, str) != isinstance(b, str):
        raise NeonError("Operands must be two numbers or two strings")
    return a + b


def n_sub(a, b):
    _numbers("-", a, b)
    return _checked(a - b, "-") if _ints(a, b) else a - b


def n_mul(a, b):
    _numbers("*", a, b)
    return _checked(a * b, "*") if _ints(a, b) else a * b


def n_neg(a):
    return _checked(-a, "-") if type(a) is int else -a


def neon_rem(a, b):
    _numbers("%", a, b)
    if _ints(a, b):
        if b == 0:
            raise NeonError("modulo by zero")
        r = abs(a) % abs(b)
        return -r if a < 0 else r
    try:
        return math.fmod(a, b)
    except ValueError:
        return math.nan


def _odd_integer(x):
    return x == math.floor(x) and x % 2 == 1


def _float_pow(a, b):
    try:
        return math.pow(a, b)
    except OverflowError:
        return -math.inf if a < 0 and _odd_integer(b) else math.inf
    except ValueError:
        if a == 0 and b < 0:
            return -math.inf if math.copysign(1, a) < 0 and _odd_integer(b) else math.inf
        return math.nan


def n_pow(a, b):
    if _ints(a, b) and b >= 0:
        return _checked(a**b, "**")
    return _float_pow(float(a), float(b))


def _to_i64(x):
    if not isinstance(x, float):
        return x
    if not math.isfinite(x):
        return 0
    return max(I64_MIN, min(I64_MAX, int(x)))


def n_and(a, b):
    return _to_i64(a) & _to_i64(b)


def n_or(a, b):
    return _to_i64(a) | _to_i64(b)


def n_xor(a, b):
    return _to_i64(a) ^ _to_i64(b)


def n_bnot(a):
    return ~_to_i64(a)


def _shift_count(b, op):
    count = _to_i64(b)
    if not 0 <= count <= 63:
        raise NeonError(f"shift count {count} out of range in {op}")
    return count


def n_shl(a, b):
    count = _shift_count(b, "<<")
    r = (_to_i64(a) << count) & (2**64 - 1)
    return r - 2**64 if r > I64_MAX else r


def n_shr(a, b):
    return _to_i64(a) >> _shift_count(b, ">>")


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
        kind = "string" if isinstance(xs, str) else "array"
        raise NeonError(
            f"{kind.capitalize()} index out of bounds: index {i} (normalized: {n}) on {kind} of length {len(xs)}."
        )
    return xs[i]


def n_set(xs, i, v):
    n_idx(xs, i)
    xs[i] = v


def n_truthy(v):
    return v is not None and v is not False


def n_eq(a, b):
    """Python's list equality treats an object as equal to itself, so NaN == NaN inside a list."""
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(n_eq(x, y) for x, y in zip(a, b))
    return a == b


def math_div(a, b):
    if isinstance(a, float) or isinstance(b, float):
        raise NeonError("div() expects two integers, got float")
    if b == 0:
        raise NeonError("div() division by zero")
    return _checked(a // b, "div()")


def math_mod(a, b):
    if _ints(a, b):
        if b == 0:
            raise NeonError("mod() division by zero")
        return a % abs(b)
    a, b = float(a), float(b)
    if b == 0:
        raise NeonError("mod() division by zero")
    if not (math.isfinite(a) and math.isfinite(b)):
        raise NeonError("mod() requires finite numbers")
    r = math.fmod(a, b)
    if r < 0:
        r += abs(b)
    return 0.0 if r >= abs(b) else r + 0.0


def n_substring(s, start, end, inclusive=False):
    n = len(s)
    start = start + n if start < 0 else start
    end = (end + n if end < 0 else end) + inclusive
    return s[max(0, min(n, start)) : max(0, min(n, end))]


def n_slice(s, start, end, inclusive):
    """s[start..end] or s[start..=end]; an omitted bound is None."""
    start = 0 if start is None else start
    if end is None:
        end, inclusive = -1, True
    if end - start + inclusive > 2**53:
        raise NeonError(f"Range must have at most 2^53 elements, got {start}..{'=' if inclusive else ''}{end}")
    return n_substring(s, start, end, inclusive)


def n_remove(m, key):
    return m.pop(key, None)
