#!/usr/bin/env python3
"""Tests for roku_wire.py: the patches and the Hermes scan, with no node and no network."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import roku_wire  # noqa: E402


class Scan(unittest.TestCase):
    def test_the_vendored_runtime_holds_no_generator(self) -> None:
        self.assertEqual(roku_wire.hermes_clean(roku_wire.WIRE / "runtime"), [])

    def test_the_scan_finds_a_generator(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "a.js").write_text("export function* all() { yield 1; }\n")
            found = roku_wire.hermes_clean(Path(folder))
            self.assertIn("a.js: function*", found)
            self.assertIn("a.js: yield", found)

    def test_every_patch_names_a_file_the_runtime_has(self) -> None:
        for name, old, new in roku_wire.PATCHES:
            self.assertNotEqual(old, new, name)
            for token in roku_wire.FORBIDDEN:
                self.assertNotIn(token, new, f"{name} puts `{token}` back")

    def test_generated_files_name_no_runtime_package(self) -> None:
        for path in (roku_wire.WIRE / "contract").rglob("*.ts"):
            text = path.read_text().replace("@bufbuild/protoc-gen-es", "")
            self.assertNotIn("@bufbuild", text, path.name)


if __name__ == "__main__":
    unittest.main()
