"""Unit tests of the known-failure handling in tools/test-fast.py (CI, KJ 2026-12-26)."""
import importlib.util
import os
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("test_fast", os.path.join(HERE, "test-fast.py"))
tf = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(tf)


def run_out(**tests):
    lines = ["running %d tests" % len(tests)]
    lines += ["test %s ... %s" % (n, st) for n, st in tests.items()]
    p = sum(st == "ok" for st in tests.values())
    f = sum(st == "FAILED" for st in tests.values())
    i = sum(st == "ignored" for st in tests.values())
    word = "FAILED" if f else "ok"
    lines.append("test result: %s. %d passed; %d failed; %d ignored; 0 measured; "
                 "0 filtered out; finished in 1.00s" % (word, p, f, i))
    return "\n".join(lines)


class Classify(unittest.TestCase):
    def test_only_listed_failure_is_excused(self):
        out = run_out(a="ok", b="FAILED")
        bad, notes = tf.classify(101, out, {"b"})
        self.assertFalse(bad)
        self.assertIn("still failing", notes[0])

    def test_unlisted_failure_beside_listed_is_bad(self):
        out = run_out(a="FAILED", b="FAILED")
        self.assertTrue(tf.classify(101, out, {"b"})[0])

    def test_listed_test_that_passes_is_bad(self):
        out = run_out(a="ok", b="ok")
        bad, notes = tf.classify(0, out, {"b"})
        self.assertTrue(bad)
        self.assertIn("PASSES", notes[0])

    def test_missing_listed_test_is_bad(self):
        self.assertTrue(tf.classify(0, run_out(a="ok"), {"gone"})[0])

    def test_crash_or_timeout_is_bad(self):
        out = run_out(a="ok", b="FAILED")
        self.assertTrue(tf.classify(124, out, {"b"})[0])
        self.assertTrue(tf.classify(-11, out, {"b"})[0])

    def test_ignored_listed_test_is_not_bad(self):
        self.assertFalse(tf.classify(0, run_out(b="ignored"), {"b"})[0])

    def test_real_ci_shape(self):
        out = ("running 2 tests\n"
               "test a_formula_overlap_can_continue_beside_the_next_car ... ok\n"
               "test paired_handover_keeps_a_real_shoulder_open ... FAILED\n\nfailures:\n\n"
               "---- paired_handover_keeps_a_real_shoulder_open stdout ----\n\n"
               "thread 'paired_handover_keeps_a_real_shoulder_open' panicked\n\n"
               "failures:\n    paired_handover_keeps_a_real_shoulder_open\n\n"
               "test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; "
               "0 filtered out; finished in 31.01s\n")
        self.assertFalse(tf.classify(101, out, {"paired_handover_keeps_a_real_shoulder_open"})[0])


class Load(unittest.TestCase):
    def test_repo_list_parses(self):
        known = tf.load_known_failures(os.path.join(HERE, "known-failing-tests.txt"))
        self.assertEqual(known["launch_shoulder/test"],
                         {"paired_handover_keeps_a_real_shoulder_open"})
        self.assertEqual(known["formula_runoff/test"],
                         {"formula_narrow_outward_wall_can_recover_when_clear"})

    def test_malformed_line_is_an_error(self):
        with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
            f.write("only_one_word\n")
        try:
            with self.assertRaises(ValueError):
                tf.load_known_failures(f.name)
        finally:
            os.unlink(f.name)


if __name__ == "__main__":
    unittest.main()
