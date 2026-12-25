import contextlib
import functools
import io
import importlib.util
import os
import subprocess
import tempfile
import unittest
from unittest import mock

FUZZ_DIR = os.path.dirname(os.path.abspath(__file__))


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(FUZZ_DIR, f"{name}.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


difftest = load("difftest")
prelude = load("prelude")


def i64(v):
    return f"(-{prelude.I64_MAX} - 1)" if v == prelude.I64_MIN else f"({v})"


def math_inf():
    return prelude.n_div(1, 0)


def needs_neon(test):
    @functools.wraps(test)
    def wrapper(self):
        if not os.path.exists(difftest.NEON_BIN):
            self.fail(f"{difftest.NEON_BIN} missing; run cargo build --release")
        test(self)

    return wrapper


def run_neon(source, *flags):
    with tempfile.NamedTemporaryFile("w", suffix=".n", delete=False) as f:
        f.write(source)
    try:
        return subprocess.run([difftest.NEON_BIN, *flags, f.name], capture_output=True, text=True)
    finally:
        os.unlink(f.name)


def error_message(result):
    return result.stderr.splitlines()[0].split("] ", 1)[1]


def run_pair(program):
    neon = run_neon(difftest.render_neon(program))
    python = subprocess.run(
        ["python3", "-I", "-c", difftest.render_python(program)], capture_output=True, text=True
    )
    return neon, python


class DifftestTest(unittest.TestCase):
    def test_same_seed_same_program(self):
        for seed in (1, 2, 3):
            program = difftest.generate(seed)
            self.assertEqual(program, difftest.generate(seed))
            self.assertEqual(difftest.render_neon(program), difftest.render_neon(difftest.generate(seed)))
            self.assertEqual(difftest.render_python(program), difftest.render_python(difftest.generate(seed)))
        self.assertNotEqual(difftest.generate(1), difftest.generate(2))

    @needs_neon
    def test_prints_like_neon(self):
        cases = [
            ("3.0", 3.0),
            ("-0.0", -0.0),
            ("1e20", 1e20),
            ("1.5e-7", 1.5e-7),
            ("0.1 + 0.2", 0.1 + 0.2),
            ("100.25", 100.25),
            ("1 / 0", prelude.n_div(1, 0)),
            ("-1 / 0", prelude.n_div(-1, 0)),
            ("1 / -0.0", prelude.n_div(1, -0.0)),
            ("-1 / -0.0", prelude.n_div(-1, -0.0)),
            ("0 / 0", prelude.n_div(0, 0)),
            ("(0 / 0) / 0", prelude.n_div(prelude.n_div(0, 0), 0)),
            ("true", True),
            ("false", False),
            ("nil", None),
            ("[]", []),
            ('[1, 2.0, "s", nil, true]', [1, 2.0, "s", None, True]),
            ("[[1, 2.0], [3]]", [[1, 2.0], [3]]),
            ('{"a": "b", "c": 1.0}', {"a": "b", "c": 1.0}),
            ("{1.0: 2, 1: 3}", {1.0: 2, 1: 3}),
            ("{}", {}),
            ("#{1}", prelude.NeonSet(1)),
            ("#{3, 1, 2}", prelude.NeonSet(3, 1, 2)),
            ('#{"b", "a", 2.5, 1}', prelude.NeonSet("b", "a", 2.5, 1)),
            ("#{1, 1.0, true}", prelude.NeonSet(1, 1.0, True)),
            ("#{}", prelude.NeonSet()),
        ]
        result = run_neon("".join(f"print({source})\n" for source, _ in cases))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines(), [prelude.neon_str(value) for _, value in cases])

    @needs_neon
    def test_remainder_sign(self):
        cases = [(-7, 3), (7, -3), (-7, -3), (7, 3), (-7.5, 2), (7.5, -2), (5.0, 0), (-0.0, 3)]
        result = run_neon("".join(f"print(({a!r}) % ({b!r}))\n" for a, b in cases))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines(), [prelude.neon_str(prelude.neon_rem(a, b)) for a, b in cases])
        with self.assertRaises(prelude.NeonError) as caught:
            prelude.neon_rem(5, 0)
        self.assertEqual(str(caught.exception), error_message(run_neon("print(5 % 0)\n")))

    def check_prints(self, cases):
        """Each case is (Neon source, emulated value); the emulation must print as Neon does."""
        result = run_neon("use \"std/math\"\n" + "".join(f"print({source})\n" for source, _ in cases))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines(), [prelude.neon_str(value) for _, value in cases])

    def check_error(self, source, emulated):
        with self.assertRaises(prelude.NeonError) as caught:
            emulated()
        expected = error_message(run_neon(f'use "std/math"\nprint({source})\n'))
        self.assertEqual(str(caught.exception), expected)

    @needs_neon
    def test_power(self):
        big = prelude.I64_MAX
        cases = [
            ("2 ** -1", prelude.n_pow(2, -1)),
            ("(-2) ** -3", prelude.n_pow(-2, -3)),
            ("0 ** -1", prelude.n_pow(0, -1)),
            ("(-0.0) ** -3", prelude.n_pow(-0.0, -3)),
            ("(-0.0) ** -2", prelude.n_pow(-0.0, -2)),
            ("(-0.0) ** 3", prelude.n_pow(-0.0, 3)),
            ("(1 ** -5) + 1.5", prelude.n_add(prelude.n_pow(1, -5), 1.5)),
            ("2.5 ** 2", prelude.n_pow(2.5, 2)),
            ("2 ** 0.5", prelude.n_pow(2, 0.5)),
            ("(-8) ** 0.5", prelude.n_pow(-8, 0.5)),
            ("0.0 ** 0", prelude.n_pow(0.0, 0)),
            ("(0 / 0) ** 0", prelude.n_pow(prelude.n_div(0, 0), 0)),
            ("1e300 ** 2", prelude.n_pow(1e300, 2)),
            ("(-1e300) ** 3", prelude.n_pow(-1e300, 3)),
            ("(-1e300) ** 2", prelude.n_pow(-1e300, 2)),
            ("(1 / 0) ** -1", prelude.n_pow(prelude.n_div(1, 0), -1)),
            ("(-2) ** 63", prelude.n_pow(-2, 63)),
            (f"{big} ** 1", prelude.n_pow(big, 1)),
            (f"({big} ** 0) + 0.5", prelude.n_add(prelude.n_pow(big, 0), 0.5)),
        ]
        self.check_prints(cases)
        self.check_error("(-2) ** 64", lambda: prelude.n_pow(-2, 64))
        self.check_error("3 ** 40", lambda: prelude.n_pow(3, 40))

    @needs_neon
    def test_bitwise_operators(self):
        top, low = prelude.I64_MAX, prelude.I64_MIN
        operands = ["5", "-5", "3", "5.7", "-5.7", "1e20", "-1e20", "(0 / 0)", "(1 / 0)", "(-1 / 0)", "9.3e18", "-0.5", str(top)]
        values = [eval(o.replace("(0 / 0)", "prelude.n_div(0, 0)").replace("(-1 / 0)", "prelude.n_div(-1, 0)").replace("(1 / 0)", "prelude.n_div(1, 0)")) for o in operands]
        ops = {"&": prelude.n_and, "|": prelude.n_or, "^": prelude.n_xor}
        cases = []
        for op, fn in ops.items():
            for (ls, lv), (rs, rv) in [(x, y) for x in zip(operands, values) for y in zip(operands, values)][::7]:
                cases.append((f"({ls}) {op} ({rs})", fn(lv, rv)))
        cases += [(f"~({s})", prelude.n_bnot(v)) for s, v in zip(operands, values)]
        cases += [(f"({s}) << 1", prelude.n_shl(v, 1)) for s, v in zip(operands, values)]
        cases += [(f"({s}) >> 1", prelude.n_shr(v, 1)) for s, v in zip(operands, values)]
        cases += [(f"1 << {c}", prelude.n_shl(1, c)) for c in (0, 31, 32, 62, 63)]
        cases += [(f"3 << {c}", prelude.n_shl(3, c)) for c in (61, 62, 63)]
        cases += [(f"{i64(low)} >> {c}", prelude.n_shr(low, c)) for c in (0, 1, 63)]
        cases += [(f"-1 >> 63", prelude.n_shr(-1, 63)), ("1 << 2.9", prelude.n_shl(1, 2.9)), ("1 << (1 / 0)", prelude.n_shl(1, math_inf()))]
        self.check_prints(cases)

    @needs_neon
    def test_shift_count_errors(self):
        for op, fn in (("<<", prelude.n_shl), (">>", prelude.n_shr)):
            for count in ("64", "-1", "1e30", "-1e30", "100"):
                with self.subTest(op=op, count=count):
                    self.check_error(f"1 {op} {count}", lambda: fn(1, float(count) if "e" in count else int(count)))

    @needs_neon
    def test_math_div_and_mod(self):
        cases = [(f"math.div({i64(a)}, {i64(b)})", prelude.math_div(a, b)) for a, b in [(7, 2), (-7, 2), (7, -2), (-7, -2), (0, 5), (prelude.I64_MAX, 2), (prelude.I64_MIN, 3)]]
        pairs = [(7, 3), (-7, 3), (7, -3), (-7, -3), (0, -5), (7.5, 2), (-7.5, 2), (7.5, -2), (-0.0, 3), (-6.0, 3), (1e20, 3), (2, 2.5), (-1.95, -1317624576693539401), (1e-20, 2), (-1e-20, 2), (prelude.I64_MIN, -1)]
        cases += [(f"math.mod({i64(a) if isinstance(a, int) else repr(a)}, {i64(b) if isinstance(b, int) else repr(b)})", prelude.math_mod(a, b)) for a, b in pairs]
        self.check_prints(cases)
        self.check_error("math.div(7, 0)", lambda: prelude.math_div(7, 0))
        self.check_error("math.div(7.0, 2)", lambda: prelude.math_div(7.0, 2))
        self.check_error("math.div(7, 2.0)", lambda: prelude.math_div(7, 2.0))
        self.check_error("math.div(7.5, 0)", lambda: prelude.math_div(7.5, 0))
        self.check_error(f"math.div({i64(prelude.I64_MIN)}, -1)", lambda: prelude.math_div(prelude.I64_MIN, -1))
        self.check_error("math.mod(7, 0)", lambda: prelude.math_mod(7, 0))
        self.check_error("math.mod(7.5, 0)", lambda: prelude.math_mod(7.5, 0))
        self.check_error("math.mod(7, 0.0)", lambda: prelude.math_mod(7, 0.0))
        self.check_error("math.mod(1 / 0, 2)", lambda: prelude.math_mod(math_inf(), 2))
        self.check_error("math.mod(5.5, 1 / 0)", lambda: prelude.math_mod(5.5, math_inf()))

    @needs_neon
    def test_substring_and_slices(self):
        word = "日本語abc"
        cases = []
        for a, b in [(1, 3), (3, 1), (-2, 6), (-9, 2), (6, 6), (7, 9), (1, -1), (-3, -1), (0, prelude.I64_MAX), (prelude.I64_MIN, 2)]:
            cases.append((f'"{word}".substring({i64(a)}, {i64(b)})', prelude.n_substring(word, a, b)))
        bounds = [(1, 3), (None, 2), (2, None), (None, None), (-3, None), (None, -1), (-3, -1), (3, 1), (1, 9), (-9, 2), (6, None), (7, None), (-1, -3), (0, -6)]
        for a, b in bounds:
            text = f'"{word}"[{"" if a is None else a}..{"" if b is None else b}]'
            cases.append((text, prelude.n_slice(word, a, b, False)))
            if b is not None:
                text = f'"{word}"[{"" if a is None else a}..={b}]'
                cases.append((text, prelude.n_slice(word, a, b, True)))
        cases += [(f'"{word}"[..=-9]', prelude.n_slice(word, None, -9, True)), ('""[..]', prelude.n_slice("", None, None, False))]
        cases += [(f'"{word}"[0..9007199254740992]', prelude.n_slice(word, 0, 2**53, False))]
        cases += [(f'"{word}"[-1..9007199254740991]', prelude.n_slice(word, -1, 2**53 - 1, False))]
        cases += [(f'"{word}"[9007199254740993..]', prelude.n_slice(word, 2**53 + 1, None, False))]
        cases += [(f'"{word}"[0..=9007199254740991]', prelude.n_slice(word, 0, 2**53 - 1, True))]
        self.check_prints(cases)
        for source, args in [
            ('"abc"[0..9007199254740993]', (0, 2**53 + 1, False)),
            ('"abc"[0..=9007199254740992]', (0, 2**53, True)),
            ('"abc"[-1..9007199254740992]', (-1, 2**53, False)),
            ('"abc"[-9007199254740993..2]', (-(2**53) - 1, 2, False)),
            ('"abc"[-9007199254740993..]', (-(2**53) - 1, None, False)),
            ('"abc"[..9223372036854775807]', (None, prelude.I64_MAX, False)),
        ]:
            with self.subTest(source):
                self.check_error(source, lambda: prelude.n_slice("abc", *args))

    @needs_neon
    def test_string_index_errors(self):
        for index in (3, -4, 100, prelude.I64_MAX):
            with self.subTest(index=index):
                self.check_error(f'"abc"[({index})]', lambda: prelude.n_idx("abc", index))
        self.check_error('""[0]', lambda: prelude.n_idx("", 0))
        self.check_prints([('"日本語"[-1]', prelude.n_idx("日本語", -1)), ('"日本語"[1]', prelude.n_idx("日本語", 1))])

    @needs_neon
    def test_equality_and_truthiness(self):
        nan = prelude.n_div(0, 0)
        self.check_prints(
            [
                ("[0 / 0] == [0 / 0]", prelude.n_eq([nan], [nan])),
                ("[[0 / 0]] != [[0 / 0]]", not prelude.n_eq([[nan]], [[nan]])),
                ("[1, 2.0] == [1.0, 2]", prelude.n_eq([1, 2.0], [1.0, 2])),
                ("[1] == [1, 2]", prelude.n_eq([1], [1, 2])),
                ('["a"] == [1]', prelude.n_eq(["a"], [1])),
                ("[] == []", prelude.n_eq([], [])),
                ("(0 / 0) == (0 / 0)", prelude.n_eq(nan, nan)),
            ]
        )
        for source, value in [("0", 0), ("0.0", 0.0), ('""', ""), ("1 / 0", math_inf()), ("false", False), ("nil", None), ("[]", [])]:
            with self.subTest(source):
                program = f'if {source} {{\n    print("truthy")\n}} else {{\n    print("falsy")\n}}\n'
                expected = "truthy" if prelude.n_truthy(value) else "falsy"
                self.assertEqual(run_neon(program).stdout, expected + "\n")

    @needs_neon
    def test_type_errors(self):
        cases = [
            ('1 + "a"', lambda: prelude.n_add(1, "a")),
            ('"a" + 1', lambda: prelude.n_add("a", 1)),
            ("nil + 1", lambda: prelude.n_add(None, 1)),
            ("1 + nil", lambda: prelude.n_add(1, None)),
            ('"a" - "a"', lambda: prelude.n_sub("a", "a")),
            ("nil - 1", lambda: prelude.n_sub(None, 1)),
            ('"a" * 2', lambda: prelude.n_mul("a", 2)),
            ("1 * nil", lambda: prelude.n_mul(1, None)),
            ('"a" % "b"', lambda: prelude.neon_rem("a", "b")),
            ("nil % 2", lambda: prelude.neon_rem(None, 2)),
        ]
        for source, emulated in cases:
            with self.subTest(source):
                self.check_error(source, emulated)

    @needs_neon
    def test_map_keys_and_remove(self):
        program = (
            'val m = {1: "a", 2.5: "b"}\nm[1.0] = "c"\nprint(m)\nprint(m.remove(1))\nprint(m.remove(1.0))\n'
            'm[1] = "d"\nprint(m)\nprint(m.remove(2.5))\nm[2.5] = "e"\nprint(m)\nprint(m[1.0])\n'
        )
        m = {1: "a", 2.5: "b"}
        m[1.0] = "c"
        lines = [prelude.neon_str(m), "c", "nil"]
        prelude.n_remove(m, 1)
        m[1] = "d"
        lines += [prelude.neon_str(m), "b"]
        prelude.n_remove(m, 2.5)
        m[2.5] = "e"
        lines += [prelude.neon_str(m), prelude.neon_str(m.get(1.0))]
        self.assertEqual(run_neon(program).stdout.splitlines(), lines)
        self.assertEqual(prelude.n_remove(m, 99), None)

    def test_generator_reaches_every_construct(self):
        def tags(e):
            if isinstance(e, tuple):
                if e and isinstance(e[0], str):
                    yield e[0] if e[0] != "bin" else e[1]
                for part in e:
                    yield from tags(part)
            elif isinstance(e, list):
                for part in e:
                    yield from tags(part)

        seen = set()
        for seed in range(300):
            seen.update(tags(difftest.generate(seed)))
        expected = {"&", "|", "^", "<<", ">>", "bnot", "**", "update", "size", "substring", "slice", "idx", "mget", "mrem",
                    "math", "do", "if", "for", "cmp", "array", "map", "assign", "decl", "print", "%", "/"}
        self.assertEqual(expected - seen, set())

    @needs_neon
    def test_integer_overflow(self):
        top, low = prelude.I64_MAX, prelude.I64_MIN
        cases = [
            (f"{top} + 1", lambda: prelude.n_add(top, 1)),
            (f"(-{top} - 1) - 1", lambda: prelude.n_sub(low, 1)),
            (f"{top} * 2", lambda: prelude.n_mul(top, 2)),
            ("2 ** 63", lambda: prelude.n_pow(2, 63)),
            (f"-(-{top} - 1)", lambda: prelude.n_neg(low)),
        ]
        for source, emulated in cases:
            with self.subTest(source):
                with self.assertRaises(prelude.NeonError) as caught:
                    emulated()
                expected = error_message(run_neon(f"print({source})\n"))
                self.assertTrue(expected.startswith("integer overflow in "), expected)
                self.assertEqual(str(caught.exception), expected)

    def test_no_overflow_inside_i64(self):
        self.assertEqual(prelude.n_add(prelude.I64_MAX, 0), prelude.I64_MAX)
        self.assertEqual(prelude.n_pow(2, 62), 2**62)
        self.assertEqual(prelude.n_mul(prelude.I64_MIN, 1), prelude.I64_MIN)

    @needs_neon
    def test_index_errors(self):
        xs = [1, 2, 3]
        for index in (5, 3, -4, -9):
            with self.subTest(index=index):
                setup = "val a = [1, 2, 3]\n"
                read = error_message(run_neon(f"{setup}print(a[({index})])\n"))
                write = error_message(run_neon(f"{setup}a[({index})] = 1\n"))
                with self.assertRaises(prelude.NeonError) as caught:
                    prelude.n_idx(xs, index)
                self.assertEqual(str(caught.exception), read)
                with self.assertRaises(prelude.NeonError) as caught:
                    prelude.n_set(xs, index, 1)
                self.assertEqual(str(caught.exception), write)

    @needs_neon
    def test_every_construct_agrees(self):
        def var(name):
            return ("var", name)

        def int_(v):
            return ("int", v)

        def float_(text):
            return ("float", text)

        def str_(s):
            return ("str", s)

        def cmp(op, a, b):
            return ("print", ("cmp", op, int_(a), int_(b)))

        def binary(op, a, b):
            return ("print", ("bin", op, a, b))

        program = [
            ("decl", "val", "a", ("array", [int_(1), int_(-2), int_(3)])),
            ("decl", "val", "m", ("map", [(str_("a"), int_(1)), (str_("b"), int_(2))])),
            ("decl", "var", "x", int_(-7)),
            ("decl", "val", "t", ("bool", True)),
            ("decl", "val", "f", ("bool", False)),
        ]
        for op in ["+", "-", "*", "%", "/"]:
            program += [binary(op, int_(a), int_(b)) for a, b in [(7, 3), (-7, 3), (7, -2)]]
            program.append(binary(op, float_("7.5"), float_("2.0")))
            program.append(binary(op, int_(5), float_("0.5")))
        program.append(binary("+", str_("a"), str_("b c")))
        program += [binary("**", int_(b), int_(e)) for b, e in [(2, 0), (3, 4), (-2, 3)]]
        program += [("print", ("neg", int_(4))), ("print", ("neg", float_("2.5"))), ("print", ("neg", var("x")))]
        program += [("print", ("not", var(n))) for n in "tf"]
        for op in ["&&", "||"]:
            program += [("print", ("logic", op, var(a), var(b))) for a in "tf" for b in "tf"]
        for op in ["<", "<=", ">", ">=", "==", "!="]:
            program += [cmp(op, a, 2) for a in (1, 2, 3)]
            program.append(("print", ("cmp", op, float_("1.5"), int_(1))))
        program += [("print", ("cmp", op, str_("a"), str_(s))) for op in ["==", "!="] for s in ("a", "b")]
        program += [("print", ("idx", var("a"), int_(i))) for i in (0, 2, -1, -3)]
        program += [("print", ("mget", "m", str_("a"))), ("print", ("mget", "m", str_("z")))]
        program += [
            ("assign", ("idx", var("a"), int_(1)), int_(9)),
            ("assign", ("idx", var("a"), int_(-1)), int_(8)),
            ("assign", ("mget", "m", str_("a")), int_(5)),
            ("assign", ("mget", "m", str_("c")), int_(6)),
            ("assign", var("x"), ("bin", "*", var("x"), int_(2))),
            ("print", var("a")),
            ("print", var("m")),
            ("print", var("x")),
            ("print", ("array", [])),
            ("print", ("map", [])),
            ("if", var("t"), [("print", str_("then"))], None),
            ("if", var("f"), [("print", str_("skipped"))], None),
            ("if", var("t"), [("print", str_("yes"))], [("print", str_("no"))]),
            ("if", var("f"), [("print", str_("yes"))], [("print", str_("no"))]),
            ("for", "i", 0, 3, False, [("print", var("i"))]),
            ("for", "j", 1, 3, True, [("print", ("bin", "*", var("j"), var("j")))]),
            ("for", "k", 2, 2, False, [("print", str_("never"))]),
            ("for", "l", 2, 2, True, [("print", str_("once"))]),
        ]

        # Bitwise operators on ints and floats, including a wrapping shift and a saturating float.
        for op in ["&", "|", "^"]:
            program += [binary(op, int_(a), int_(b)) for a, b in [(5, 3), (-5, 3), (5, -3)]]
            program += [binary(op, float_("5.7"), int_(3)), binary(op, int_(-5), float_("-2.5"))]
            program += [binary(op, float_("1e20"), int_(1)), binary(op, int_(1), ("bin", "/", int_(1), int_(0)))]
        for op in ["<<", ">>"]:
            program += [binary(op, int_(a), int_(c)) for a, c in [(1, 0), (1, 62), (-8, 1), (3, 63)]]
            program += [binary(op, float_("2.9"), float_("1.9")), binary(op, int_(-1), int_(63))]
        program += [binary("<<", int_(prelude.I64_MAX), int_(1)), binary("<<", int_(3), int_(62))]
        program += [("print", ("bnot", x)) for x in (int_(5), int_(0), float_("2.5"), float_("-0.5"))]

        # ** with float operands and negative int exponents.
        pows = [(2, -2), (-2, -3), (0, -1), (1, -5), (-1, -4)]
        program += [binary("**", int_(b), int_(e)) for b, e in pows]
        program += [binary("**", float_(b), int_(e)) for b, e in [("2.5", 2), ("0.5", -2), ("0.0", -1), ("1e20", 2)]]
        program += [binary("**", int_(b), float_(e)) for b, e in [(2, "0.5"), (-8, "0.5"), (4, "-1.5"), (0, "0.0")]]
        program += [binary("**", int_(2), int_(62)), binary("/", int_(prelude.I64_MAX), int_(2))]

        # Compound assignment on variables, array elements and map entries.
        program += [
            ("decl", "var", "n", int_(5)),
            ("decl", "var", "s", str_("ab")),
            ("decl", "var", "r", float_("1.5")),
            ("decl", "val", "fs", ("array", [float_("1.5"), int_(2), float_("2.0")])),
            ("decl", "val", "ss", ("array", [str_("p"), str_("日本")])),
            ("decl", "val", "nm", ("map", [(int_(1), str_("one")), (float_("2.5"), str_("two")), (float_("1.0"), str_("uno"))])),
        ]
        for op, value in [("+", int_(2)), ("-", int_(10)), ("*", int_(3)), ("%", int_(4))]:
            program += [("update", op, var("n"), value), ("print", var("n"))]
            program += [("update", op, var("r"), value), ("print", var("r"))]
            program += [("update", op, ("idx", var("fs"), int_(1)), float_("2.5")), ("print", var("fs"))]
        program += [
            ("update", "+", var("s"), str_("日")),
            ("update", "+", ("idx", var("ss"), int_(-1)), str_("語")),
            ("print", var("s")),
            ("print", var("ss")),
            ("print", ("array", [float_("1.5"), int_(2), float_("2.0"), str_("s")])),
            ("print", var("nm")),
            ("print", ("mget", "nm", int_(1))),
            ("print", ("mget", "nm", float_("2.5"))),
            ("print", ("mget", "nm", float_("1.0"))),
            ("do", ("mrem", "nm", int_(1))),
            ("print", var("nm")),
            ("assign", ("mget", "nm", float_("1.0")), str_("again")),
            ("print", var("nm")),
            ("print", ("mrem", "nm", int_(7))),
            ("print", ("mrem", "nm", float_("2.5"))),
            ("print", var("nm")),
            ("decl", "val", "mi", ("map", [(str_("a"), int_(1))])),
            ("update", "+", ("mget", "mi", str_("a")), int_(4)),
            ("update", "-", ("mget", "mi", str_("a")), float_("0.5")),
            ("print", var("mi")),
            ("print", ("idx", var("a"), ("bin", "%", ("bin", "+", var("n"), int_(1)), int_(3)))),
            ("print", ("cmp", "==", var("a"), ("array", [int_(1), int_(9), int_(8)]))),
            ("print", ("cmp", "==", var("fs"), ("array", [float_("1.0")]))),
            ("print", ("cmp", "!=", ("array", [int_(1), float_("2.0")]), ("array", [float_("1.0"), int_(2)]))),
            ("print", ("cmp", "==", ("array", [("bin", "/", int_(0), int_(0))]), ("array", [("bin", "/", int_(0), int_(0))]))),
        ]

        # Strings: size, substring, slices, single characters, ordering and a non-ASCII word.
        for word in ["hello", "naïve", "日本語", ""]:
            program.append(("print", ("size", str_(word))))
        for a, b in [(1, 3), (3, 1), (-2, 5), (-9, 2), (5, 5), (1, -1), (0, 9)]:
            program.append(("print", ("substring", str_("héllo"), int_(a), int_(b))))
        slices = [(1, 3), (None, 2), (2, None), (None, None), (-3, None), (None, -1), (-3, -1), (3, 1), (1, 9), (-9, 2)]
        for inclusive in (False, True):
            for a, b in slices:
                if b is None and inclusive:
                    continue
                bounds = [None if v is None else int_(v) for v in (a, b)]
                program.append(("print", ("slice", str_("日本語abc"), *bounds, inclusive)))
        program += [("print", ("idx", str_("日本語"), int_(i))) for i in (0, 2, -1, -3)]
        for op in ["<", "<=", ">", ">=", "==", "!="]:
            program += [("print", ("cmp", op, str_(l), str_(r))) for l, r in [("a", "b"), ("ab", "a"), ("é", "z"), ("", ""), ("B", "a")]]

        # std/math.
        for a, b in [(7, 2), (-7, 2), (7, -2), (-7, -2), (0, 5), (prelude.I64_MAX, 2)]:
            program.append(("print", ("math", "div", int_(a), int_(b))))
        for a, b in [(7, 3), (-7, 3), (7, -3), (-7, -3), (0, -5)]:
            program.append(("print", ("math", "mod", int_(a), int_(b))))
        for a, b in [("7.5", 2), ("-7.5", 2), ("7.5", -2), ("-0.0", 3), ("-6.0", 3), ("1e20", 3), (2, "2.5")]:
            program.append(("print", ("math", "mod", *[float_(v) if isinstance(v, str) else int_(v) for v in (a, b)])))

        # Only nil and false are falsy.
        for cond in [int_(0), float_("0.0"), str_(""), int_(5), ("bin", "/", int_(0), int_(0))]:
            program.append(("if", cond, [("print", str_("truthy"))], [("print", str_("falsy"))]))
        program.append(("if", ("mrem", "nm", int_(7)), [("print", str_("truthy"))], [("print", str_("falsy"))]))

        neon, python = run_pair(program)
        self.assertEqual(neon.returncode, 0, neon.stderr)
        self.assertEqual(python.returncode, 0, python.stderr)
        self.assertEqual(len(neon.stdout.splitlines()), 261)
        self.assertEqual(python.stdout, neon.stdout)

    @needs_neon
    def test_runtime_errors_agree(self):
        top = ("int", prelude.I64_MAX)
        low = ("bin", "-", ("int", -prelude.I64_MAX), ("int", 1))
        arr = ("decl", "val", "a", ("array", [("int", 1)]))
        failing = [
            ("neg", ("neg", low)),
            ("add", ("bin", "+", top, ("int", 1))),
            ("mod", ("bin", "%", ("int", 5), ("int", 0))),
            ("read", ("idx", ("var", "a"), ("int", 1))),
        ]
        for name, expr in failing:
            with self.subTest(name):
                neon, python = run_pair([arr, ("print", ("int", 1)), ("print", expr), ("print", ("int", 2))])
                self.assertEqual(neon.returncode, 70)
                self.assertEqual(python.returncode, 70)
                self.assertEqual(python.stdout, neon.stdout)
                self.assertEqual(python.stderr.splitlines()[0], error_message(neon))
        neon, python = run_pair([arr, ("print", ("int", 1)), ("assign", ("idx", ("var", "a"), ("int", -2)), ("int", 1)), ("print", ("int", 2))])
        self.assertEqual(neon.returncode, 70)
        self.assertEqual(python.returncode, 70)
        self.assertEqual(python.stdout, neon.stdout)
        self.assertEqual(python.stderr.splitlines()[0], error_message(neon))

    @needs_neon
    def test_generated_programs_agree(self):
        seeds = range(150)
        failures = 0
        for seed in seeds:
            with self.subTest(seed=seed):
                neon, python = run_pair(difftest.generate(seed))
                self.assertEqual(python.stdout, neon.stdout)
                self.assertEqual(python.returncode, neon.returncode)
                if neon.returncode:
                    failures += 1
                    self.assertEqual(python.stderr.splitlines()[0], error_message(neon))
        self.assertGreater(failures, 0)
        self.assertLess(failures, len(seeds) / 3)

    def test_bool_expressions_read_bool_variables(self):
        def nodes(e):
            yield e
            for part in e[1:]:
                if isinstance(part, tuple):
                    yield from nodes(part)

        generator = difftest.Generator(7)
        generator.scope.append(difftest.Entry("flag", "bool", False, 0))
        exprs = [generator.expr("bool", difftest.MAX_DEPTH) for _ in range(50)]
        self.assertTrue(any(n == ("var", "flag") for e in exprs for n in nodes(e)))

    def run_main(self, *argv):
        out = io.StringIO()
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(difftest, "FAILURES_DIR", tmp):
            with contextlib.redirect_stdout(out):
                status = difftest.main(list(argv))
            saved = {d: sorted(os.listdir(os.path.join(tmp, d))) for d in os.listdir(tmp)}
            contents = {}
            for d in saved:
                for name in saved[d]:
                    with open(os.path.join(tmp, d, name)) as f:
                        contents[d, name] = f.read()
        return status, out.getvalue(), saved, contents

    @needs_neon
    def test_reports_mismatch_and_saves_programs(self):
        real = difftest.render_python

        def extra(program):
            return real(program).replace("\ntry:\n", "\nprint('extra')\ntry:\n", 1)

        with mock.patch.object(difftest, "render_python", extra):
            status, out, saved, contents = self.run_main("--seed", "40", "--count", "2")
        self.assertEqual(status, 1)
        self.assertIn("MISMATCH seed 40,", out)
        self.assertIn("MISMATCH seed 41,", out)
        self.assertIn("0/2 matched", out)
        self.assertEqual(sorted(saved), ["40", "41"])
        for seed in ("40", "41"):
            self.assertEqual(saved[seed], ["program.n", "program.py", "result.txt"])
            program = difftest.generate(int(seed))
            self.assertEqual(contents[seed, "program.n"], difftest.render_neon(program))
            self.assertEqual(contents[seed, "program.py"], extra(program))
            self.assertIn(f"seed: {seed}", contents[seed, "result.txt"])
            for section in contents[seed, "result.txt"].split("== ")[1:]:
                self.assertRegex(section, r"\nstatus: (0|70)\nerror: .*\nstdout:\n")
            self.assertIn("== python ==", contents[seed, "result.txt"].split("== neon ==")[1])
            self.assertIn("extra\n", contents[seed, "result.txt"].split("== python ==")[1])
            self.assertNotIn("extra", contents[seed, "result.txt"].split("== python ==")[0])

    def check_mismatch(self, neon_source, python_source, neon_report, python_report):
        with mock.patch.object(difftest, "render_neon", lambda program: neon_source):
            with mock.patch.object(difftest, "render_python", lambda program: python_source):
                with mock.patch.object(difftest, "TIMEOUT_SECONDS", 1):
                    status, out, saved, contents = self.run_main("--seed", "5", "--count", "1")
        self.assertEqual(status, 1)
        self.assertIn("MISMATCH seed 5,", out)
        self.assertIn("0/1 matched", out)
        self.assertEqual(saved, {"5": ["program.n", "program.py", "result.txt"]})
        self.assertEqual(contents["5", "program.n"], neon_source)
        self.assertEqual(contents["5", "program.py"], python_source)
        report = contents["5", "result.txt"]
        self.assertIn(f"== neon ==\n{neon_report}", report)
        self.assertIn(f"== python ==\n{python_report}", report)

    @needs_neon
    def test_mismatch_on_error_message(self):
        python = "import sys\nsys.stderr.write('boom\\n')\nsys.exit(70)\n"
        self.check_mismatch(
            "print(5 % 0)\n", python, "status: 70\nerror: modulo by zero\nstdout:\n", "status: 70\nerror: boom\nstdout:\n"
        )

    @needs_neon
    def test_mismatch_on_exit_status(self):
        python = "import sys\nsys.stderr.write('modulo by zero\\n')\nsys.exit(1)\n"
        self.check_mismatch(
            "print(5 % 0)\n",
            python,
            "status: 70\nerror: modulo by zero\nstdout:\n",
            "status: 1\nerror: modulo by zero\nstdout:\n",
        )

    @needs_neon
    def test_mismatch_on_neon_compile_error(self):
        self.check_mismatch(
            "print(\n",
            "pass\n",
            "status: 65\nerror: error[E0006]: expect expression\nstdout:\n",
            "status: 0\nerror: \nstdout:\n",
        )

    @needs_neon
    def test_mismatch_on_python_traceback(self):
        self.check_mismatch(
            "print(1)\n",
            "print(1)\nraise ValueError('x')\n",
            "status: 0\nerror: \nstdout:\n1\n",
            "status: 1\nerror: Traceback (most recent call last):\nstdout:\n1\n",
        )

    @needs_neon
    def test_timeout_on_both_sides_is_mismatch(self):
        report = "status: None\nerror: timed out after 1s\nstdout:\n"
        self.check_mismatch("while true {\n}\n", "while True:\n    pass\n", report, report)

    @needs_neon
    def test_exits_zero_when_all_match(self):
        status, out, saved, _ = self.run_main("--seed", "1", "--count", "5")
        self.assertEqual(status, 0, out)
        self.assertIn("5/5 matched", out)
        self.assertEqual(saved, {})


if __name__ == "__main__":
    unittest.main()
