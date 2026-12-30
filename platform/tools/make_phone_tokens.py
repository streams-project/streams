#!/usr/bin/env python3
"""Generates Kotlin, Swift, and ArkTS phone layout constants from platform/tokens/phone.json
and verifies that generated files stay in sync and no phone app hardcodes shadow numbers for
governed phone tokens.

Usage:
  python3 platform/tools/make_phone_tokens.py          # write generated files
  python3 platform/tools/make_phone_tokens.py --check  # verify freshness and no shadow overrides
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "platform/tokens/phone.json"

OUT_KOTLIN = ROOT / "apps/android/surfaces/phone/src/main/kotlin/streams/phone/app/PhoneTokens.kt"
OUT_SWIFT = ROOT / "apps/apple/Sources/SurfacesPhone/app/PhoneTokens.swift"
OUT_ARKTS = ROOT / "apps/harmony/surfaces/touch/PhoneTokens.ets"

# Phone screens governed by the shared phone token set (excluding the generated files themselves).
ANDROID_GOVERNED = [
    "apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Header.kt",
    "apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Billboard.kt",
    "apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Rows.kt",
    "apps/android/surfaces/phone/src/main/kotlin/streams/phone/browse/Home.kt",
    "apps/android/surfaces/phone/src/main/kotlin/streams/phone/mine/Mine.kt",
    "apps/android/surfaces/phone/src/main/kotlin/streams/phone/search/Search.kt",
    "apps/android/surfaces/phone/src/main/kotlin/streams/phone/title/Title.kt",
    "apps/android/surfaces/phone/src/main/kotlin/streams/phone/title/Episodes.kt",
    "apps/android/surfaces/phone/src/main/kotlin/streams/phone/title/More.kt",
    "apps/android/surfaces/phone/src/main/kotlin/streams/phone/parts/BottomBar.kt",
]
APPLE_GOVERNED = [
    "apps/apple/Sources/SurfacesPhone/browse/Header.swift",
    "apps/apple/Sources/SurfacesPhone/browse/Billboard.swift",
    "apps/apple/Sources/SurfacesPhone/browse/Rows.swift",
    "apps/apple/Sources/SurfacesPhone/browse/Home.swift",
    "apps/apple/Sources/SurfacesPhone/mine/Mine.swift",
    "apps/apple/Sources/SurfacesPhone/mine/MyList.swift",
    "apps/apple/Sources/SurfacesPhone/browse/SearchView.swift",
    "apps/apple/Sources/SurfacesPhone/title/Title.swift",
    "apps/apple/Sources/SurfacesPhone/parts/BottomBar.swift",
]
HARMONY_GOVERNED = [
    "apps/harmony/surfaces/touch/Sizes.ets",
    "apps/harmony/surfaces/touch/Header.ets",
    "apps/harmony/surfaces/touch/Billboard.ets",
    "apps/harmony/surfaces/touch/Rows.ets",
    "apps/harmony/surfaces/touch/Tiles.ets",
    "apps/harmony/surfaces/touch/Home.ets",
    "apps/harmony/surfaces/touch/Search.ets",
    "apps/harmony/surfaces/touch/Title.ets",
    "apps/harmony/surfaces/touch/BottomBar.ets",
]

# Shadow constant names that must never be hardcoded with a bare literal once PhoneTokens owns them.
KOTLIN_SHADOWS = re.compile(
    r"^\s*(?:(?:private|internal|public)\s+)?(?:const\s+)?val\s+"
    r"(TOP_BAR|CHIP_ROW|CHIP_HIGH|OUTLINE_HIGH|CARD_RATIO|CARD_SIDE|CARD_SHARE|"
    r"TileWide|TileHigh|TileGap|RowStart|ContinueHigh|"
    r"PREQUERY_THUMB_WIDE|PREQUERY_THUMB_HIGH|PREQUERY_ROW_GAP)\s*=\s*[0-9]",
    re.M,
)
SWIFT_SHADOWS = re.compile(
    r"^\s*(?:(?:private|internal|public|fileprivate)\s+)?let\s+"
    r"(topBarHeight|chipRowHeight|chipHigh|outlineHigh|cardSide|"
    r"tileWide|tileHigh|tileGap|rowStart|titleEdge|barRoom)\s*(?::\s*CGFloat\s*)?=\s*[0-9]",
    re.M,
)
ARKTS_SHADOWS = re.compile(
    r"^\s*(?:export\s+)?const\s+"
    r"(TOP_BAR|CHIP_ROW|CHIP_HIGH|OUTLINE_HIGH|CARD_RATIO|CARD_SIDE|CARD_SHARE|"
    r"TILE_WIDE|TILE_HIGH|TILE_GAP|ROW_START|CONTINUE_HIGH|CONTINUE_STRIP_HIGH|"
    r"BAR_HIGH|BAR_PAD|BAR_ITEM_HIGH|BAR_ITEM_WIDE|BAR_LIFT|BAR_ROOM|TITLE_BAR|TITLE_BODY_EDGE)\s*"
    r"(?::\s*number\s*)?=\s*[0-9]",
    re.M,
)


def camel(snake: str) -> str:
    parts = snake.split("_")
    return parts[0] + "".join(p.capitalize() for p in parts[1:])


def upper(snake: str) -> str:
    return snake.upper()


def fmt_num(value: int | float) -> str:
    if isinstance(value, float) and value.is_integer():
        return str(int(value))
    return str(value)


def render_kotlin(tokens: dict[str, dict]) -> str:
    lines = [
        "// Generated from platform/tokens/phone.json by platform/tools/make_phone_tokens.py. Do not edit by hand.",
        "package streams.phone",
        "",
        "import androidx.compose.ui.text.font.FontWeight",
        "import androidx.compose.ui.unit.Dp",
        "import androidx.compose.ui.unit.TextUnit",
        "import androidx.compose.ui.unit.dp",
        "import androidx.compose.ui.unit.sp",
        "",
        "/** Single source of truth for phone family sizes, gaps, text sizes, and weights. */",
        "object PhoneTokens {",
    ]
    for name, spec in tokens.items():
        val = spec["value"]
        kind = spec["kind"]
        const_name = upper(name)
        num = fmt_num(val)
        if kind == "size":
            lines.append(f"    val {const_name}: Dp = {num}.dp")
        elif kind == "text":
            lines.append(f"    val {const_name}: TextUnit = {num}.sp")
        elif kind == "ratio":
            lines.append(f"    const val {const_name}: Float = {num}f")
        elif kind == "weight":
            lines.append(f"    val {const_name}: FontWeight = FontWeight({int(val)})")
        else:
            raise ValueError(f"unknown token kind {kind!r} for {name}")
    lines.append("}")
    lines.append("")
    return "\n".join(lines)


def render_swift(tokens: dict[str, dict]) -> str:
    lines = [
        "// Generated from platform/tokens/phone.json by platform/tools/make_phone_tokens.py. Do not edit by hand.",
        "import CoreGraphics",
        "",
        "/// Single source of truth for phone family sizes, gaps, text sizes, and weights.",
        "public enum PhoneTokens {",
    ]
    for name, spec in tokens.items():
        val = spec["value"]
        kind = spec["kind"]
        prop = camel(name)
        num = fmt_num(val)
        if kind in ("size", "text", "ratio"):
            lines.append(f"    public static let {prop}: CGFloat = {num}")
        elif kind == "weight":
            lines.append(f"    public static let {prop}: Int = {int(val)}")
        else:
            raise ValueError(f"unknown token kind {kind!r} for {name}")
    lines.append("}")
    lines.append("")
    return "\n".join(lines)


def arkts_weight(weight: int) -> str:
    if weight >= 800:
        return "FontWeight.Bolder"
    if weight >= 700:
        return "FontWeight.Bold"
    if weight >= 500:
        return "FontWeight.Medium"
    return "FontWeight.Regular"


def render_arkts(tokens: dict[str, dict]) -> str:
    lines = [
        "// Generated from platform/tokens/phone.json by platform/tools/make_phone_tokens.py. Do not edit by hand.",
        "// Single source of truth for phone family sizes, gaps, text sizes, and weights.",
        "",
    ]
    for name, spec in tokens.items():
        val = spec["value"]
        kind = spec["kind"]
        const_name = "P_" + upper(name)
        num = fmt_num(val)
        if kind in ("size", "text", "ratio"):
            lines.append(f"export const {const_name}: number = {num};")
        elif kind == "weight":
            lines.append(f"export const {const_name}: FontWeight = {arkts_weight(int(val))};")
        else:
            raise ValueError(f"unknown token kind {kind!r} for {name}")
    lines.append("")
    return "\n".join(lines)


def strip_comments(text: str) -> str:
    text = re.sub(r"/\*.*?\*/", lambda m: re.sub(r"[^\n]", " ", m.group(0)), text, flags=re.S)
    return re.sub(r"//[^\n]*", "", text)


def check_all(root: Path = ROOT, strict_shadows: bool = True) -> list[str]:
    data = json.loads((root / "platform/tokens/phone.json").read_text("utf-8"))
    tokens: dict[str, dict] = data["tokens"]
    errors: list[str] = []

    expected = [
        (root / "apps/android/surfaces/phone/src/main/kotlin/streams/phone/app/PhoneTokens.kt", render_kotlin(tokens)),
        (root / "apps/apple/Sources/SurfacesPhone/app/PhoneTokens.swift", render_swift(tokens)),
        (root / "apps/harmony/surfaces/touch/PhoneTokens.ets", render_arkts(tokens)),
    ]
    for path, want in expected:
        if not path.is_file():
            errors.append(f"missing generated file: {path.relative_to(root)}")
        elif path.read_text("utf-8") != want:
            errors.append(f"out of date generated file: {path.relative_to(root)} (run platform/tools/make_phone_tokens.py)")

    if strict_shadows:
        for rel in ANDROID_GOVERNED:
            p = root / rel
            if not p.is_file():
                continue
            body = strip_comments(p.read_text("utf-8"))
            for m in KOTLIN_SHADOWS.finditer(body):
                errors.append(f"{rel}: hardcoded shadow constant {m.group(1)} (must use PhoneTokens)")
        for rel in APPLE_GOVERNED:
            p = root / rel
            if not p.is_file():
                continue
            body = strip_comments(p.read_text("utf-8"))
            for m in SWIFT_SHADOWS.finditer(body):
                errors.append(f"{rel}: hardcoded shadow constant {m.group(1)} (must use PhoneTokens)")
        for rel in HARMONY_GOVERNED:
            p = root / rel
            if not p.is_file():
                continue
            body = strip_comments(p.read_text("utf-8"))
            for m in ARKTS_SHADOWS.finditer(body):
                errors.append(f"{rel}: hardcoded shadow constant {m.group(1)} (must use PhoneTokens)")

    return errors


def write_all(root: Path = ROOT) -> None:
    data = json.loads((root / "platform/tokens/phone.json").read_text("utf-8"))
    tokens: dict[str, dict] = data["tokens"]
    outputs = [
        (root / "apps/android/surfaces/phone/src/main/kotlin/streams/phone/app/PhoneTokens.kt", render_kotlin(tokens)),
        (root / "apps/apple/Sources/SurfacesPhone/app/PhoneTokens.swift", render_swift(tokens)),
        (root / "apps/harmony/surfaces/touch/PhoneTokens.ets", render_arkts(tokens)),
    ]
    for path, content in outputs:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, "utf-8")


def main(argv: list[str]) -> int:
    if "--check" in argv:
        strict = "--freshness-only" not in argv
        errors = check_all(ROOT, strict_shadows=strict)
        if errors:
            for err in errors:
                print(f"FAIL {err}", file=sys.stderr)
            return 1
        data = json.loads(SOURCE.read_text("utf-8"))
        print(f"ok   phone tokens ({len(data['tokens'])} tokens in Kotlin, Swift, and ArkTS)")
        return 0
    write_all(ROOT)
    data = json.loads(SOURCE.read_text("utf-8"))
    print(f"wrote {len(data['tokens'])} phone tokens to Kotlin, Swift, and ArkTS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
