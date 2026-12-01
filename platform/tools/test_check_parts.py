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


# Parts that carry on past a failing command, through `run`.
CARRIES_ON = """
set -eu
. "{loop}"
PARTS="carries guarded works"
part_carries() {{
    run false
    run sh -c 'exit 3'
    : > "{folder}/after_the_failures"
}}
helper() {{
    false
    : > "{folder}/inside_the_helper"
}}
part_guarded() {{
    run helper
}}
part_works() {{
    run true
}}
parts_main "$@"
"""


def run(shell, folder, *args, script_text=FAKE):
    script = Path(folder) / "fake.sh"
    script.write_text(script_text.format(loop=LOOP, folder=folder), "utf-8")
    return subprocess.run([shell, str(script), *args], capture_output=True, text=True)


def checksum(shell, *folders):
    done = subprocess.run(
        [shell, "-c", '. "$0"; parts_sum "$@"', str(LOOP), *map(str, folders)],
        capture_output=True,
        text=True,
    )
    assert done.returncode == 0, done.stderr
    return done.stdout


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


class CarriesOn(unittest.TestCase):
    def under_each_shell(self, expect, *args):
        self.assertTrue(SHELLS, "no shell to run the loop with")
        for shell in SHELLS:
            with self.subTest(shell=shell), tempfile.TemporaryDirectory() as folder:
                expect(run(shell, folder, *args, script_text=CARRIES_ON), Path(folder))

    def test_every_failing_command_is_reported_and_the_part_still_fails(self):
        def expect(done, folder):
            self.assertTrue((folder / "after_the_failures").exists(), done.stdout + done.stderr)
            self.assertEqual(done.returncode, 1)
            self.assertRegex(done.stdout, r"FAILED +carries +\d+ s")
            self.assertIn("carries: false", done.stdout)
            self.assertIn("carries: sh -c exit 3", done.stdout)

        self.under_each_shell(expect, "carries")

    def test_run_refuses_a_shell_function(self):
        # A function called this way would have its set -e ignored: a failure inside it would pass.
        def expect(done, folder):
            self.assertFalse((folder / "inside_the_helper").exists())
            self.assertEqual(done.returncode, 1)
            self.assertRegex(done.stdout, r"FAILED +guarded")

        self.under_each_shell(expect, "guarded")

    def test_a_part_whose_commands_all_pass_is_ok_and_timed(self):
        def expect(done, folder):
            self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
            self.assertRegex(done.stdout, r"took \d+ s: true")

        self.under_each_shell(expect, "works")


class Checksum(unittest.TestCase):
    """What the contract part compares, so it can run on files that are staged and not committed."""

    def test_the_same_files_give_the_same_sum_and_any_change_another(self):
        self.assertTrue(SHELLS, "no shell to run the loop with")
        for shell in SHELLS:
            with self.subTest(shell=shell), tempfile.TemporaryDirectory() as folder:
                root = Path(folder)
                (root / "a").mkdir()
                (root / "b").mkdir()
                (root / "a" / "one.txt").write_text("one")
                (root / "b" / "two.txt").write_text("two")
                first = checksum(shell, root / "a", root / "b")
                self.assertEqual(first, checksum(shell, root / "a", root / "b"))
                (root / "a" / "one.txt").write_text("changed")
                changed = checksum(shell, root / "a", root / "b")
                self.assertNotEqual(first, changed)
                (root / "b" / "three.txt").write_text("new")
                added = checksum(shell, root / "a", root / "b")
                self.assertNotEqual(changed, added)
                (root / "b" / "three.txt").unlink()
                self.assertEqual(changed, checksum(shell, root / "a", root / "b"))


class Check(unittest.TestCase):
    def test_every_part_check_defines_is_one_it_runs(self):
        text = (ROOT / "check").read_text("utf-8")
        listed = re.search(r'^PARTS="([^"]+)"$', text, re.M)
        self.assertIsNotNone(listed, "check names no PARTS")
        defined = re.findall(r"^part_([a-z]+)\(\) \{$", text, re.M)
        self.assertEqual(listed.group(1).split(), defined)

    def test_the_contract_part_runs_before_a_commit(self):
        text = (ROOT / "check").read_text("utf-8")
        contract = text[text.index("part_contract() {"):]
        contract = contract[: contract.index("\n}\n")]
        self.assertNotIn("git status --porcelain", contract)
        self.assertNotIn("git diff --exit-code", contract)
        self.assertIn("parts_sum contract/generated contract-proto/generated", contract)

    def test_clippy_reports_every_broken_crate(self):
        self.assertIn("--keep-going", (ROOT / "check").read_text("utf-8"))

    def test_check_lists_its_parts_and_refuses_a_wrong_name(self):
        listed = subprocess.run([str(ROOT / "check"), "--list"], capture_output=True, text=True, timeout=30)
        self.assertEqual(listed.returncode, 0, listed.stderr)
        self.assertIn("rust", listed.stdout.split())
        self.assertIn("apple", listed.stdout.split())
        wrong = subprocess.run([str(ROOT / "check"), "rsut"], capture_output=True, text=True, timeout=30)
        self.assertEqual(wrong.returncode, 2)


if __name__ == "__main__":
    unittest.main()
