"""Frozen native same-snapshot lease test (not an active controller test)."""
import contextlib
import io
from pathlib import Path
import unittest

from gt3_moving_return_coast_shadow import compare


class CoastOwnerTest(unittest.TestCase):
    def test_native_return_and_pulse_denied_before_and_after_endpoint(self):
        recorded = Path(__file__).parent / 'fixtures' / 'gt3_coast_owner_42.txt'
        captured = io.StringIO()
        with contextlib.redirect_stdout(captured):
            compare(recorded)
        pending, complete, later = captured.getvalue().splitlines()
        self.assertIn("'path_in_motion', 'path_in_motion'", pending)
        for line in (complete, later):
            self.assertIn("'false', 'traffic', 'traffic'", line)
            self.assertTrue(line.endswith('True'))
        self.assertIn('(2.955, 2.955, 11.427, 24.377, 7.743) (6.35, 11)', later)
