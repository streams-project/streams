#!/usr/bin/env python3
"""Tests Harmony Ambient.ets and AgeTicket.ets pure logic directly in Node against the shared golden vectors."""

from __future__ import annotations

import json
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TOUCH = ROOT / "apps/harmony/surfaces/touch"


def run_node_module(js_code: str) -> dict:
    node = shutil.which("node")
    if not node:
        raise RuntimeError("node is required to execute Harmony ArkTS pure-function tests")
    with tempfile.TemporaryDirectory() as tmp:
        tmp_dir = Path(tmp)
        # Copy Ambient.ets as .ts, inlining the four scroll constants from Sizes.ets.
        ambient = (TOUCH / "Ambient.ets").read_text(encoding="utf-8")
        ambient = re.sub(
            r"import\s+\{[^}]*\}\s+from\s+'\./Sizes';",
            "const HEADER_CLEAR = 52; const HEADER_BLACK = 200; const COLOUR_WHOLE = 120; const COLOUR_GONE = 520;",
            ambient,
        )
        (tmp_dir / "Ambient.ts").write_text(ambient, encoding="utf-8")

        # Extract the pure ticketToneOfLabel + resolveTicketTone + ticketFill + ticketInk functions from AgeTicket.ets.
        age_src = (TOUCH / "AgeTicket.ets").read_text(encoding="utf-8")
        head = age_src.split("@ComponentV2")[0]
        head = re.sub(r"import\s+[^;]+;\s*", "", head)
        theme_consts = (
            "interface AgeMark { label: string; tone?: string; }\n"
            "const INK = '#ffffff'; const TICKET_INK = '#0b0b0c';\n"
            "const TICKET_GREEN = '#00a826'; const TICKET_YELLOW = '#f5a800';\n"
            "const TICKET_ORANGE = '#f05a1a'; const TICKET_PINK = '#eb287f';\n"
            "const TICKET_RED = '#dc1420'; const TICKET_DARK_RED = '#7f1d1d';\n"
            "const TICKET_BLUE = '#0060cf'; const TICKET_GREY = '#6b6b72';\n"
        )
        (tmp_dir / "AgeTicket.ts").write_text(theme_consts + head, encoding="utf-8")
        (tmp_dir / "runner.mts").write_text(js_code, encoding="utf-8")
        res = subprocess.run(
            [node, str(tmp_dir / "runner.mts")],
            capture_output=True,
            text=True,
            check=True,
        )
        return json.loads(res.stdout)


class HarmonyAmbientAndAgeTicketTest(unittest.TestCase):
    def test_same_hero_pixels_yield_exact_shared_ambient_tint_sides(self) -> None:
        out = run_node_module(
            """
import { pickHeroRgb, ambientSides, colourGone, headerAlpha } from './Ambient.ts';
const cases = {
  warm: new Uint8Array([210, 120, 45, 255, 180, 90, 30, 255, 30, 35, 50, 255, 200, 110, 40, 255]),
  harbour: new Uint8Array([24, 118, 162, 255, 32, 134, 178, 255, 15, 24, 34, 255, 20, 90, 130, 255]),
  grey: new Uint8Array([120, 120, 120, 255, 40, 40, 40, 255, 80, 80, 80, 255, 80, 80, 80, 255]),
  black: new Uint8Array([0, 0, 0, 255, 0, 0, 0, 255]),
};
const res: Record<string, unknown> = {};
for (const [k, buf] of Object.entries(cases)) {
  res[k] = ambientSides(pickHeroRgb(buf));
}
res.gone0 = colourGone(0);
res.gone120 = colourGone(120);
res.gone320 = colourGone(320);
res.gone520 = colourGone(520);
res.header0 = headerAlpha(0);
res.header200 = headerAlpha(200);
console.log(JSON.stringify(res));
"""
        )
        self.assertEqual(out["warm"], ["#25190f", "#493424"])
        self.assertEqual(out["harbour"], ["#0f1d24", "#243b47"])
        self.assertEqual(out["grey"], ["#1b1b1b", "#383838"])
        self.assertEqual(out["black"], ["#000000", "#000000"])
        self.assertEqual(out["gone0"], 0)
        self.assertEqual(out["gone120"], 0)
        self.assertAlmostEqual(out["gone320"], 0.5, places=6)
        self.assertEqual(out["gone520"], 1)
        self.assertEqual(out["header0"], 0)
        self.assertEqual(out["header200"], 1)

    def test_age_ticket_label_fallback_covers_all_standard_labels_including_8_plus(self) -> None:
        out = run_node_module(
            """
import { ticketToneOfLabel, resolveTicketTone, ticketFill } from './AgeTicket.ts';
console.log(JSON.stringify({
  all: ticketToneOfLabel('All'),
  p8: ticketToneOfLabel('8+'),
  p12: ticketToneOfLabel('12+'),
  p15: ticketToneOfLabel('15+'),
  p18: ticketToneOfLabel('18+'),
  pg: ticketToneOfLabel('PG'),
  unknown: ticketToneOfLabel('NR'),
  fallback8: resolveTicketTone({ label: '8+' }),
  fill8: ticketFill(resolveTicketTone({ label: '8+' })),
  explicit: resolveTicketTone({ label: '8+', tone: 'pink' }),
}));
"""
        )
        self.assertEqual(out["all"], "green")
        self.assertEqual(out["p8"], "yellow")
        self.assertEqual(out["p12"], "orange")
        self.assertEqual(out["p15"], "pink")
        self.assertEqual(out["p18"], "red")
        self.assertEqual(out["pg"], "yellow")
        self.assertEqual(out["unknown"], "grey")
        self.assertEqual(out["fallback8"], "yellow")
        self.assertEqual(out["fill8"], "#f5a800")
        self.assertEqual(out["explicit"], "pink")


if __name__ == "__main__":
    unittest.main()
