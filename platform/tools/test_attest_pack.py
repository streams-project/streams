#!/usr/bin/env python3
"""Unit tests for platform/tools/attest_pack.py."""

from __future__ import annotations

import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import attest_pack  # noqa: E402


def make_pack(
    root: Path,
    name: str,
    *,
    cargo_toml: str | None = None,
    cargo_lock: str | None = None,
    src_files: dict[str, str] | None = None,
    pack_json: dict | None = None,
    release_binary_bytes: bytes | None = None,
) -> Path:
    pack_dir = root / name
    (pack_dir / "src").mkdir(parents=True, exist_ok=True)
    if cargo_toml is not None:
        (pack_dir / "Cargo.toml").write_text(cargo_toml, encoding="utf-8")
    if cargo_lock is not None:
        (pack_dir / "Cargo.lock").write_text(cargo_lock, encoding="utf-8")
    if src_files is not None:
        for rel, content in src_files.items():
            target = pack_dir / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(content, encoding="utf-8")
    if pack_json is not None:
        (pack_dir / "pack.json").write_text(json.dumps(pack_json, indent=2), encoding="utf-8")
    if release_binary_bytes is not None:
        bin_path = pack_dir / "target" / "release" / name
        bin_path.parent.mkdir(parents=True, exist_ok=True)
        bin_path.write_bytes(release_binary_bytes)
    return pack_dir


DEFAULT_CARGO_TOML = """\
[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[dependencies]
finder-service = {{ path = "../../finder/service" }}
net-guard = {{ path = "../../platform/base/net-guard" }}
"""

DEFAULT_CARGO_LOCK = """\
[[package]]
name = "net-guard"
version = "0.0.0"
"""

DEFAULT_GUARDED_SRC = {
    "src/lib.rs": """\
use net_guard::Guard;

pub fn build_guard() -> Guard {
    unimplemented!()
}

#[cfg(test)]
mod tests {
    // Comment mentioning reqwest::Client::new should be ignored.
    fn helper() {
        let _ = "tokio::net::TcpStream";
    }
}
""",
    "src/main.rs": """\
fn main() {
    let _g = crate::build_guard();
}
""",
}

DEFAULT_PACK_JSON = {
    "schema_version": 1,
    "security_tier": "guarded",
    "net_guard": True,
}


class AttestPackTests(unittest.TestCase):
    def test_clean_guarded_pack_passes_and_write_manifest_records_digest(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            binary_bytes = b"fake-elf-or-macho-binary-content"
            expected_sha = hashlib.sha256(binary_bytes).hexdigest()
            pack = make_pack(
                root,
                "clean-pack",
                cargo_toml=DEFAULT_CARGO_TOML.format(name="clean-pack"),
                cargo_lock=DEFAULT_CARGO_LOCK,
                src_files=DEFAULT_GUARDED_SRC,
                pack_json=DEFAULT_PACK_JSON,
                release_binary_bytes=binary_bytes,
            )

            res = attest_pack.attest_pack(pack, write_manifest=True)
            self.assertTrue(res.passed, msg=f"errors={res.errors}")
            self.assertEqual(res.binary_sha256, expected_sha)

            manifest = json.loads((pack / "pack.json").read_text(encoding="utf-8"))
            self.assertEqual(manifest["binary_sha256"], expected_sha)
            self.assertEqual(manifest["attestation_scope"], attest_pack.ATTESTATION_SCOPE)
            self.assertIn("attested_at", manifest)

            # Re-verifying with recorded binary_sha256 must pass.
            recheck = attest_pack.attest_pack(pack)
            self.assertTrue(recheck.passed, msg=f"errors={recheck.errors}")

    def test_unguarded_reqwest_client_new_fails_closed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            bad_src = dict(DEFAULT_GUARDED_SRC)
            bad_src["src/leak.rs"] = """\
pub fn raw_fetch() {
    let _c = reqwest::Client::new();
}
"""
            pack = make_pack(
                root,
                "leaky-pack",
                cargo_toml=DEFAULT_CARGO_TOML.format(name="leaky-pack"),
                cargo_lock=DEFAULT_CARGO_LOCK,
                src_files=bad_src,
                pack_json=DEFAULT_PACK_JSON,
            )

            res = attest_pack.attest_pack(pack)
            self.assertFalse(res.passed)
            self.assertTrue(any("reqwest::Client::new" in e for e in res.errors), res.errors)

    def test_missing_net_guard_in_cargo_lock_fails_closed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            pack = make_pack(
                root,
                "nolock-pack",
                cargo_toml=DEFAULT_CARGO_TOML.format(name="nolock-pack"),
                cargo_lock='[[package]]\nname = "serde"\nversion = "1.0.0"\n',
                src_files=DEFAULT_GUARDED_SRC,
                pack_json=DEFAULT_PACK_JSON,
            )

            res = attest_pack.attest_pack(pack)
            self.assertFalse(res.passed)
            self.assertTrue(any("Cargo.lock" in e for e in res.errors), res.errors)

    def test_binary_digest_mismatch_fails_closed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            manifest = dict(DEFAULT_PACK_JSON)
            manifest["binary_sha256"] = "0" * 64
            pack = make_pack(
                root,
                "tampered-bin",
                cargo_toml=DEFAULT_CARGO_TOML.format(name="tampered-bin"),
                cargo_lock=DEFAULT_CARGO_LOCK,
                src_files=DEFAULT_GUARDED_SRC,
                pack_json=manifest,
                release_binary_bytes=b"different-binary-bytes",
            )

            res = attest_pack.attest_pack(pack)
            self.assertFalse(res.passed)
            self.assertTrue(any("binary_sha256 mismatch" in e for e in res.errors), res.errors)

    def test_external_cfg_test_module_is_excluded_from_scan(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = {
                "src/main.rs": """\
use net_guard::Guard;
#[cfg(test)]
mod tests;
fn main() { let _: Option<Guard> = None; }
""",
                "src/tests.rs": """\
use tokio::net::TcpStream;
async fn mock() { let _ = TcpStream::connect("127.0.0.1:0").await; }
""",
            }
            pack = make_pack(
                root,
                "external-test-pack",
                cargo_toml=DEFAULT_CARGO_TOML.format(name="external-test-pack"),
                cargo_lock=DEFAULT_CARGO_LOCK,
                src_files=src,
                pack_json=DEFAULT_PACK_JSON,
            )
            res = attest_pack.attest_pack(pack)
            self.assertTrue(res.passed, msg=f"errors={res.errors}")


if __name__ == "__main__":
    unittest.main()
