#!/usr/bin/env python3
"""Unit tests for platform/tools/diff_router.py."""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import diff_router  # noqa: E402


def sample_graph() -> diff_router.WorkspaceGraph:
    g = diff_router.WorkspaceGraph()
    g.crate_dirs = {
        "platform/base/net-guard": "net-guard",
        "finder/service": "finder-service",
        "finder/open-films": "finder-open-films",
        "server/crates/server-play": "server-play",
        "server/crates/server-api": "server-api",
        "server/crates/server": "server",
        "platform/core": "core",
        "platform/offline": "offline",
        "platform/bridges/wasm": "bridge-wasm",
    }
    g.all_crates = set(g.crate_dirs.values())
    g.reverse_deps = defaultdict(
        set,
        {
            "net-guard": {"finder-service", "server-play"},
            "finder-service": {"finder-open-films"},
            "server-play": {"server-api"},
            "server-api": {"server"},
            "core": {"offline", "bridge-wasm"},
        },
    )
    return g


class DiffRouterTests(unittest.TestCase):
    def test_transitive_rust_closure(self) -> None:
        plan = diff_router.compute_plan(["finder/service/src/cache.rs"], sample_graph())
        self.assertFalse(plan["force_full"])
        self.assertEqual(plan["rust_seed_crates"], ["finder-service"])
        self.assertEqual(plan["rust_affected_crates"], ["finder-open-films", "finder-service"])
        self.assertEqual(plan["parts"], [])

    def test_build_rs_triggers_crate_and_dependents(self) -> None:
        plan = diff_router.compute_plan(["finder/service/build.rs"], sample_graph())
        self.assertFalse(plan["force_full"])
        self.assertEqual(plan["rust_affected_crates"], ["finder-open-films", "finder-service"])

    def test_wasm_crate_change_adds_wasm_part(self) -> None:
        plan = diff_router.compute_plan(["platform/core/src/player.rs"], sample_graph())
        self.assertFalse(plan["force_full"])
        self.assertEqual(plan["rust_affected_crates"], ["bridge-wasm", "core", "offline"])
        self.assertIn("wasm", plan["parts"])

    def test_contract_and_root_cargo_force_full(self) -> None:
        for trigger in [
            "platform/contract/src/finder.rs",
            "platform/contract-proto/proto/contract/v1/finder.proto",
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
            "check",
            "platform/tools/parts.sh",
        ]:
            plan = diff_router.compute_plan([trigger], sample_graph())
            self.assertTrue(plan["force_full"], msg=f"{trigger} should force full")
            self.assertEqual(plan["rust_affected_crates"], "ALL")
            self.assertEqual(plan["parts"], diff_router.ALL_PARTS)

    def test_android_only_apple_only_and_doc_only_isolation(self) -> None:
        android_plan = diff_router.compute_plan(["apps/android/app/src/Main.kt"], sample_graph())
        self.assertFalse(android_plan["force_full"])
        self.assertEqual(android_plan["parts"], ["android"])
        self.assertEqual(android_plan["rust_affected_crates"], [])

        apple_plan = diff_router.compute_plan(["apps/apple/App/App.swift"], sample_graph())
        self.assertFalse(apple_plan["force_full"])
        self.assertEqual(apple_plan["parts"], ["apple"])
        self.assertEqual(apple_plan["rust_affected_crates"], [])

        doc_plan = diff_router.compute_plan(["README.md", "docs/notes.md"], sample_graph())
        self.assertFalse(doc_plan["force_full"])
        self.assertEqual(doc_plan["parts"], [])
        self.assertEqual(doc_plan["rust_affected_crates"], [])
        self.assertIn("platform/tools/check_layers.py", doc_plan["fast_guards"])

    def test_collect_changed_files_includes_untracked(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            subprocess.run(["git", "config", "user.email", "test@example.com"], cwd=root, check=True)
            subprocess.run(["git", "config", "user.name", "Test"], cwd=root, check=True)
            (root / "tracked.txt").write_text("v1\n")
            subprocess.run(["git", "add", "tracked.txt"], cwd=root, check=True)
            subprocess.run(["git", "commit", "-q", "-m", "init"], cwd=root, check=True)

            (root / "tracked.txt").write_text("v2\n")
            (root / "untracked.rs").write_text("fn main() {}\n")
            changed = diff_router.collect_changed_files(root)
            self.assertEqual(changed, ["tracked.txt", "untracked.rs"])


if __name__ == "__main__":
    unittest.main()
