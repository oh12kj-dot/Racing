"""Tests of tools/check_ue_structure.py: a small made-up app is broken in one way at a time."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_ue_structure as S  # noqa: E402

MAP = dict(limits=dict(file=60, function=10, revert_days=60), generated=["Made*.inl"], qa_files=["RaceQa.cpp"], may_include_game_mode=[],
           parts=[dict(name="Clock", layer=1, file="RaceClock", writers=["Menu"]), dict(name="Desk", layer=2, file="RaceDesk", writers=[]),
                  dict(name="Side", layer=2, file="RaceSide", writers=[]), dict(name="Menu", layer=3, file="RaceMenu", writers=[]),
                  dict(name="Qa", layer=4, file="RaceQa", writers=[])])
TABLE = """// ---- Settings of the product
SIMAPP_VALUE(Speed, float, "SimAppSpeed=", Product, "1", "2026-12-01", "", "speed")
SIMAPP_SWITCH(bTest, "SimAppTest", Check, "2026-12-01", "", "a test")
"""
GM = '#include "RaceSpectatorGameMode.h"\n'


def body(name, lines):
    return f"void {name}()\n{{\n" + "\tWork();\n" * (lines - 3) + "}\n"


class StructureTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root, onexc=lambda f, p, e: (os.chmod(p, 0o666), f(p)))  # git writes read-only files
        self.src = self.root / "ue/Source/RaceSpectator"
        self.src.mkdir(parents=True)
        (self.root / "docs/optimize").mkdir(parents=True)
        (self.root / "docs/ue-structure.json").write_text(json.dumps(MAP), "utf-8")
        self.put("SimAppOptionTable.inl", TABLE)
        self.put("RaceSpectatorGameMode.h", '#include "RaceClock.h"\n#include "RaceDesk.h"\n')
        for p in MAP["parts"]:
            self.put(p["file"] + ".h", "#pragma once\nclass FPart {};\n")
            self.put(p["file"] + ".cpp", f'#include "{p["file"]}.h"\n' + GM + body("FPart::Go", 5))
        self.put("Big.cpp", body("Big", 30) + "// row\n" * 50)
        first = S.Check(self.root)
        first.update(first.run())

    def put(self, name, text):
        (self.src / name).write_text(text, "utf-8")

    def check(self, override=""):
        c = S.Check(self.root, override)
        c.now = c.run()
        return c

    def assertFails(self, rule, override=""):
        c = self.check(override)
        self.assertEqual(len(c.errors), 1, c.errors)
        self.assertIn(f"[{rule}]", c.errors[0][2])

    def test_clean(self):
        c = self.check()
        self.assertEqual((c.errors, c.warnings, c.lower), ([], [], []))

    def test_recorded_function_may_not_grow(self):
        self.put("Big.cpp", body("Big", 31) + "// row\n" * 49)
        self.assertFails("size")

    def test_recorded_file_may_not_grow(self):
        self.put("Big.cpp", body("Big", 30) + "// row\n" * 51)
        self.assertFails("size")

    def test_smaller_is_a_notice_and_update_only_lowers(self):
        self.put("Big.cpp", body("Big", 20) + "// row\n" * 50)
        c = self.check()
        self.assertEqual((c.errors, len(c.lower)), ([], 2))
        c.update(c.now)
        self.assertEqual(json.loads(c.base_file.read_text("utf-8"))["functions"], {"Big.cpp:Big": 20})
        self.put("Big.cpp", body("Big", 25) + "// row\n" * 40)
        c = self.check()
        c.update(c.now)
        self.assertEqual(json.loads(c.base_file.read_text("utf-8"))["functions"], {"Big.cpp:Big": 20})

    def test_new_big_file_and_function_only_warn(self):
        self.put("New.cpp", body("New", 70))
        c = self.check()
        self.assertEqual((c.errors, len(c.warnings)), ([], 2))

    def test_generated_files_are_left_out(self):
        self.put("MadeTable.inl", "1,\n" * 500)
        self.assertEqual(self.check().warnings, [])

    def test_command_line_outside_the_table(self):
        self.put("Other.cpp", "bool A() { return FParse::Param(Cmd(), TEXT(\"SimAppX\")); }\n")
        self.assertFails("command line")

    def test_command_line_in_a_comment_or_text_is_fine(self):
        self.put("Other.cpp", '// FParse::Param(\nconst char* A = "FCommandLine::Get()";\n')
        self.assertEqual(self.check().errors, [])

    def test_check_option_outside_the_qa_part(self):
        for read in ("if (FSimAppOptions::Get().bTest) {}", "const FSimAppOptions& O = FSimAppOptions::Get();\n if (O.bTest) {}"):
            self.put("Other.cpp", "void A()\n{\n " + read + "\n}\n")
            self.assertFails("check option")
        self.put("Other.cpp", "float A() { return FSimAppOptions::Get().Speed.Get(1); }\n")
        self.put("RaceQa.cpp", GM + "void B() { if (FSimAppOptions::Get().bTest) {} }\n")
        self.assertEqual(self.check().errors, [])

    def test_upward_use(self):
        self.put("RaceDesk.cpp", GM + "void FDesk::A() { Host.Menu.Open(); }\n")
        self.assertFails("parts")

    def test_same_layer_use(self):
        self.put("RaceDesk.cpp", GM + "void FDesk::A() { Host.Side.Open(); }\n")
        self.assertFails("parts")

    def test_writing_the_state_of_another_part(self):
        for change in ("Host.Clock.Now = 1;", "Host.Clock.Rows[2].T += 1;", "Host.Clock.Rows.Add(1);", "++Host.Clock.Count;"):
            self.put("RaceDesk.cpp", GM + "void FDesk::A() { " + change + " }\n")
            self.assertFails("parts")
        self.put("RaceDesk.cpp", GM + "void FDesk::A() { if (Host.Clock.Now == 1) { Host.Clock.Stop(); } }\n")
        self.put("RaceMenu.cpp", GM + "void FMenu::A() { Host.Clock.Now = 1; }\n")
        self.assertEqual(self.check().errors, [])

    def test_includes(self):
        self.put("Leaf.cpp", GM)
        self.assertFails("include")
        self.put("Leaf.cpp", '#include "RaceDesk.h"\n')
        self.assertFails("include")
        self.put("Leaf.cpp", "")
        self.put("RaceDesk.h", '#pragma once\n#include "RaceClock.h"\n')
        self.assertFails("include")

    def test_table_mistakes(self):
        self.put("SimAppOptionTable.inl", TABLE + 'SIMAPP_SWITCH(bOld, "SimAppOld", Revert, "2020-01-01", "", "old")\n')
        self.assertFails("options")
        self.put("SimAppOptionTable.inl", TABLE + 'SIMAPP_SWITCH(bOld, "SimAppOld", Revert, "2020-01-01", "after the review", "old")\n')
        c = self.check()
        self.assertEqual((c.errors, len(c.warnings)), ([], 1))

    def test_reason_in_the_source(self):
        self.put("RaceDesk.cpp", GM + "// structure-allow: until the menu is split\nvoid FDesk::A() { Host.Menu.Open(); }\n")
        c = self.check()
        self.assertEqual((c.errors, len(c.waived)), ([], 1))
        self.assertIn("until the menu is split", c.overrides())
        self.put("RaceDesk.cpp", GM)
        self.put("Big.cpp", "// structure-allow: a table\n" + body("Big", 40) + "// row\n" * 50)
        c = self.check()
        self.assertEqual((c.errors, len(c.waived)), ([], 2))

    def test_reason_without_words_does_not_count(self):
        self.put("RaceDesk.cpp", GM + "// structure-allow:\nvoid FDesk::A() { Host.Menu.Open(); }\n")
        self.assertFails("parts")

    def test_reason_of_a_pull_request(self):
        self.put("RaceDesk.cpp", GM + "void FDesk::A() { Host.Menu.Open(); }\n")
        c = self.check("the menu moves next week")
        self.assertEqual((c.errors, len(c.waived)), ([], 1))

    def test_unreadable_file_only_warns(self):
        self.put("Odd.cpp", "void A() {\n#if X\n if (a) {\n#else\n if (b) {\n#endif\n }\n}\n")
        c = self.check()
        self.assertEqual((c.errors, len(c.warnings)), ([], 1))

    def test_functions_of_one_name_may_move_and_go(self):
        self.put("Two.cpp", body("Go", 30) + body("Go", 15))
        self.check().update(self.check().now)
        base = json.loads((self.root / "docs/optimize/structure-baseline.json").read_text("utf-8"))
        base["functions"].update({"Two.cpp:Go": 30, "Two.cpp:Go#2": 15})
        (self.root / "docs/optimize/structure-baseline.json").write_text(json.dumps(base), "utf-8")
        for text in (body("Go", 15) + body("Go", 30), body("Go", 15), body("Go", 30)):
            self.put("Two.cpp", text)
            self.assertEqual(self.check().errors, [])
        self.put("Two.cpp", body("Go", 30) + body("Go", 16))
        self.assertFails("size")

    def test_unreadable_function_does_not_count_as_grown(self):
        self.put("Big.cpp", body("Big", 30).replace("\tWork();\n", "#if A\n\tif (a) {\n#else\n\tif (b) {\n#endif\n\tWork();\n\t}\n", 1) + "// row\n" * 40)
        c = self.check()
        self.assertEqual(c.errors, [])
        self.assertTrue(any("cannot be matched" in w[2] for w in c.warnings))
        c.update(c.now)
        self.assertEqual(c.base["functions"], {"Big.cpp:Big": 30})

    def test_every_read_of_the_command_line_counts(self):
        allowed = "// structure-allow: the engine asks here\nconst TCHAR* A = FCommandLine::Get();\n"
        plain = "const TCHAR* B = FCommandLine::Get();\n"
        self.put("New.cpp", allowed)
        self.assertEqual(self.check().errors, [])
        self.put("New.cpp", plain + allowed)
        self.assertFails("command line")
        base = json.loads((self.root / "docs/optimize/structure-baseline.json").read_text("utf-8"))
        base["command_line"] = {"New.cpp": 1}
        (self.root / "docs/optimize/structure-baseline.json").write_text(json.dumps(base), "utf-8")
        self.assertEqual(self.check().errors, [])

    def test_every_waiver_is_listed(self):
        self.put("New.cpp", "// structure-allow: same\nint A;\n// structure-allow: same\nint B;\n")
        page = self.check().overrides()
        self.assertIn("`int A;`", page)
        self.assertIn("`int B;`", page)
        self.put("Big.cpp", body("Big", 31) + "// row\n" * 49)
        self.assertIn("Big has 31 lines", self.check().overrides())

    def test_a_change_answers_for_its_own_growth_only(self):
        def git(*a):
            subprocess.run(["git", "-C", str(self.root), "-c", "user.name=a", "-c", "user.email=a@b", *a], check=True, capture_output=True)
        git("init", "-q")
        self.put("Big.cpp", body("Big", 40) + "// row\n" * 10)
        git("add", ".")
        git("commit", "-qm", "let through by a label")
        for lines, errors in ((40, 0), (35, 0), (41, 1)):
            self.put("Big.cpp", body("Big", lines) + "// row\n" * 5)
            c = self.check()
            self.assertEqual(len(c.errors), 1)
            c.forgive(S.at_commit(self.root, "HEAD"))
            self.assertEqual(len(c.errors), errors, lines)
        self.assertIsNone(S.at_commit(self.root, "no-such-commit"))


class FunctionsTest(unittest.TestCase):
    def names(self, text):
        return S.functions(text)[0]

    def test_shapes(self):
        text = """namespace A {
struct FB : FC
{
	FB(int X) : Y(X), Z{1} { Go(); }
	virtual void Run(int A = 3) override
	{
		auto F = [&](int I) { if (I) { Go(); } };
	}
};
}
#define LOOP(X) for (;;) { X
template <typename T>
static const TArray<T>& FD::Get(const FString& S,
	int B) const
{
	const char* C = "}"; /* } */
	return X; // }
}
const TMap<int, int> Table = MakeTable({ {1, 2} });
bool operator==(const FB& A, const FB& B) { return true; }
"""
        found = self.names(text)
        self.assertEqual([n for n, *_ in found], ["FB", "Run", "FD::Get", "operator=="])
        self.assertEqual(found[1][1:], (5, 8))
        self.assertEqual(found[2][1:], (12, 18))
        self.assertTrue(S.functions(text)[1])


if __name__ == "__main__":
    unittest.main()
