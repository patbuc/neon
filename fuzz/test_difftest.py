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
        neon, python = run_pair(program)
        self.assertEqual(neon.returncode, 0, neon.stderr)
        self.assertEqual(python.returncode, 0, python.stderr)
        self.assertEqual(len(neon.stdout.splitlines()), 91)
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
