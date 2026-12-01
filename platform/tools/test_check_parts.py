#!/usr/bin/env python3
"""Tests for tools/parts.sh, the loop ./check runs its parts with, and for how ./check uses it.

The loop is run here with parts of its own, under every POSIX shell this machine has, because CI's
`sh` is not this one's. The one thing it must never do is call a part from an `if`, `||` or `&&`:
a shell then ignores `set -e` inside the part, and a command that failed in the middle of it would
be passed over.

Run from anywhere with: python3 tools/test_check_parts.py
"""

import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LOOP = ROOT / "platform" / "tools" / "parts.sh"
SHELLS = [shell for shell in ("sh", "dash") if shutil.which(shell)]

FAKE = """
set -eu
. "{loop}"
PARTS="breaks works"
part_breaks() {{
    false
    : > "{folder}/after_the_failure"
}}
part_works() {{
    : > "{folder}/works_ran"
}}
parts_main "$@"
"""


def run(shell, folder, *args):
    script = Path(folder) / "fake.sh"
    script.write_text(FAKE.format(loop=LOOP, folder=folder), "utf-8")
    return subprocess.run([shell, str(script), *args], capture_output=True, text=True)


class Loop(unittest.TestCase):
    def under_each_shell(self, expect, *args):
        self.assertTrue(SHELLS, "no shell to run the loop with")
        for shell in SHELLS:
            with self.subTest(shell=shell), tempfile.TemporaryDirectory() as folder:
                expect(run(shell, folder, *args), Path(folder))

    def test_a_command_failing_inside_a_part_stops_that_part(self):
        def expect(done, folder):
            self.assertFalse((folder / "after_the_failure").exists(), done.stdout)
            self.assertEqual(done.returncode, 1, done.stdout + done.stderr)

        self.under_each_shell(expect, "breaks")

    def test_the_other_parts_still_run_and_the_summary_names_the_failure(self):
        def expect(done, folder):
            self.assertTrue((folder / "works_ran").exists(), done.stdout)
            self.assertEqual(done.returncode, 1)
            self.assertRegex(done.stdout, r"FAILED +breaks +\d+ s")
            self.assertRegex(done.stdout, r"ok +works +\d+ s")

        self.under_each_shell(expect)

    def test_parts_asked_for_by_name_are_the_only_ones_run(self):
        def expect(done, folder):
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            self.assertTrue((folder / "works_ran").exists())
            self.assertNotIn("breaks", done.stdout)

        self.under_each_shell(expect, "works")

    def test_a_name_that_is_no_part_stops_before_anything_runs(self):
        def expect(done, folder):
            self.assertEqual(done.returncode, 2)
            self.assertFalse((folder / "works_ran").exists())
            self.assertIn("wroks", done.stderr)
            self.assertIn("breaks works", done.stderr)

        self.under_each_shell(expect, "works", "wroks")

    def test_list_prints_the_names_and_runs_nothing(self):
        def expect(done, folder):
            self.assertEqual(done.returncode, 0)
            self.assertEqual(done.stdout.split(), ["breaks", "works"])
            self.assertFalse((folder / "works_ran").exists())

        self.under_each_shell(expect, "--list")


class Check(unittest.TestCase):
    def test_every_part_check_defines_is_one_it_runs(self):
        text = (ROOT / "check").read_text("utf-8")
        listed = re.search(r'^PARTS="([^"]+)"$', text, re.M)
        self.assertIsNotNone(listed, "check names no PARTS")
        defined = re.findall(r"^part_([a-z]+)\(\) \{$", text, re.M)
        self.assertEqual(listed.group(1).split(), defined)

    def test_check_lists_its_parts_and_refuses_a_wrong_name(self):
        listed = subprocess.run([str(ROOT / "check"), "--list"], capture_output=True, text=True, timeout=30)
        self.assertEqual(listed.returncode, 0, listed.stderr)
        self.assertIn("rust", listed.stdout.split())
        self.assertIn("apple", listed.stdout.split())
        wrong = subprocess.run([str(ROOT / "check"), "rsut"], capture_output=True, text=True, timeout=30)
        self.assertEqual(wrong.returncode, 2)


if __name__ == "__main__":
    unittest.main()
