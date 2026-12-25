#!/usr/bin/env python3
"""Server layer guard: pure domain and rule crates must stay free of I/O and shell crates.

Three assertions run on every invocation:

  metadata   `cargo metadata --locked --format-version=1` must contain every crate in
             `PURE_CRATES`, and no non-dev transitive dependency path from any pure crate
             may reach a crate in `BANNED_DEPS`.
  purity     non-test Rust source in `STRICT_PURE_CRATES` must not name ambient clock,
             filesystem, network, process, env, thread, or banned crate tokens.
  door-mint  `mint_for_door` may appear only inside `server/crates/server-domain/src/`
             and `server/crates/server-accounts/src/door.rs`.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from collections import deque
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

PURE_CRATES: tuple[str, ...] = (
    "server-domain",
    "server-rules",
    "server-help",
)

STRICT_PURE_CRATES: tuple[str, ...] = (
    "server-domain",
    "server-rules",
)

BANNED_DEPS: frozenset[str] = frozenset(
    {
        "sqlx",
        "sqlx-core",
        "sqlx-postgres",
        "reqwest",
        "tokio",
        "rusqlite",
        "rand",
        "axum",
        "tower",
        "tower-http",
        "hyper",
        "bcrypt",
        "usearch",
        "rayon",
        "moka",
        "net-guard",
        "server-accounts",
        "server-catalog",
        "server-library",
        "server-pages",
        "server-play",
        "server-api",
        "server",
    }
)

BANNED_SOURCE_PATTERNS: tuple[tuple[str, re.Pattern[str]], ...] = (
    ("SystemTime", re.compile(r"\bSystemTime\b")),
    ("Instant::now", re.compile(r"\bInstant\s*::\s*now\b")),
    ("std::fs", re.compile(r"\bstd\s*::\s*fs\b")),
    ("std::net", re.compile(r"\bstd\s*::\s*net\b")),
    ("std::process", re.compile(r"\bstd\s*::\s*process\b")),
    ("std::env", re.compile(r"\bstd\s*::\s*env\b")),
    ("std::thread", re.compile(r"\bstd\s*::\s*thread\b")),
    ("tokio::", re.compile(r"\btokio\s*::")),
    ("sqlx::", re.compile(r"\bsqlx\s*::")),
    ("reqwest::", re.compile(r"\breqwest\s*::")),
    ("rusqlite::", re.compile(r"\brusqlite\s*::")),
    ("rand::", re.compile(r"\brand\s*::")),
    ("bcrypt::", re.compile(r"\bbcrypt\s*::")),
)

CFG_TEST_RE = re.compile(r"#\[\s*cfg\s*\(\s*test\s*\)\s*\]")
DOOR_MINT_PATTERN = re.compile(r"\bmint_for_door\b")
DOOR_MINT_SCAN_ROOTS: tuple[str, ...] = ("server/crates", "tests")
DOOR_MINT_ALLOWED_PREFIX = "server/crates/server-domain/src/"
DOOR_MINT_ALLOWED_FILES: frozenset[str] = frozenset(
    {"server/crates/server-accounts/src/door.rs"}
)
SKIP_DIRS: frozenset[str] = frozenset({"target", ".git"})


def _is_ident_char(ch: str) -> bool:
    return ch.isalnum() or ch == "_"


def strip_rust_comments(text: str, *, blank_strings: bool = False) -> str:
    """Return `text` with `//` and nested `/* */` comments blanked to spaces.

    Preserves string length and every newline so line numbers stay exact.
    When `blank_strings` is True, string literal interiors are also blanked to spaces.
    """
    out: list[str] = []
    i = 0
    n = len(text)

    while i < n:
        ch = text[i]

        # Line comment: // ...
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            while i < n and text[i] != "\n":
                out.append(" ")
                i += 1
            continue

        # Nested block comment: /* ... */
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            depth = 1
            out.append("  ")
            i += 2
            while i < n and depth > 0:
                if text[i] == "/" and i + 1 < n and text[i + 1] == "*":
                    depth += 1
                    out.append("  ")
                    i += 2
                elif text[i] == "*" and i + 1 < n and text[i + 1] == "/":
                    depth -= 1
                    out.append("  ")
                    i += 2
                elif text[i] == "\n":
                    out.append("\n")
                    i += 1
                else:
                    out.append(" ")
                    i += 1
            continue

        # Raw string literal: r"...", r#"..."#, br#"..."#, cr#"..."#
        if (
            (ch == "r" or (ch in ("b", "c") and i + 1 < n and text[i + 1] == "r"))
            and (i == 0 or not _is_ident_char(text[i - 1]))
        ):
            j = i + (1 if ch == "r" else 2)
            hashes = 0
            while j < n and text[j] == "#":
                hashes += 1
                j += 1
            if j < n and text[j] == '"':
                out.append(text[i : j + 1])
                i = j + 1
                closing = '"' + ("#" * hashes)
                close_len = len(closing)
                while i < n:
                    if text.startswith(closing, i):
                        out.append(closing)
                        i += close_len
                        break
                    if text[i] == "\n":
                        out.append("\n")
                    else:
                        out.append(" " if blank_strings else text[i])
                    i += 1
                continue

        # Normal string literal: "..."
        if ch == '"':
            out.append('"')
            i += 1
            while i < n:
                if text[i] == "\\" and i + 1 < n:
                    nxt = text[i + 1]
                    if blank_strings:
                        out.append(" ")
                        out.append("\n" if nxt == "\n" else " ")
                    else:
                        out.append(text[i : i + 2])
                    i += 2
                elif text[i] == '"':
                    out.append('"')
                    i += 1
                    break
                elif text[i] == "\n":
                    out.append("\n")
                    i += 1
                else:
                    out.append(" " if blank_strings else text[i])
                    i += 1
            continue

        # Character literal (distinct from lifetimes like `'a` or `'static`)
        if ch == "'":
            if i + 1 < n and text[i + 1] == "\\":
                end = i + 2
                if end < n:
                    end += 1
                while end < n and text[end] not in ("'", "\n") and end - i <= 14:
                    end += 1
                if end < n and text[end] == "'":
                    out.append(text[i : end + 1])
                    i = end + 1
                    continue
            elif i + 2 < n and text[i + 1] not in ("\n", "'") and text[i + 2] == "'":
                out.append(text[i : i + 3])
                i += 3
                continue

        out.append(ch)
        i += 1

    return "".join(out)


def strip_cfg_test_tail(text: str) -> str:
    """Truncate Rust source at the first `#[cfg(test)]` attribute."""
    match = CFG_TEST_RE.search(text)
    if match is None:
        return text
    return text[: match.start()]


def load_metadata(root: Path = ROOT) -> dict:
    """Run `cargo metadata --locked --format-version=1` in `root`."""
    done = subprocess.run(
        ["cargo", "metadata", "--locked", "--format-version=1"],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(done.stdout)


def _non_dev_dep_ids(node: dict) -> list[str]:
    """Return dependency package IDs for `node`, skipping dev-only edges."""
    if "deps" in node:
        dep_ids: list[str] = []
        for dep in node["deps"]:
            kinds = dep.get("dep_kinds", [])
            if kinds and all(kind.get("kind") == "dev" for kind in kinds):
                continue
            dep_ids.append(dep["pkg"])
        return dep_ids
    return list(node.get("dependencies", []))


def check_metadata(
    meta: dict,
    *,
    pure_crates: tuple[str, ...] = PURE_CRATES,
    banned_deps: frozenset[str] = BANNED_DEPS,
) -> list[str]:
    """Check workspace pure crates against `banned_deps` over transitive non-dev edges."""
    packages_by_id = {pkg["id"]: pkg for pkg in meta.get("packages", [])}
    workspace_by_name = {
        packages_by_id[pid]["name"]: pid
        for pid in meta.get("workspace_members", [])
        if pid in packages_by_id
    }
    resolve = meta.get("resolve") or {}
    nodes = {node["id"]: node for node in resolve.get("nodes", [])}

    findings: list[str] = []
    for crate in pure_crates:
        if crate not in workspace_by_name:
            findings.append(f"metadata: pure crate `{crate}` is missing from workspace packages")
            continue

        root_id = workspace_by_name[crate]
        if root_id not in nodes:
            findings.append(
                f"metadata: pure crate `{crate}` is missing from cargo metadata resolve graph"
            )
            continue

        visited: set[str] = {root_id}
        queue: deque[tuple[str, tuple[str, ...]]] = deque([(root_id, (crate,))])
        banned_paths: dict[str, tuple[str, ...]] = {}

        while queue:
            curr_id, path = queue.popleft()
            node = nodes.get(curr_id)
            if node is None:
                continue
            dep_ids = sorted(
                _non_dev_dep_ids(node),
                key=lambda pid: (packages_by_id.get(pid, {}).get("name", pid), pid),
            )
            for dep_id in dep_ids:
                if dep_id in visited:
                    continue
                visited.add(dep_id)
                dep_name = packages_by_id.get(dep_id, {}).get("name", dep_id)
                next_path = path + (dep_name,)
                if dep_name in banned_deps and dep_name not in banned_paths:
                    banned_paths[dep_name] = next_path
                queue.append((dep_id, next_path))

        for banned_name in sorted(banned_paths):
            chain = " -> ".join(banned_paths[banned_name])
            findings.append(
                f"metadata: pure crate `{crate}` reaches banned dependency `{banned_name}`: {chain}"
            )

    return findings


def scan_pure_source(text: str, rel_path: str) -> list[str]:
    """Scan a single pure crate source file for forbidden ambient/I/O/shell tokens."""
    cleaned = strip_cfg_test_tail(strip_rust_comments(text, blank_strings=True))
    findings: list[str] = []
    for label, pattern in BANNED_SOURCE_PATTERNS:
        for match in pattern.finditer(cleaned):
            line = cleaned[: match.start()].count("\n") + 1
            findings.append(
                f"purity: {rel_path}:{line}: forbidden token `{label}`: {match.group(0)}"
            )
    return findings


def check_source_purity(
    root: Path = ROOT,
    *,
    crates: tuple[str, ...] = STRICT_PURE_CRATES,
) -> tuple[list[str], int]:
    """Scan every `.rs` file under `<crate>/src/` for every crate in `crates`."""
    findings: list[str] = []
    scanned = 0
    for crate in crates:
        src_rel = f"server/crates/{crate}/src"
        src_dir = root / src_rel
        if not src_dir.is_dir():
            findings.append(f"purity: {crate}: missing source directory `{src_rel}`")
            continue
        rs_files = sorted(
            path
            for path in src_dir.rglob("*.rs")
            if path.is_file()
            and not SKIP_DIRS.intersection(path.relative_to(src_dir).parts[:-1])
        )
        if not rs_files:
            findings.append(f"purity: {crate}: no `.rs` files under `{src_rel}`")
            continue
        for path in rs_files:
            scanned += 1
            rel_posix = path.relative_to(root).as_posix()
            findings.extend(scan_pure_source(path.read_text("utf-8"), rel_posix))
    return findings, scanned


def is_door_mint_allowed(rel_posix: str) -> bool:
    """Return True when `rel_posix` is permitted to mention `mint_for_door`."""
    return (
        rel_posix.startswith(DOOR_MINT_ALLOWED_PREFIX)
        or rel_posix in DOOR_MINT_ALLOWED_FILES
    )


def check_door_mint(root: Path = ROOT) -> tuple[list[str], int]:
    """Scan all `.rs` files under `server/crates/` and `tests/` for `mint_for_door`."""
    findings: list[str] = []
    scanned = 0
    for scan_rel in DOOR_MINT_SCAN_ROOTS:
        scan_dir = root / scan_rel
        if not scan_dir.is_dir():
            findings.append(f"door-mint: missing directory `{scan_rel}`")
            continue
        rs_files = sorted(
            path
            for path in scan_dir.rglob("*.rs")
            if path.is_file()
            and not SKIP_DIRS.intersection(path.relative_to(scan_dir).parts[:-1])
        )
        for path in rs_files:
            scanned += 1
            rel_posix = path.relative_to(root).as_posix()
            if is_door_mint_allowed(rel_posix):
                continue
            raw = path.read_text("utf-8")
            if "mint_for_door" not in raw:
                continue
            cleaned = strip_rust_comments(raw, blank_strings=False)
            for match in DOOR_MINT_PATTERN.finditer(cleaned):
                line = cleaned[: match.start()].count("\n") + 1
                findings.append(
                    f"door-mint: {rel_posix}:{line}: `mint_for_door` is only allowed in "
                    f"`{DOOR_MINT_ALLOWED_PREFIX}` and `server/crates/server-accounts/src/door.rs`"
                )
    return findings, scanned


def main(root: Path = ROOT) -> int:
    try:
        meta = load_metadata(root)
    except subprocess.CalledProcessError as exc:
        print(f"layers: failed to run cargo metadata (exit {exc.returncode})")
        if exc.stderr:
            print(exc.stderr.rstrip())
        return 1

    meta_findings = check_metadata(meta)
    purity_findings, purity_files = check_source_purity(root)
    door_findings, door_files = check_door_mint(root)
    findings = meta_findings + purity_findings + door_findings

    print(
        f"layers: checked {len(PURE_CRATES)} pure crates in cargo metadata, "
        f"{purity_files} pure source files, {door_files} rust files for door-mint guard "
        f"({len(findings)} findings)"
    )
    for line in findings:
        print(line)
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
