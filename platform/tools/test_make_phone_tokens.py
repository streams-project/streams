#!/usr/bin/env python3
"""Falsifiable tests for platform/tools/make_phone_tokens.py."""
from __future__ import annotations

import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import make_phone_tokens as mpt  # noqa: E402


class PhoneTokensTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp())
        (self.tmp / "platform/tokens").mkdir(parents=True)
        shutil.copy(mpt.SOURCE, self.tmp / "platform/tokens/phone.json")
        mpt.write_all(self.tmp)

    def tearDown(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_fresh_generated_files_pass(self) -> None:
        self.assertEqual(mpt.check_all(self.tmp), [])

    def test_hand_edited_kotlin_token_fails(self) -> None:
        kt = self.tmp / "apps/android/surfaces/phone/src/main/kotlin/streams/phone/app/PhoneTokens.kt"
        kt.write_text(kt.read_text("utf-8").replace("52.dp", "54.dp", 1), "utf-8")
        errs = mpt.check_all(self.tmp)
        self.assertTrue(any("PhoneTokens.kt" in e for e in errs), errs)

    def test_hand_edited_swift_token_fails(self) -> None:
        sw = self.tmp / "apps/apple/Sources/SurfacesPhone/app/PhoneTokens.swift"
        sw.write_text(sw.read_text("utf-8").replace("CGFloat = 52", "CGFloat = 56", 1), "utf-8")
        errs = mpt.check_all(self.tmp)
        self.assertTrue(any("PhoneTokens.swift" in e for e in errs), errs)

    def test_hand_edited_arkts_token_fails(self) -> None:
        ets = self.tmp / "apps/harmony/surfaces/touch/PhoneTokens.ets"
        ets.write_text(ets.read_text("utf-8").replace("= 52;", "= 50;", 1), "utf-8")
        errs = mpt.check_all(self.tmp)
        self.assertTrue(any("PhoneTokens.ets" in e for e in errs), errs)

    def test_hardcoded_shadow_constants_fail_on_all_three_apps(self) -> None:
        for rel, line in (
            (mpt.ANDROID_GOVERNED[0], "const val TOP_BAR = 52\n"),
            (mpt.APPLE_GOVERNED[0], "public let topBarHeight: CGFloat = 52\n"),
            (mpt.HARMONY_GOVERNED[0], "export const TOP_BAR: number = 52;\n"),
        ):
            p = self.tmp / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(line, "utf-8")
        errs = mpt.check_all(self.tmp)
        self.assertEqual(len(errs), 3, errs)


if __name__ == "__main__":
    unittest.main()
