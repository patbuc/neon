import functools
import importlib.util
import os
import subprocess
import tempfile
import unittest

FUZZ_DIR = os.path.dirname(os.path.abspath(__file__))
NEON_BIN = os.path.join(os.path.dirname(FUZZ_DIR), "target", "release", "neon")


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
        if not os.path.exists(NEON_BIN):
            self.fail(f"{NEON_BIN} missing; run cargo build --release")
        test(self)

    return wrapper


def run_neon(source, *flags):
    with tempfile.NamedTemporaryFile("w", suffix=".n", delete=False) as f:
        f.write(source)
    try:
        return subprocess.run([NEON_BIN, *flags, f.name], capture_output=True, text=True)
    finally:
        os.unlink(f.name)


def error_message(result):
    return result.stderr.splitlines()[0].split("] ", 1)[1]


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
            ("1 / 0", float("inf")),
            ("-1 / 0", float("-inf")),
            ("0 / 0", float("nan")),
            ("true", True),
            ("false", False),
            ("nil", None),
            ("[]", []),
            ('[1, 2.0, "s", nil, true]', [1, 2.0, "s", None, True]),
            ("[[1, 2.0], [3]]", [[1, 2.0], [3]]),
            ('{"a": "b", "c": 1.0}', {"a": "b", "c": 1.0}),
            ("{1.0: 2, 1: 3}", {1.0: 2, 1: 3}),
            ("{}", {}),
            ("#{1}", {1}),
            ("#{}", set()),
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
    def test_generated_programs_compile(self):
        for seed in range(50):
            with self.subTest(seed=seed):
                source = difftest.render_neon(difftest.generate(seed))
                result = run_neon(source, "--check")
                self.assertEqual(result.returncode, 0, f"{result.stderr}\n{source}")

    def test_generated_python_runs(self):
        for seed in range(50):
            with self.subTest(seed=seed):
                result = subprocess.run(
                    ["python3", "-I", "-c", difftest.render_python(difftest.generate(seed))],
                    capture_output=True,
                    text=True,
                )
                self.assertIn(result.returncode, (0, 70), result.stderr)
                if result.returncode == 70:
                    self.assertEqual(len(result.stderr.splitlines()), 1)


if __name__ == "__main__":
    unittest.main()
