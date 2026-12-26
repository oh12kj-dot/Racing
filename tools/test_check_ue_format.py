import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("check_ue_format", Path(__file__).with_name("check_ue_format.py"))
fmt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fmt)


class Format(unittest.TestCase):
    def test_only_added_lines_of_source_files(self):
        diff = ("--- a/ue/Source/A.cpp\n+++ b/ue/Source/A.cpp\n@@ -3 +3,2 @@ x\n@@ -9,2 +10,0 @@\n@@ -20,0 +19 @@\n"
                "--- a/ue/Source/B.cs\n+++ b/ue/Source/B.cs\n@@ -1 +1 @@\n--- a/ue/Source/C.h\n+++ /dev/null\n@@ -1 +0,0 @@\n")
        self.assertEqual(fmt.changed_lines(diff), {"ue/Source/A.cpp": [(3, 4), (19, 19)]})

    def test_indent_follows_the_file(self):
        self.assertTrue(fmt.uses_tabs("\ta\n\tb\n    c\n"))
        self.assertFalse(fmt.uses_tabs("    a\n    b\n\tc\n"))

    def test_changes_only_the_given_lines(self):
        exe = fmt.find_clang_format()
        if not exe:
            self.skipTest("no clang-format here")
        text = "void F()\n{\n    int a=1;\n    int b=2;\n}\n"
        self.assertEqual(fmt.formatted(exe, "A.h", text, [(4, 4)]), text.replace("b=2", "b = 2"))
        tabs = "void F()\n{\n\tint a = 1;\n\tint b=2;\n}\n"
        self.assertEqual(fmt.formatted(exe, "A.h", tabs, [(4, 4)]), tabs.replace("b=2", "b = 2"))


if __name__ == "__main__":
    unittest.main()
