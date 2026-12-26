#!/usr/bin/env python3
"""Tests for harmony_wire.py: the table matches the schema with no protoc, network, or Node."""

import json
import re
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import harmony_wire  # noqa: E402


class HarmonyTable(unittest.TestCase):
    def test_the_committed_table_is_what_the_schema_generates(self) -> None:
        self.assertEqual(harmony_wire.OUT.read_text(), harmony_wire.generate())

    def test_it_reads_every_message_and_enum_of_the_descriptor(self) -> None:
        text = harmony_wire.generate()
        msgs = json.loads(re.search(r"MESSAGES: .*? = (\{[\s\S]*?\n\});", text).group(1))
        enums = json.loads(re.search(r"ENUMS: .*? = (\{[\s\S]*?\n\});", text).group(1))
        self.assertGreater(len(msgs), 200)
        self.assertGreater(len(enums), 20)

    def test_oneofs_and_bytes_fields_are_marked(self) -> None:
        text = harmony_wire.generate()
        msgs = json.loads(re.search(r"MESSAGES: .*? = (\{[\s\S]*?\n\});", text).group(1))
        event_fields = msgs["contract.v1.Event"]
        self.assertTrue(any(f[1] == "http_done" and (f[3] & harmony_wire.ONEOF) for f in event_fields))
        http_done = msgs["contract.v1.Event.HttpDone"]
        self.assertTrue(any(f[1] == "body" and f[2] == "bytes" for f in http_done))
        self.assertTrue(any(f[1] == "headers" and (f[3] & harmony_wire.OPTIONAL) for f in http_done))


if __name__ == "__main__":
    unittest.main()
