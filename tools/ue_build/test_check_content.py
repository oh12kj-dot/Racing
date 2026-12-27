"""Tests of check_content.py: it finds a changed, a missing and an extra asset, and the list in the repository is whole."""
import contextlib
import importlib.util
import io
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("check_content", HERE / "check_content.py")
cc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cc)


class Content(unittest.TestCase):
    def test_repository_list(self):
        m = cc.load(cc.MANIFEST)
        self.assertEqual([p for p in m["files"] if cc.maker(p, m["made_by"]) == ""], [], "assets the list says nothing about")
        for script in filter(None, (s for _, s in m["made_by"])):
            self.assertTrue((HERE.parents[1] / script).is_file(), script)

    def test_round_trip(self):
        with tempfile.TemporaryDirectory() as t:
            root, lst = Path(t) / "Content", Path(t) / "list.json"
            (root / "A").mkdir(parents=True)
            for n in ("one", "two", "three"):
                (root / "A" / f"{n}.uasset").write_bytes(n.encode())
            cc.save(lst, {"about": "x", "made_by": [["A/*", "s.py"]], "files": {"none": [1, "0" * 64]}})

            def run(*a):
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    return cc.main(["--content", str(root), "--manifest", str(lst), *a]), out.getvalue()
            self.assertEqual(run("--write")[0], 0)
            self.assertEqual(run()[0], 0)
            (root / "A/one.uasset").write_bytes(b"onE")  # same size, other bytes
            (root / "A/two.uasset").unlink()
            (root / "A/four.uasset").write_bytes(b"4")
            code, text = run()
            self.assertEqual(code, 1)
            for line in ("changed  A/one.uasset  (s.py)", "missing  A/two.uasset", "extra    A/four.uasset", "3 files, 1 missing, 1 extra, 1 changed"):
                self.assertIn(line, text)

    def test_no_folder_or_list(self):
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(cc.main(["--content", str(HERE / "nothing")]), 2)
            self.assertEqual(cc.main(["--manifest", str(HERE / "nothing.json")]), 2)


if __name__ == "__main__":
    unittest.main()
