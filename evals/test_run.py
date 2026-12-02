import contextlib
import functools
import importlib.util
import io
import json
import os
import subprocess
import tempfile
import unittest
from unittest import mock

EVALS_DIR = os.path.dirname(os.path.abspath(__file__))


def load_run():
    spec = importlib.util.spec_from_file_location(
        "eval_run", os.path.join(EVALS_DIR, "run.py")
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


run = load_run()
REAL_NEON = run.NEON_BIN
REAL_CLAUDE_VERSION = run.claude_version


def needs_neon(test):
    @functools.wraps(test)
    def wrapper(self):
        if not os.path.exists(REAL_NEON):
            self.fail(f"{REAL_NEON} missing; run cargo build --release")
        test(self)

    return wrapper


OK = 'print("hi")\n'
COMPILE_ERROR = "print(x)\nprint(y)\n"
RUNTIME_ERROR = "var a = [1]\nprint(a[5])\n"
SLOW = "while true {\n}\n"


class EvalTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tasks_dir = os.path.join(tmp.name, "tasks")
        self.results_dir = os.path.join(tmp.name, "results")
        self.skill = os.path.join(tmp.name, "SKILL.md")
        with open(self.skill, "w") as f:
            f.write("skill text v1")
        for attr, value in [
            ("TASKS_DIR", self.tasks_dir),
            ("RESULTS_DIR", self.results_dir),
            ("SKILL_PATH", self.skill),
            ("NEON_BIN", REAL_NEON),
        ]:
            patcher = mock.patch.object(run, attr, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        patcher = mock.patch.object(run, "claude_version", return_value="9.9.9")
        patcher.start()
        self.addCleanup(patcher.stop)

    def add_task(self, name, expected="hi\n"):
        path = os.path.join(self.tasks_dir, name)
        os.makedirs(path)
        with open(os.path.join(path, "prompt.md"), "w") as f:
            f.write(f"prompt for {name}")
        with open(os.path.join(path, "expected.txt"), "w") as f:
            f.write(expected)

    def main(self, argv, replies=OK):
        if isinstance(replies, str):
            side_effect = lambda *a: replies
        else:
            side_effect = lambda task, *a: replies[task]
        out = io.StringIO()
        code = 0
        with mock.patch.object(run, "ask_claude", side_effect=side_effect):
            with contextlib.redirect_stdout(out):
                try:
                    run.main(argv)
                except SystemExit as e:
                    code = e.code
        return out.getvalue(), code

    def report(self):
        with open(os.path.join(self.results_dir, "results.json")) as f:
            return json.load(f)

    def results(self):
        return self.report()["tasks"]

    @needs_neon
    def test_pass(self):
        self.add_task("a")
        out, code = self.main([])
        self.assertEqual(code, 0)
        self.assertEqual(self.results()[0]["result"], "pass")
        self.assertIn("| a | pass |", out)

    @needs_neon
    def test_compile_error_codes(self):
        self.add_task("a")
        self.main([], COMPILE_ERROR)
        self.assertEqual(
            self.results()[0],
            {"task": "a", "result": "compile error", "detail": "E0013, E0013"},
        )

    @needs_neon
    def test_runtime_error_message(self):
        self.add_task("a")
        self.main([], RUNTIME_ERROR)
        entry = self.results()[0]
        self.assertEqual(entry["result"], "runtime error")
        self.assertTrue(entry["detail"].startswith("Array index out of bounds"))

    @needs_neon
    def test_wrong_output(self):
        self.add_task("a", expected="bye\n")
        self.main([])
        entry = self.results()[0]
        self.assertEqual(entry["result"], "wrong output")
        self.assertEqual(entry["detail"], "line 1: expected 'bye', got 'hi'")

    @needs_neon
    def test_wrong_output_first_differing_line(self):
        self.add_task("a", expected="a\nb\nc\n")
        self.main([], 'print("a")\nprint("x")\nprint("c")\n')
        self.assertEqual(
            self.results()[0]["detail"], "line 2: expected 'b', got 'x'"
        )

    @needs_neon
    def test_wrong_output_missing_lines(self):
        self.add_task("a", expected="a\nb\n")
        self.main([], 'print("a")\n')
        self.assertEqual(
            self.results()[0]["detail"], "line 2: expected 'b', got '<missing>'"
        )
        self.add_task("c", expected="a\n")
        self.main(["c"], 'print("a")\nprint("z")\n')
        self.assertEqual(
            self.results()[0]["detail"], "line 2: expected '<missing>', got 'z'"
        )

    @needs_neon
    def test_trailing_whitespace_ignored(self):
        self.add_task("a", expected="hi\n\n\n")
        self.main([])
        self.assertEqual(self.results()[0]["result"], "pass")

    @needs_neon
    def test_timeout(self):
        self.add_task("a")
        with mock.patch.object(run, "TIMEOUT_SECONDS", 1):
            self.main([], SLOW)
        self.assertEqual(self.results()[0]["result"], "timeout")

    def test_timeout_limit_is_10_seconds(self):
        self.add_task("a")
        timeouts = []

        def fake_run(cmd, **kwargs):
            timeouts.append(kwargs.get("timeout"))
            return subprocess.CompletedProcess(cmd, 0, stdout="hi\n", stderr="")

        with mock.patch.object(run.subprocess, "run", side_effect=fake_run):
            self.main([])
        self.assertIn(10, timeouts)

    @needs_neon
    def test_fence_unwrapped(self):
        self.add_task("a")
        self.main([], f"\n ```neon\n{OK}```\n\n")
        self.assertEqual(self.results()[0]["result"], "pass")
        with open(os.path.join(self.results_dir, "a.n")) as f:
            self.assertEqual(f.read().strip(), OK.strip())

    def test_unwrap_fence_plain_reply(self):
        self.assertEqual(run.unwrap_fence(OK), OK)
        self.assertEqual(run.unwrap_fence("```\nx\n```"), "x")

    def test_unexpected_exit_code(self):
        self.add_task("a")
        done = subprocess.CompletedProcess([], 3, stdout="", stderr="boom\n")
        with mock.patch.object(run.subprocess, "run", return_value=done):
            self.main([])
        self.assertEqual(self.results()[0]["result"], "exit 3")

    def test_claude_command_sends_skill_text(self):
        self.add_task("a")
        calls = []

        def fake_run(cmd, **kwargs):
            calls.append((cmd, kwargs))
            return subprocess.CompletedProcess(cmd, 0, stdout=OK, stderr="")

        with mock.patch.object(run.subprocess, "run", side_effect=fake_run):
            with contextlib.redirect_stdout(io.StringIO()):
                run.main(["--model", "opus"])
        cmd, kwargs = calls[0]
        self.assertEqual(cmd[:2], ["claude", "-p"])
        self.assertEqual(cmd[cmd.index("--tools") + 1], "")
        self.assertEqual(cmd[cmd.index("--system-prompt") + 1], "skill text v1")
        self.assertEqual(cmd[cmd.index("--model") + 1], "opus")
        self.assertEqual(kwargs["input"], "prompt for a")

    def test_claude_isolated(self):
        self.add_task("a")
        calls = []

        def fake_run(cmd, **kwargs):
            calls.append((cmd, kwargs))
            return subprocess.CompletedProcess(cmd, 0, stdout=OK, stderr="")

        with mock.patch.object(run.subprocess, "run", side_effect=fake_run):
            with contextlib.redirect_stdout(io.StringIO()):
                run.main([])
        cmd, kwargs = calls[0]
        self.assertIn("--safe-mode", cmd)
        cwd = os.path.realpath(kwargs["cwd"])
        self.assertNotEqual(os.path.commonpath([cwd, run.REPO_ROOT]), run.REPO_ROOT)

    def test_no_model_flag_by_default(self):
        self.assertNotIn("--model", run.claude_command("s", None))

    @needs_neon
    def test_model_and_version_recorded(self):
        self.add_task("a")
        self.main(["--model", "opus"])
        report = self.report()
        self.assertEqual(report["model"], "opus")
        self.assertEqual(report["claude_version"], "9.9.9")

    @needs_neon
    def test_model_defaults_to_default(self):
        self.add_task("a")
        self.main([])
        self.assertEqual(self.report()["model"], "default")

    def test_claude_version_reads_cli(self):
        done = subprocess.CompletedProcess([], 0, stdout="2.1.0 (Claude Code)\n", stderr="")
        with mock.patch.object(run.subprocess, "run", return_value=done) as m:
            self.assertEqual(REAL_CLAUDE_VERSION(), "2.1.0 (Claude Code)")
        self.assertEqual(m.call_args.args[0], ["claude", "--version"])

    def test_claude_version_failure_fails_loudly(self):
        failed = subprocess.CompletedProcess([], 1, stdout="", stderr="broken")
        err = io.StringIO()
        with mock.patch.object(run.subprocess, "run", return_value=failed):
            with contextlib.redirect_stderr(err):
                with self.assertRaises(SystemExit) as cm:
                    REAL_CLAUDE_VERSION()
        self.assertEqual(cm.exception.code, 1)
        self.assertIn("claude --version", err.getvalue())

    @needs_neon
    def test_name_filter(self):
        self.add_task("a")
        self.add_task("b")
        out, _ = self.main(["b"])
        self.assertEqual([r["task"] for r in self.results()], ["b"])
        self.assertEqual(out.splitlines()[-1], "1/1 passed")

    def test_unknown_name(self):
        self.add_task("a")
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            _, code = self.main(["nope"])
        self.assertEqual(code, 1)
        self.assertIn("nope", err.getvalue())

    @needs_neon
    def test_last_line_counts_passes(self):
        self.add_task("a")
        self.add_task("b", expected="bye\n")
        out, code = self.main([])
        self.assertEqual(out.splitlines()[-1], "1/2 passed")
        self.assertEqual(code, 0)

    @needs_neon
    def test_failures_only_still_exit_0(self):
        self.add_task("a", expected="bye\n")
        out, code = self.main([])
        self.assertEqual(code, 0)
        self.assertEqual(out.splitlines()[-1], "0/1 passed")

    @needs_neon
    def test_program_runs_in_results_dir(self):
        self.add_task("a", expected="")
        cwd = tempfile.TemporaryDirectory()
        self.addCleanup(cwd.cleanup)
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(cwd.name)
        self.main([], 'use "std/file"\nfile.open("stray.txt").write("x")\n')
        self.assertTrue(os.path.exists(os.path.join(self.results_dir, "stray.txt")))

    @needs_neon
    def test_stale_results_cleared(self):
        self.add_task("a")
        self.add_task("b")
        self.main([])
        self.main(["b"])
        self.assertFalse(os.path.exists(os.path.join(self.results_dir, "a.n")))
        self.assertTrue(os.path.exists(os.path.join(self.results_dir, "b.n")))

    def test_clear_failure_aborts(self):
        self.add_task("a")
        os.makedirs(self.results_dir)
        with mock.patch.object(run.shutil, "rmtree", side_effect=PermissionError):
            with mock.patch.object(run, "ask_claude") as ask:
                with self.assertRaises(PermissionError):
                    run.main([])
        ask.assert_not_called()

    @needs_neon
    def test_files_written(self):
        self.add_task("a")
        self.main([])
        self.assertTrue(os.path.exists(os.path.join(self.results_dir, "a.n")))
        self.assertTrue(os.path.exists(os.path.join(self.results_dir, "results.json")))

    def test_claude_failure_names_task(self):
        self.add_task("taskname")
        failed = subprocess.CompletedProcess([], 1, stdout="", stderr="no auth")
        err = io.StringIO()
        with mock.patch.object(run.subprocess, "run", return_value=failed):
            with contextlib.redirect_stderr(err):
                with self.assertRaises(SystemExit) as cm:
                    run.main([])
        self.assertEqual(cm.exception.code, 1)
        self.assertIn("taskname", err.getvalue())

    def test_claude_failure_shows_stdout(self):
        self.add_task("taskname")
        failed = subprocess.CompletedProcess([], 1, stdout="Not logged in", stderr="")
        err = io.StringIO()
        with mock.patch.object(run.subprocess, "run", return_value=failed):
            with contextlib.redirect_stderr(err):
                with self.assertRaises(SystemExit):
                    run.main([])
        self.assertIn("Not logged in", err.getvalue())

    def test_claude_oserror_names_task(self):
        self.add_task("taskname")
        err = io.StringIO()
        with mock.patch.object(run.subprocess, "run", side_effect=OSError("nope")):
            with contextlib.redirect_stderr(err):
                with self.assertRaises(SystemExit) as cm:
                    run.main([])
        self.assertEqual(cm.exception.code, 1)
        self.assertIn("taskname", err.getvalue())

    def test_missing_neon_says_build(self):
        self.add_task("a")
        err = io.StringIO()
        with mock.patch.object(run, "NEON_BIN", "/nonexistent/neon"):
            with mock.patch.object(run, "ask_claude") as ask:
                with contextlib.redirect_stderr(err):
                    with self.assertRaises(SystemExit) as cm:
                        run.main([])
        self.assertEqual(cm.exception.code, 1)
        self.assertIn("cargo build --release", err.getvalue())
        ask.assert_not_called()


class RealTasksTest(unittest.TestCase):
    def test_task_files(self):
        names = sorted(os.listdir(run.TASKS_DIR))
        self.assertGreaterEqual(len(names), 20)
        for name in names:
            task_dir = os.path.join(run.TASKS_DIR, name)
            self.assertEqual(
                sorted(os.listdir(task_dir)),
                ["expected.txt", "prompt.md", "reference.n"],
                name,
            )
            for file in ("expected.txt", "prompt.md", "reference.n"):
                self.assertGreater(
                    os.path.getsize(os.path.join(task_dir, file)), 0, f"{name}/{file}"
                )

    @needs_neon
    def test_references_produce_expected(self):
        for name in sorted(os.listdir(run.TASKS_DIR)):
            task_dir = os.path.join(run.TASKS_DIR, name)
            result = subprocess.run(
                [REAL_NEON, os.path.join(task_dir, "reference.n")],
                capture_output=True,
                text=True,
                timeout=run.TIMEOUT_SECONDS,
            )
            self.assertEqual(result.returncode, 0, f"{name}: {result.stderr}")
            with open(os.path.join(task_dir, "expected.txt")) as f:
                expected = f.read()
            self.assertEqual(result.stdout.rstrip(), expected.rstrip(), name)

    def test_runner_does_not_send_reference(self):
        task = os.path.join(run.TASKS_DIR, "fizzbuzz")
        sent = []
        with mock.patch.object(
            run, "ask_claude", side_effect=lambda t, s, p, m: sent.append(p) or "x"
        ):
            with mock.patch.object(run, "classify", return_value=("pass", "")):
                with tempfile.TemporaryDirectory() as results:
                    with mock.patch.object(run, "RESULTS_DIR", results):
                        run.run_task("fizzbuzz", "sys", None)
        with open(os.path.join(task, "reference.n")) as f:
            self.assertNotIn(f.read().strip(), sent[0])


if __name__ == "__main__":
    unittest.main()
