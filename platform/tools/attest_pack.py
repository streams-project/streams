#!/usr/bin/env python3
"""Independent static security attestation for Streams Finder packs.

Verifies that a pack under `packs/<name>/`:
  1. Declares `net-guard` or `finder-service` in `[dependencies]` (and no raw HTTP client crates)
     and actually links `net-guard` in `Cargo.lock`.
  2. Contains zero forbidden unguarded network APIs (`reqwest::Client`,
     `danger_accept_invalid_certs`, `std::net::TcpStream`, `tokio::net::TcpStream`, `ureq::`,
     `hyper::Client`) in non-test Rust source, and references `Guard`.
  3. Carries a valid `pack.json` (`schema_version == 1`, `security_tier == "guarded"`,
     `net_guard == true`), and if `binary_sha256` is present in `pack.json`, matches the
     SHA-256 of the built `target/release/<bin>` binary.

Scope notice: `attestation_scope = "static_source_lockfile_and_binary_digest"` checks static
source, Cargo manifests/lockfile, and binary digest only; it is NOT runtime sandboxing or a
cryptographic signature proof.
"""

from __future__ import annotations

import argparse
import dataclasses
import datetime
import hashlib
import json
import re
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
ATTESTATION_SCOPE = "static_source_lockfile_and_binary_digest"

FORBIDDEN_CRATES: tuple[str, ...] = (
    "reqwest",
    "ureq",
    "hyper",
    "isahc",
    "surf",
    "awc",
)

FORBIDDEN_SOURCE_PATTERNS: tuple[tuple[str, re.Pattern[str]], ...] = (
    ("reqwest::Client::new", re.compile(r"\breqwest\s*::\s*Client\s*::\s*new\b")),
    ("reqwest::Client::builder", re.compile(r"\breqwest\s*::\s*Client\s*::\s*builder\b")),
    ("reqwest::Client", re.compile(r"\breqwest\s*::\s*Client\b")),
    ("danger_accept_invalid_certs", re.compile(r"\bdanger_accept_invalid_certs\b")),
    ("std::net::TcpStream", re.compile(r"\bstd\s*::\s*net\s*::\s*TcpStream\b")),
    ("tokio::net::TcpStream", re.compile(r"\btokio\s*::\s*net\s*::\s*TcpStream\b")),
    ("ureq::", re.compile(r"\bureq\s*::")),
    ("hyper::Client", re.compile(r"\bhyper\s*::\s*Client\b")),
)

GUARD_REFERENCE_RE = re.compile(r"\b(?:net_guard|build_guard|Guard)\b")
CFG_TEST_RE = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
MOD_DECL_RE = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)\s*;")


@dataclasses.dataclass
class AttestationResult:
    pack_name: str
    pack_dir: Path
    passed: bool
    errors: list[str]
    warnings: list[str]
    binary_path: Path | None
    binary_sha256: str | None
    attested_at: str

    def to_dict(self) -> dict[str, Any]:
        return {
            "pack": self.pack_name,
            "pack_dir": str(self.pack_dir),
            "passed": self.passed,
            "errors": self.errors,
            "warnings": self.warnings,
            "binary_path": str(self.binary_path) if self.binary_path else None,
            "binary_sha256": self.binary_sha256,
            "attested_at": self.attested_at,
            "attestation_scope": ATTESTATION_SCOPE,
        }


def parse_cargo_toml(cargo_toml: Path) -> tuple[str | None, list[str], dict[str, str]]:
    """Extract package name, binary names, and non-dev `[dependencies]` keys."""
    pkg_name: str | None = None
    bin_names: list[str] = []
    deps: dict[str, str] = {}
    section = ""

    for raw_line in cargo_toml.read_text(encoding="utf-8", errors="replace").splitlines():
        line = raw_line.split("#", 1)[0].strip()
        if not line:
            continue
        if line.startswith("["):
            section = line.strip("[] ").lower()
            continue
        if "=" not in line:
            continue
        key, val = [part.strip() for part in line.split("=", 1)]
        if section == "package" and key == "name":
            pkg_name = val.strip('"\'')
        elif section == "[bin]" or section == "bin":
            if key == "name":
                bin_names.append(val.strip('"\''))
        elif section == "dependencies":
            deps[key] = val

    return pkg_name, bin_names, deps


def lockfile_has_net_guard(cargo_lock: Path) -> bool:
    """Verify `Cargo.lock` resolves the `net-guard` package."""
    if not cargo_lock.is_file():
        return False
    text = cargo_lock.read_text(encoding="utf-8", errors="replace")
    return bool(re.search(r'(?m)^name\s*=\s*"net-guard"\s*$', text))


def strip_comments_preserving_lines(text: str) -> str:
    """Replace Rust line and nested block comments with spaces while preserving line numbers."""
    out: list[str] = []
    i = 0
    n = len(text)
    in_string = False
    raw_hashes: int | None = None
    block_depth = 0

    while i < n:
        ch = text[i]

        if block_depth > 0:
            if text.startswith("/*", i):
                block_depth += 1
                out.append("  ")
                i += 2
            elif text.startswith("*/", i):
                block_depth -= 1
                out.append("  ")
                i += 2
            elif ch == "\n":
                out.append("\n")
                i += 1
            else:
                out.append(" ")
                i += 1
            continue

        if raw_hashes is not None:
            if ch == '"':
                end_hashes = 0
                j = i + 1
                while j < n and text[j] == "#" and end_hashes < raw_hashes:
                    end_hashes += 1
                    j += 1
                if end_hashes == raw_hashes:
                    out.append(text[i:j])
                    i = j
                    raw_hashes = None
                    continue
            out.append(ch)
            i += 1
            continue

        if in_string:
            if ch == "\\" and i + 1 < n:
                out.append(text[i : i + 2])
                i += 2
                continue
            if ch == '"':
                in_string = False
            out.append(ch)
            i += 1
            continue

        # Raw string literal: r"..." or r#"..."# (not preceded by identifier char)
        if ch == "r" and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            j = i + 1
            while j < n and text[j] == "#":
                j += 1
            if j < n and text[j] == '"':
                raw_hashes = j - (i + 1)
                out.append(text[i : j + 1])
                i = j + 1
                continue

        if ch == '"':
            in_string = True
            out.append(ch)
            i += 1
            continue

        if text.startswith("//", i):
            while i < n and text[i] != "\n":
                out.append(" ")
                i += 1
            continue

        if text.startswith("/*", i):
            block_depth = 1
            out.append("  ")
            i += 2
            continue

        out.append(ch)
        i += 1

    return "".join(out)


def strip_cfg_test_items(code: str) -> tuple[str, set[str]]:
    """Remove `#[cfg(test)]` blocks while preserving line numbers; return external test mod names."""
    external_test_mods: set[str] = set()
    out: list[str] = []
    i = 0
    n = len(code)

    while i < n:
        match = CFG_TEST_RE.search(code, i)
        if not match:
            out.append(code[i:])
            break

        out.append(code[i : match.start()])
        j = match.end()

        # Skip optional additional attributes like #[allow(...)] before the item.
        while True:
            while j < n and code[j].isspace():
                out.append("\n" if code[j] == "\n" else " ")
                j += 1
            if j < n and code[j] == "#":
                # Skip attribute #[...]
                bracket_depth = 0
                while j < n:
                    if code[j] == "[":
                        bracket_depth += 1
                    elif code[j] == "]":
                        bracket_depth -= 1
                        out.append(" ")
                        j += 1
                        if bracket_depth <= 0:
                            break
                        continue
                    out.append("\n" if code[j] == "\n" else " ")
                    j += 1
                continue
            break

        # Check for external `mod foo;`
        mod_match = MOD_DECL_RE.match(code[j:])
        if mod_match:
            external_test_mods.add(mod_match.group(1))
            end = j + mod_match.end()
            out.append("".join("\n" if c == "\n" else " " for c in code[j:end]))
            i = end
            continue

        # Otherwise advance to `{ ... }` or `;` of the gated item.
        brace_depth = 0
        seen_brace = False
        in_str = False
        while j < n:
            ch = code[j]
            out.append("\n" if ch == "\n" else " ")
            if in_str:
                if ch == "\\" and j + 1 < n:
                    j += 2
                    out.append(" ")
                    continue
                if ch == '"':
                    in_str = False
                j += 1
                continue
            if ch == '"':
                in_str = True
                j += 1
                continue
            if ch == "{":
                brace_depth += 1
                seen_brace = True
            elif ch == "}":
                if seen_brace:
                    brace_depth -= 1
                    if brace_depth <= 0:
                        j += 1
                        break
            elif ch == ";" and not seen_brace:
                j += 1
                break
            j += 1
        i = j

    return "".join(out), external_test_mods


def collect_pack_rust_files(pack_dir: Path) -> list[Path]:
    """Return `.rs` files inside `pack_dir`, excluding `target/` and integration `tests/`."""
    files: list[Path] = []
    for path in sorted(pack_dir.rglob("*.rs")):
        rel = path.relative_to(pack_dir)
        parts = rel.parts
        if any(p in ("target", "tests", ".git") for p in parts):
            continue
        files.append(path)
    return files


def scan_pack_sources(pack_dir: Path) -> tuple[list[str], bool]:
    """Scan non-test Rust sources for forbidden unguarded APIs and `Guard` usage."""
    rs_files = collect_pack_rust_files(pack_dir)
    if not rs_files:
        return ["no Rust source files found"], False

    # Pass 1: discover all external `#[cfg(test)] mod <name>;` declarations.
    cleaned_by_file: dict[Path, str] = {}
    excluded_files: set[Path] = set()
    for path in rs_files:
        raw = path.read_text(encoding="utf-8", errors="replace")
        no_comments = strip_comments_preserving_lines(raw)
        non_test, ext_mods = strip_cfg_test_items(no_comments)
        cleaned_by_file[path] = non_test
        for mod_name in ext_mods:
            excluded_files.add(path.parent / f"{mod_name}.rs")
            excluded_files.add(path.parent / mod_name / "mod.rs")

    # Pass 2: check remaining non-test files.
    findings: list[str] = []
    saw_guard = False
    for path, content in cleaned_by_file.items():
        if path in excluded_files:
            continue
        rel = path.relative_to(pack_dir)
        if GUARD_REFERENCE_RE.search(content):
            saw_guard = True
        for lineno, line in enumerate(content.splitlines(), start=1):
            for label, pat in FORBIDDEN_SOURCE_PATTERNS:
                if pat.search(line):
                    findings.append(f"forbidden unguarded network API `{label}` at {rel}:{lineno}")

    return findings, saw_guard


def locate_release_binary(pack_dir: Path, pkg_name: str | None, bin_names: list[str]) -> Path | None:
    """Locate `target/release/<bin>` if built."""
    candidates: list[str] = []
    candidates.extend(bin_names)
    if pkg_name:
        candidates.append(pkg_name)
    candidates.append(pack_dir.name)
    for name in candidates:
        candidate = pack_dir / "target" / "release" / name
        if candidate.is_file():
            return candidate
    return None


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while chunk := f.read(65536):
            h.update(chunk)
    return h.hexdigest()


def attest_pack(pack_dir: Path, write_manifest: bool = False) -> AttestationResult:
    pack_dir = pack_dir.resolve()
    pack_name = pack_dir.name
    errors: list[str] = []
    warnings: list[str] = []
    now_iso = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    if not pack_dir.is_dir():
        return AttestationResult(
            pack_name=pack_name,
            pack_dir=pack_dir,
            passed=False,
            errors=[f"pack directory does not exist: {pack_dir}"],
            warnings=[],
            binary_path=None,
            binary_sha256=None,
            attested_at=now_iso,
        )

    # 1. Cargo.toml checks
    cargo_toml = pack_dir / "Cargo.toml"
    pkg_name: str | None = None
    bin_names: list[str] = []
    if not cargo_toml.is_file():
        errors.append("missing Cargo.toml")
    else:
        pkg_name, bin_names, deps = parse_cargo_toml(cargo_toml)
        if "net-guard" not in deps and "finder-service" not in deps:
            errors.append("Cargo.toml [dependencies] must declare `net-guard` or `finder-service`")
        for bad in FORBIDDEN_CRATES:
            if bad in deps:
                errors.append(f"Cargo.toml [dependencies] declares forbidden raw HTTP client crate `{bad}`")

    # 2. Cargo.lock check
    cargo_lock = pack_dir / "Cargo.lock"
    if not lockfile_has_net_guard(cargo_lock):
        errors.append("Cargo.lock missing or does not link `net-guard`")

    # 3. Non-test Rust source scan
    source_findings, saw_guard = scan_pack_sources(pack_dir)
    errors.extend(source_findings)
    if not saw_guard:
        errors.append("non-test Rust source does not reference `Guard` / `net_guard` / `build_guard`")

    # 4. Binary SHA-256 calculation
    binary_path = locate_release_binary(pack_dir, pkg_name, bin_names)
    actual_sha256 = sha256_file(binary_path) if binary_path else None
    if not binary_path:
        warnings.append("release binary not built under target/release/")

    # 5. pack.json validation (and optional manifest write if non-manifest checks pass)
    manifest_path = pack_dir / "pack.json"
    if write_manifest:
        if errors:
            errors.append("refusing --write-manifest because static/lockfile checks failed")
        else:
            existing: dict[str, Any] = {}
            if manifest_path.is_file():
                try:
                    loaded = json.loads(manifest_path.read_text(encoding="utf-8"))
                    if isinstance(loaded, dict):
                        existing = loaded
                except json.JSONDecodeError:
                    existing = {}
            existing.update(
                {
                    "schema_version": 1,
                    "security_tier": "guarded",
                    "net_guard": True,
                    "binary_sha256": actual_sha256,
                    "attested_at": now_iso,
                    "attestation_scope": ATTESTATION_SCOPE,
                }
            )
            manifest_path.write_text(json.dumps(existing, indent=2) + "\n", encoding="utf-8")

    if not manifest_path.is_file():
        errors.append("missing pack.json security manifest")
    else:
        try:
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            errors.append(f"invalid pack.json: {exc}")
            manifest = None
        if isinstance(manifest, dict):
            if manifest.get("schema_version") != 1:
                errors.append(f"pack.json schema_version must be 1 (got {manifest.get('schema_version')!r})")
            if manifest.get("security_tier") != "guarded":
                errors.append(
                    f"pack.json security_tier must be 'guarded' (got {manifest.get('security_tier')!r})"
                )
            if manifest.get("net_guard") is not True:
                errors.append(f"pack.json net_guard must be true (got {manifest.get('net_guard')!r})")
            recorded_sha = manifest.get("binary_sha256")
            if recorded_sha is not None:
                if not isinstance(recorded_sha, str) or not recorded_sha:
                    errors.append("pack.json binary_sha256 must be a non-empty hex string when present")
                elif actual_sha256 is None:
                    errors.append(
                        f"pack.json records binary_sha256={recorded_sha}, but release binary is missing"
                    )
                elif actual_sha256 != recorded_sha:
                    errors.append(
                        f"binary_sha256 mismatch: manifest={recorded_sha}, actual={actual_sha256}"
                    )
        elif manifest is not None:
            errors.append("pack.json root must be a JSON object")

    return AttestationResult(
        pack_name=pack_name,
        pack_dir=pack_dir,
        passed=not errors,
        errors=errors,
        warnings=warnings,
        binary_path=binary_path,
        binary_sha256=actual_sha256,
        attested_at=now_iso,
    )


def discover_pack_dirs(packs_root: Path) -> list[Path]:
    if not packs_root.is_dir():
        return []
    return sorted(p for p in packs_root.iterdir() if p.is_dir() and not p.name.startswith("."))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Static source, lockfile, manifest, and binary digest attestation for Finder packs."
    )
    target_group = parser.add_mutually_exclusive_group(required=True)
    target_group.add_argument("--pack", type=Path, help="Path to a single pack directory.")
    target_group.add_argument(
        "--verify-all",
        action="store_true",
        help="Verify every pack directory under packs/.",
    )
    parser.add_argument(
        "--packs-root",
        type=Path,
        default=ROOT / "packs",
        help="Root directory containing pack subdirectories (default: <repo>/packs).",
    )
    parser.add_argument(
        "--write-manifest",
        action="store_true",
        help="Write/update pack.json with attestation metadata & binary_sha256 if checks pass.",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        dest="json_output",
        help="Emit JSON attestation report.",
    )
    args = parser.parse_args(argv)

    if args.pack is not None:
        pack_dirs = [args.pack]
    else:
        pack_dirs = discover_pack_dirs(args.packs_root)
        if not pack_dirs:
            print(f"error: no pack directories found under {args.packs_root}", file=sys.stderr)
            return 2

    results = [attest_pack(p, write_manifest=args.write_manifest) for p in pack_dirs]
    all_passed = all(r.passed for r in results)

    if args.json_output:
        payload = {
            "all_passed": all_passed,
            "attestation_scope": ATTESTATION_SCOPE,
            "results": [r.to_dict() for r in results],
        }
        print(json.dumps(payload, indent=2))
    else:
        for r in results:
            status = "PASS" if r.passed else "FAIL"
            sha_info = f"sha256={r.binary_sha256[:12]}..." if r.binary_sha256 else "no-binary"
            print(f"[{status}] {r.pack_name} ({sha_info})")
            for w in r.warnings:
                print(f"  warn: {w}")
            for e in r.errors:
                print(f"  error: {e}")

    return 0 if all_passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
