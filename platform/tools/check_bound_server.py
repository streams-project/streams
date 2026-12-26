#!/usr/bin/env python3
"""Enforce bound server configuration, secure defaults, and accounts_required handling.

Every decision that lives only in notes gets undone by the next edit. This holds the tree to four
invariants added for note 205 / note 208 and the accounts_required audit:

  no address screen   no `*ServerAddress*` file, `fun Server`, `struct ServerAddress`, `Face::Address`,
                      `Ask::Server`, or `"settings.server"` key in surfaces or strings
  no viewer connect   `Shell` ports expose `retry`, never `connect(server)`; hosts hold no
                      `app:server` secret or `SERVER_URL` fallback
  transport security  tracked Android network_security_config and Apple Info.plists never enable
                      app-wide cleartext or `NSAllowsLocalNetworking`
  accounts_required   core and Roku routers hold Wait while `/v1/hello` is in flight and route `/`
                      straight to Home when `accounts_required == false` (decision `96fbcb2a`);
                      interactive door surfaces never render a guest Home button or branch on
                      `accounts_required` / `accountsRequired`
"""

from __future__ import annotations

import json
import os
import plistlib
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

BUILD_DIRS = frozenset({"build", ".gradle", "target", "dist", "node_modules", "DerivedData", ".build"})
TEST_DIRS = frozenset({"test", "androidTest", "testFixtures", "Tests", "tests"})
SOURCE_SUFFIXES = frozenset({".kt", ".java", ".swift", ".rs", ".ets", ".ts", ".tsx", ".cpp", ".h"})

SURFACE_FORBIDDEN = (
    ("ServerAddress declaration", re.compile(r"\b(?:struct|class|fun|fn|function)\s+ServerAddress\b")),
    ("Phone Server composable", re.compile(r"\bfun\s+Server\s*\(")),
    ("Desktop Face::Address", re.compile(r"\bFace::Address\b|\bAsk::Server\b|\bdoor::address\b")),
    ("settings.server usage", re.compile(r'"settings\.server"')),
)

PORTS_FILES = (
    "apps/android/ports/src/main/kotlin/streams/ports/Ports.kt",
    "apps/apple/Sources/Ports/Ports.swift",
    "apps/harmony/ports/Ports.ets",
    "apps/roku/src/ports.ts",
)

HOST_FILES = (
    "apps/android/core/src/main/kotlin/streams/core/Host.kt",
    "apps/apple/Sources/CoreHost/Host.swift",
    "apps/harmony/core/Host.ets",
    "apps/roku/src/host.ts",
)

ANDROID_NSC = "apps/android/app/src/main/res/xml/network_security_config.xml"
APPLE_PLISTS = (
    "apps/apple/App/Info.plist",
    "apps/apple/PhoneApp/Info.plist",
    "apps/apple/VisionApp/Info.plist",
)

ACCOUNTS_OFF_ROUTERS = (
    (
        "platform/core/src/routes.rs",
        (
            "who.accounts_required == Some(false)",
            "who.accounts_required.is_none()",
            "Target::Wait",
        ),
    ),
    (
        "apps/roku/src/route.ts",
        (
            "who.accountsRequired === false",
            "who.accountsRequired === null",
            'target("wait")',
        ),
    ),
)

DOOR_SURFACES = (
    ("apps/web/src/surfaces/door.rs", ("accounts_required",)),
    ("apps/desktop/src/surfaces/door.rs", ("accounts_required",)),
    ("apps/roku/src/screens/Door.tsx", ("accountsRequired", "ADDRESS.HOME", "visitorLanding")),
    ("apps/xbox/surfaces/remote/door.cpp", ("accounts_required", "Opening::Home", "LookRound")),
    ("apps/android/surfaces/phone/src/main/kotlin/streams/phone/door/Doors.kt", ("accountsRequired", "Address.HOME")),
    ("apps/android/surfaces/tv/src/main/kotlin/streams/tv/door/Door.kt", ("accountsRequired", "Address.HOME")),
    ("apps/apple/Sources/SurfacesPhone/door/Door.swift", ("accountsRequired", "Address.home")),
    ("apps/apple/Sources/SurfacesTV/door/Door.swift", ("accountsRequired", "Address.home")),
    ("apps/apple/Sources/SurfacesMac/MacDoorAndSignIn.swift", ("accountsRequired", "Address.home")),
    ("apps/apple/Sources/SurfacesVision/app/Routes.swift", ("accountsRequired", "Address.home")),
    ("apps/harmony/surfaces/touch/Door.ets", ("accountsRequired", "ADDRESS.HOME")),
)

LAUNCHER_MAIN = "launcher/src/main.rs"


def _skip_parts(rel_parts: tuple[str, ...]) -> bool:
    return bool(BUILD_DIRS.intersection(rel_parts[:-1]) or TEST_DIRS.intersection(rel_parts[:-1]))


def check_strings(strings_dir: Path) -> list[str]:
    found: list[str] = []
    files = sorted(strings_dir.glob("*.json"))
    if not files:
        return [f"missing language files under {strings_dir}"]
    for path in files:
        data = json.loads(path.read_text(encoding="utf-8"))
        if "settings.server" in data:
            found.append(f"{path.name}: still holds settings.server")
    return found


SURFACE_LITERAL_HINTS = ("Server", "Face::Address", "door::address", "settings.server")


def check_surface_source(rel: str, text: str) -> list[str]:
    if not any(hint in text for hint in SURFACE_LITERAL_HINTS):
        return []
    found: list[str] = []
    for label, pattern in SURFACE_FORBIDDEN:
        for match in pattern.finditer(text):
            line = text[: match.start()].count("\n") + 1
            found.append(f"{rel}:{line}: forbidden {label}: {match.group()}")
    return found


def check_apps_tree(apps_dir: Path) -> list[str]:
    found: list[str] = []
    scanned = 0
    skip_dirs = BUILD_DIRS | TEST_DIRS
    for dirpath, dirnames, filenames in os.walk(apps_dir):
        dirnames[:] = sorted(d for d in dirnames if d not in skip_dirs)
        cur = Path(dirpath)
        for fname in sorted(filenames):
            path = cur / fname
            if not path.is_file():
                continue
            rel = path.relative_to(apps_dir)
            if "ServerAddress" in fname:
                found.append(f"apps/{rel}: ServerAddress file must not exist")
                continue
            if path.suffix not in SOURCE_SUFFIXES:
                continue
            scanned += 1
            found += check_surface_source(f"apps/{rel}", path.read_text(encoding="utf-8", errors="replace"))
    if scanned < 50:
        found.append(f"apps/: only scanned {scanned} source files, expected at least 50")
    return found


def check_ports_text(rel: str, text: str) -> list[str]:
    found: list[str] = []
    if re.search(r"\b(?:fun|func)\s+connect\b|\bconnect\s*\(\s*server\b", text):
        found.append(f"{rel}: Shell port must not declare connect(server)")
    if not re.search(r"\b(?:fun|func)?\s*retry\s*\(", text):
        found.append(f"{rel}: Shell port must declare retry()")
    return found


def check_host_text(rel: str, text: str) -> list[str]:
    found: list[str] = []
    for forbidden in ('"app:server"', '"SERVER_URL"', "This address must start with https://"):
        if forbidden in text:
            found.append(f"{rel}: forbidden viewer server-address artifact {forbidden}")
    return found


def check_android_nsc_text(rel: str, text: str) -> list[str]:
    found: list[str] = []
    if re.search(r'<base-config[^>]*cleartextTrafficPermitted\s*=\s*"true"', text):
        found.append(f"{rel}: base-config must not allow cleartext app-wide")
    if 'cleartextTrafficPermitted="false"' not in text:
        found.append(f"{rel}: base-config must default cleartextTrafficPermitted=\"false\"")
    return found


def check_apple_plist_text(rel: str, text: str) -> list[str]:
    found: list[str] = []
    try:
        parsed = plistlib.loads(text.encode("utf-8"))
    except Exception:
        parsed = None

    if isinstance(parsed, dict):
        ats = parsed.get("NSAppTransportSecurity")
        if isinstance(ats, dict):
            for key in (
                "NSAllowsLocalNetworking",
                "NSAllowsArbitraryLoads",
                "NSAllowsArbitraryLoadsInWebContent",
                "NSAllowsArbitraryLoadsForMedia",
            ):
                if ats.get(key) is True:
                    found.append(f"{rel}: tracked Info.plist must not enable {key}")
        for key in ("NSAllowsLocalNetworking", "NSAllowsArbitraryLoads"):
            if parsed.get(key) is True:
                found.append(f"{rel}: tracked Info.plist must not enable {key}")
        if "SERVER" not in parsed:
            found.append(f"{rel}: tracked Info.plist must declare <key>SERVER</key>")
        return found

    if "NSAllowsLocalNetworking" in text:
        found.append(f"{rel}: tracked Info.plist must not enable NSAllowsLocalNetworking")
    if "NSAllowsArbitraryLoads" in text:
        found.append(f"{rel}: tracked Info.plist must not enable NSAllowsArbitraryLoads")
    if "<key>SERVER</key>" not in text:
        found.append(f"{rel}: tracked Info.plist must declare <key>SERVER</key>")
    return found


def _strip_comments_and_tests(rel: str, text: str) -> str:
    """Strip comments while preserving string literals, plus trailing Rust #[cfg(test)] blocks."""
    quotes = ('"', "'", "`") if rel.endswith((".ts", ".tsx", ".ets", ".js")) else ('"',)
    out: list[str] = []
    i = 0
    n = len(text)
    in_quote: str | None = None
    while i < n:
        ch = text[i]
        if in_quote is not None:
            out.append(ch)
            if ch == "\\" and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if ch == in_quote:
                in_quote = None
            i += 1
            continue
        if ch in quotes:
            in_quote = ch
            out.append(ch)
            i += 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            while i < n and text[i] != "\n":
                i += 1
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            i += 2
            while i + 1 < n and not (text[i] == "*" and text[i + 1] == "/"):
                if text[i] == "\n":
                    out.append("\n")
                i += 1
            i += 2
            continue
        out.append(ch)
        i += 1
    code = "".join(out)
    if rel.endswith(".rs"):
        cfg_test = re.search(r"^\s*#\[cfg\(test\)\]", code, re.MULTILINE)
        if cfg_test:
            code = code[: cfg_test.start()]
    return code


def check_router_text(rel: str, text: str, tokens: tuple[str, ...]) -> list[str]:
    code = _strip_comments_and_tests(rel, text)
    return [
        f"{rel}: router does not reference {token!r} (accounts-off routing missing)"
        for token in tokens
        if token not in code
    ]


def check_door_text(rel: str, text: str, forbidden: tuple[str, ...]) -> list[str]:
    code = _strip_comments_and_tests(rel, text)
    return [
        f"{rel}: door must not reference {token!r} (accounts-off skips Door in router; no guest Home on Door)"
        for token in forbidden
        if token in code
    ]


def check_launcher_defaults(rel: str, text: str) -> list[str]:
    found: list[str] = []
    if not re.search(
        r'"ACCOUNTS_REQUIRED"[\s\S]{0,200}String::from\("false"\)', text
    ) and not re.search(
        r'read_env\("ACCOUNTS_REQUIRED"\)[\s\S]{0,120}String::from\("false"\)', text
    ):
        found.append(f"{rel}: launcher must default ACCOUNTS_REQUIRED to false")
    if '"VISITOR_TIER"' not in text:
        found.append(f"{rel}: launcher must configure VISITOR_TIER for visitor browsing")
    return found


def run_all(root: Path = ROOT) -> list[str]:
    found: list[str] = []
    found += check_strings(root / "strings")
    found += check_apps_tree(root / "apps")
    for rel in PORTS_FILES:
        path = root / rel
        if not path.is_file():
            found.append(f"missing {rel}")
        else:
            found += check_ports_text(rel, path.read_text(encoding="utf-8"))
    for rel in HOST_FILES:
        path = root / rel
        if not path.is_file():
            found.append(f"missing {rel}")
        else:
            found += check_host_text(rel, path.read_text(encoding="utf-8"))
    nsc = root / ANDROID_NSC
    if not nsc.is_file():
        found.append(f"missing {ANDROID_NSC}")
    else:
        found += check_android_nsc_text(ANDROID_NSC, nsc.read_text(encoding="utf-8"))
    for rel in APPLE_PLISTS:
        path = root / rel
        if not path.is_file():
            found.append(f"missing {rel}")
        else:
            found += check_apple_plist_text(rel, path.read_text(encoding="utf-8"))
    for rel, tokens in ACCOUNTS_OFF_ROUTERS:
        path = root / rel
        if not path.is_file():
            found.append(f"missing {rel}")
        else:
            found += check_router_text(rel, path.read_text(encoding="utf-8"), tokens)
    for rel, forbidden in DOOR_SURFACES:
        path = root / rel
        if not path.is_file():
            found.append(f"missing {rel}")
        else:
            found += check_door_text(rel, path.read_text(encoding="utf-8"), forbidden)
    launcher_main = root / LAUNCHER_MAIN
    if not launcher_main.is_file():
        found.append(f"missing {LAUNCHER_MAIN}")
    else:
        found += check_launcher_defaults(LAUNCHER_MAIN, launcher_main.read_text(encoding="utf-8"))
    return found


def main() -> int:
    found = run_all(ROOT)
    print(
        f"bound-server: checked {len(ACCOUNTS_OFF_ROUTERS)} routers, "
        f"{len(DOOR_SURFACES)} door surfaces, {len(PORTS_FILES)} ports, {len(HOST_FILES)} hosts"
    )
    for issue in found:
        print(issue)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
