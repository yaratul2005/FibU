"""Tests for the model-independent parts of forge_driver.py.

Run: python -m unittest tools/test_forge_driver.py
These need no GPU, no network and no FibU binary.
"""
import os
import tempfile
import unittest
from pathlib import Path

import forge_driver as fd

PROMPT = (
    "#include<assert.h>\n#include<bits/stdc++.h>\n"
    "// Return the number of bits set to 1 in x.\n"
    "int popcount32(uint32_t x) {\n"
)
TESTS = "}\nint main() { assert(popcount32(3u) == 2); return 0; }\n"


class ExtractBody(unittest.TestCase):
    def test_plain_body(self):
        self.assertEqual(fd.extract_body("    return 1;", PROMPT), "    return 1;\n")

    def test_fenced_full_function(self):
        reply = "Here you go:\n```cpp\nint popcount32(uint32_t x) {\n    int n = 0;\n    while (x) { x &= x - 1; ++n; }\n    return n;\n}\n```\nDone."
        body = fd.extract_body(reply, PROMPT)
        self.assertIn("while (x) { x &= x - 1; ++n; }", body)
        self.assertIn("return n;", body)
        self.assertNotIn("popcount32", body)
        self.assertEqual(body.count("{"), body.count("}"))

    def test_trailing_close_brace_is_cut(self):
        body = fd.extract_body("```cpp\n    return 7;\n}\n```", PROMPT)
        self.assertEqual(body, "    return 7;\n")

    def test_unterminated_fence(self):
        body = fd.extract_body("```cpp\n    return 2;\n", PROMPT)
        self.assertEqual(body, "    return 2;\n")

    def test_nested_braces_survive(self):
        body = fd.extract_body("    if (x) {\n        return 1;\n    }\n    return 0;\n", PROMPT)
        self.assertEqual(body.count("{"), 1)
        self.assertEqual(body.count("}"), 1)


class Tasks(unittest.TestCase):
    def test_function_name(self):
        self.assertEqual(fd.function_name(PROMPT), "popcount32")

    def test_write_task_layout_and_idempotence(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertTrue(fd.write_task(tmp, "HumanEval_0_x", PROMPT, TESTS, "src"))
            self.assertFalse(fd.write_task(tmp, "HumanEval_0_x", PROMPT, TESTS, "src"))
            task = Path(tmp) / "tasks" / "HumanEval_0_x"
            self.assertTrue((task / "prompt.cpp").read_text().rstrip().endswith("{"))
            self.assertTrue((task / "tests.cpp").read_text().startswith("}"))
            self.assertEqual((task / "source.txt").read_text().strip(), "src")

    def test_malformed_tasks_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertFalse(fd.write_task(tmp, "a", "int f();", TESTS, "s"))
            self.assertFalse(fd.write_task(tmp, "b", PROMPT, "int main(){}", "s"))

    def test_names_are_path_safe(self):
        self.assertEqual(fd.safe_name("../evil/name"), "_evil_name")
        self.assertFalse(fd.safe_name(".hidden").startswith("."))

    def test_unsolved_ignores_solved(self):
        with tempfile.TemporaryDirectory() as tmp:
            for n in ("a", "b"):
                fd.write_task(tmp, n, PROMPT, TESTS, "s")
            (Path(tmp) / "solved").mkdir()
            (Path(tmp) / "solved" / "a.cpp").write_text("x")
            self.assertEqual(fd.unsolved(tmp), ["b"])


class Candidates(unittest.TestCase):
    def test_numbering_and_feedback(self):
        with tempfile.TemporaryDirectory() as tmp:
            cdir = Path(tmp) / "c"
            self.assertEqual(fd.next_candidate_path(cdir).name, "001.cpp")
            (cdir / "001.cpp").write_text("x")
            (cdir / "001.cpp.log").write_text("FAIL run\nexit code 134\n")
            self.assertEqual(fd.next_candidate_path(cdir).name, "002.cpp")
            self.assertIn("exit code 134", fd.last_failure(cdir))
            (cdir / "002.cpp.log").write_text("PASS\n")
            self.assertIn("exit code 134", fd.last_failure(cdir))

    def test_prompt_includes_feedback(self):
        text = fd.build_prompt(PROMPT, "FAIL run\nAssertion failed")
        self.assertIn("Assertion failed", text)
        self.assertIn("popcount32", text)


class Secrets(unittest.TestCase):
    def test_secrets_are_removed_from_subprocess_env(self):
        os.environ["HF_TOKEN"] = "hf_dummy_value_for_test"
        try:
            env = fd.safe_env({"FIBU_FORGE": "x"})
        finally:
            del os.environ["HF_TOKEN"]
        self.assertNotIn("HF_TOKEN", env)
        self.assertEqual(env["FIBU_FORGE"], "x")


if __name__ == "__main__":
    unittest.main()
