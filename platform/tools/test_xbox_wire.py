#!/usr/bin/env python3
"""Tests for xbox_wire.py: the table is the schema's, with no protoc, no network and no C++."""

import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import xbox_wire  # noqa: E402


class Table(unittest.TestCase):
    def test_the_committed_table_is_what_the_schema_generates(self) -> None:
        self.assertEqual(xbox_wire.OUT.read_text(), xbox_wire.generate())

    def test_it_reads_every_message_and_enum_of_the_descriptor(self) -> None:
        text = xbox_wire.generate()
        messages = int(re.search(r"message_count = (\d+)", text).group(1))
        enums = int(re.search(r"enum_count = (\d+)", text).group(1))
        self.assertGreater(messages, 200)
        self.assertGreater(enums, 20)

    def test_a_required_field_and_a_lost_one_carry_their_flags(self) -> None:
        text = xbox_wire.generate()
        self.assertIn('"title", Kind::Message, 16,', text)  # REQUIRED
        self.assertRegex(text, r'Kind::\w+, (3[2-9]|[4-9]\d), ""')  # LOST set somewhere

    def test_every_map_has_a_string_key(self) -> None:
        # generate() raises on a map with another key type, so reaching here proves it.
        xbox_wire.generate()


if __name__ == "__main__":
    unittest.main()
