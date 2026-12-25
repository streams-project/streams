#!/usr/bin/env python3
"""Unit tests for platform/tools/diff_router.py."""

from __future__ import annotations

import io
import subprocess
import sys
import tempfile
import unittest
from collections import defaultdict
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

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
        "platform/games/host": "game-host",
        "server/crates/server-domain": "server-domain",
        "server/crates/server-rules": "server-rules",
        "apps/desktop": "desktop",
        "apps/web": "web",
        "launcher": "launcher",
        "tests/wired": "wired",
    }
    g.all_crates = set(g.crate_dirs.values())
    g.reverse_deps = defaultdict(
        set,
        {
            "net-guard": {"finder-service", "server-play"},
            "finder-service": {"finder-open-films"},
            "server-domain": {"server-rules", "server-api"},
            "server-rules": {"server-play"},
            "server-play": {"server-api"},
            "server-api": {"server", "wired"},
            "core": {"offline", "bridge-wasm"},
        },
    )
    return g


class DiffRouterTests(unittest.TestCase):
    def test_transitive_rust_closure(self) -> None:
        plan = diff_router.compute_plan(["finder/service/src/cache.rs"], sample_graph())
        self.assertFalse(plan["force_full"])
        self.assertEqual(plan["rust_tier"], "rust-wired")
        self.assertTrue(plan["include_wired"])
        self.assertEqual(plan["rust_seed_crates"], ["finder-service"])
        self.assertEqual(plan["rust_affected_crates"], ["finder-open-films", "finder-service", "wired"])
        self.assertEqual(plan["parts"], [])

    def test_pure_crates_without_wired_dependents_run_rust_unit(self) -> None:
        for path in [
            "platform/core/src/player.rs",
            "platform/offline/src/downloads.rs",
            "platform/games/host/src/v2.rs",
        ]:
            plan = diff_router.compute_plan([path], sample_graph())
            self.assertFalse(plan["force_full"], msg=path)
            self.assertEqual(plan["rust_tier"], "rust-unit", msg=path)
            self.assertFalse(plan["include_wired"], msg=path)
            self.assertNotIn("wired", plan["rust_affected_crates"], msg=path)

    def test_pure_changes_include_all_transitive_boundary_and_wired_consumers(self) -> None:
        plan = diff_router.compute_plan(["platform/base/net-guard/src/lib.rs"], sample_graph())
        self.assertEqual(plan["rust_tier"], "rust-wired")
        self.assertTrue(plan["include_wired"])
        self.assertEqual(
            plan["rust_affected_crates"],
            ["finder-open-films", "finder-service", "net-guard", "server", "server-api", "server-play", "wired"],
        )

    def test_selected_rust_package_tests_are_not_limited_to_libraries(self) -> None:
        plan = diff_router.compute_plan(["platform/offline/tests/downloads.rs"], sample_graph())
        with patch.object(diff_router.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as run:
            with redirect_stdout(io.StringIO()):
                self.assertEqual(diff_router.execute_plan(plan), 0)

        cargo = [call.args[0] for call in run.call_args_list if call.args[0][0] == "cargo"]
        self.assertEqual(cargo, [
            ["cargo", "fmt", "-p", "offline", "--", "--check"],
            ["cargo", "clippy", "--locked", "-p", "offline", "--all-targets", "--", "-D", "warnings"],
            ["cargo", "test", "--locked", "-p", "offline", "--no-fail-fast"],
        ])

    def test_boundary_io_edits_trigger_rust_wired(self) -> None:
        for path in [
            "server/crates/server-api/src/router.rs",
            "server/migrations/0002_wave6.sql",
            "finder/service/src/cache.rs",
            "launcher/src/main.rs",
            "tests/wired/src/lib.rs",
        ]:
            plan = diff_router.compute_plan([path], sample_graph())
            self.assertFalse(plan["force_full"], msg=path)
            self.assertEqual(plan["rust_tier"], "rust-wired", msg=path)
            self.assertTrue(plan["include_wired"], msg=path)
            self.assertIn("wired", plan["rust_affected_crates"], msg=path)

    def test_build_rs_triggers_crate_and_dependents(self) -> None:
        plan = diff_router.compute_plan(["finder/service/build.rs"], sample_graph())
        self.assertFalse(plan["force_full"])
        self.assertEqual(plan["rust_affected_crates"], ["finder-open-films", "finder-service", "wired"])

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
            "platform/games/host/Cargo.toml",
            ".cargo/config.toml",
            ".github/workflows/check.yml",
            "unknown/input.txt",
            "platform/games/samples/unmapped/src/lib.rs",
        ]:
            plan = diff_router.compute_plan([trigger], sample_graph())
            self.assertTrue(plan["force_full"], msg=f"{trigger} should force full")
            self.assertEqual(plan["rust_affected_crates"], "ALL")
            self.assertEqual(plan["parts"], diff_router.ALL_PARTS)

    def test_android_only_apple_only_and_doc_only_isolation(self) -> None:
        android_plan = diff_router.compute_plan(["apps/android/app/src/Main.kt"], sample_graph())
        self.assertFalse(android_plan["force_full"])
        self.assertEqual(android_plan["parts"], ["guards", "surfaces", "android"])
        self.assertEqual(android_plan["rust_affected_crates"], [])

        apple_plan = diff_router.compute_plan(["apps/apple/App/App.swift"], sample_graph())
        self.assertFalse(apple_plan["force_full"])
        self.assertEqual(apple_plan["parts"], ["guards", "apple"])
        self.assertEqual(apple_plan["rust_affected_crates"], [])

        doc_plan = diff_router.compute_plan(["README.md", "docs/notes.md"], sample_graph())
        self.assertFalse(doc_plan["force_full"])
        self.assertEqual(doc_plan["parts"], [])
        self.assertEqual(doc_plan["rust_affected_crates"], [])
        self.assertIn("platform/tools/check_layers.py", doc_plan["fast_guards"])

        desktop_plan = diff_router.compute_plan(["apps/desktop/src/surfaces/browse.rs"], sample_graph())
        self.assertFalse(desktop_plan["force_full"])
        self.assertEqual(desktop_plan["rust_tier"], "rust-unit")
        self.assertEqual(desktop_plan["rust_affected_crates"], ["desktop"])
        self.assertEqual(desktop_plan["parts"], ["guards"])

        desktop_doc = diff_router.compute_plan(["apps/desktop/README.md"], sample_graph())
        self.assertFalse(desktop_doc["force_full"])
        self.assertEqual(desktop_doc["rust_tier"], "none")
        self.assertEqual(desktop_doc["rust_affected_crates"], [])
        self.assertEqual(desktop_doc["parts"], ["guards"])

        xbox_plan = diff_router.compute_plan(["apps/xbox/surfaces/remote/door.cpp"], sample_graph())
        self.assertFalse(xbox_plan["force_full"])
        self.assertEqual(xbox_plan["parts"], ["guards"])

        data_doc = diff_router.compute_plan(["data/docs/files.md"], sample_graph())
        self.assertFalse(data_doc["force_full"])
        self.assertEqual(data_doc["parts"], ["data"])

        harmony_doc = diff_router.compute_plan(["apps/harmony/OPEN-QUESTIONS.md"], sample_graph())
        self.assertFalse(harmony_doc["force_full"])
        self.assertEqual(harmony_doc["parts"], ["guards", "surfaces"])

        web_words = diff_router.compute_plan(["apps/web/src/surfaces/words.rs"], sample_graph())
        self.assertIn("desktop", web_words["rust_affected_crates"])
        self.assertIn("web", web_words["rust_affected_crates"])

        web_css = diff_router.compute_plan(["apps/web/style.css"], sample_graph())
        self.assertIn("launcher", web_css["rust_affected_crates"])

        server_rs = diff_router.compute_plan(["server/crates/server-play/src/finder.rs"], sample_graph())
        self.assertIn("data", server_rs["parts"])

    def test_execute_plan_skips_duplicate_guards_when_guards_or_full_run(self) -> None:
        desktop_plan = diff_router.compute_plan(["apps/desktop/src/surfaces/browse.rs"], sample_graph())
        with patch.object(diff_router.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as run:
            with redirect_stdout(io.StringIO()):
                self.assertEqual(diff_router.execute_plan(desktop_plan), 0)
        py_calls = [call.args[0][1] for call in run.call_args_list if call.args[0][0] == sys.executable]
        self.assertEqual(py_calls, ["platform/tools/check_layers.py"])

        full_plan = diff_router.compute_plan(["Cargo.toml"], sample_graph())
        with patch.object(diff_router.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as run:
            with redirect_stdout(io.StringIO()):
                self.assertEqual(diff_router.execute_plan(full_plan), 0)
        cmds = [call.args[0] for call in run.call_args_list]
        self.assertEqual(cmds, [["./check", "--full"]])

    def test_collect_changed_files_supports_base_ref(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.init_git(root)
            (root / "base.txt").write_text("v1\n")
            self.git(root, "add", ".")
            self.git(root, "commit", "-q", "-m", "base")
            self.git(root, "checkout", "-q", "-b", "feature")
            (root / "committed.rs").write_text("fn f() {}\n")
            self.git(root, "add", ".")
            self.git(root, "commit", "-q", "-m", "feature commit")
            (root / "dirty.txt").write_text("wip\n")
            changed = diff_router.collect_changed_files(root, base="HEAD~1")
            self.assertEqual(changed, ["committed.rs", "dirty.txt"])

    @staticmethod
    def git(root: Path, *args: str) -> None:
        subprocess.run(["git", *args], cwd=root, check=True)

    def init_git(self, root: Path) -> None:
        root.mkdir(parents=True, exist_ok=True)
        self.git(root, "init", "-q")
        self.git(root, "config", "user.email", "test@example.com")
        self.git(root, "config", "user.name", "Test")

    def test_collect_changed_files_handles_untracked_and_both_ends_of_a_staged_rename(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.init_git(root)
            self.git(root, "config", "diff.renames", "true")
            (root / "tracked.txt").write_text("v1\n")
            (root / ".hidden\nfile").write_text("rename me\n")
            self.git(root, "add", ".")
            self.git(root, "commit", "-q", "-m", "init")

            self.git(root, "mv", ".hidden\nfile", "renamed file")
            (root / "tracked.txt").write_text("v2\n")
            (root / " untracked.rs").write_text("fn main() {}\n")
            changed = diff_router.collect_changed_files(root)
            self.assertEqual(changed, [" untracked.rs", ".hidden\nfile", "renamed file", "tracked.txt"])

    def test_collect_changed_files_reports_git_errors(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaisesRegex(RuntimeError, "git diff.*failed"):
                diff_router.collect_changed_files(Path(tmp))

    def test_ignored_pack_worktrees_report_changes_without_running_configured_commands(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.init_git(root)
            (root / ".gitignore").write_text("/packs/\n")
            self.git(root, "add", ".")
            self.git(root, "commit", "-q", "-m", "init")
            dirty = root / "packs" / "dirty"
            clean = root / "packs" / "clean"
            for pack in (dirty, clean):
                self.init_git(pack)
                (pack / "tracked").write_text("original\n")
                (pack / ".gitattributes").write_text("tracked filter=fixture\n")
                self.git(pack, "add", ".")
                self.git(pack, "commit", "-q", "-m", "init")
                (pack / "would-run.sh").write_text("#!/bin/sh\ntouch unexpected\n")
                (pack / "would-run.sh").chmod(0o755)
                (pack / ".git" / "info" / "exclude").write_text("would-run.sh\n")
                self.git(pack, "config", "core.fsmonitor", "./would-run.sh")
                self.git(pack, "config", "filter.fixture.clean", "./would-run.sh")
                self.git(pack, "config", "filter.fixture.required", "true")

            (dirty / "tracked").write_text("changed!\n")
            (root / "packs" / "not-a-repo").mkdir()
            self.assertEqual(diff_router.collect_changed_files(root), [])
            self.assertEqual(diff_router.collect_dirty_packs(root), {"dirty"})
            self.assertFalse((dirty / "unexpected").exists())
            self.assertFalse((clean / "unexpected").exists())

    def test_pack_names_are_reported_before_a_full_check_exits(self) -> None:
        plan = diff_router.compute_plan([".cargo/config.toml", "packs/explicit/pack.json"], sample_graph(),
                                        dirty_packs={"detected"})
        self.assertEqual(plan["packs_impacted"], ["detected", "explicit"])
        with patch.object(diff_router.subprocess, "run", return_value=subprocess.CompletedProcess([], 1)):
            with redirect_stdout(io.StringIO()) as output:
                self.assertEqual(diff_router.execute_plan(plan), 1)
        self.assertIn("independent pack repos with changes: 'detected', 'explicit'", output.getvalue())


if __name__ == "__main__":
    unittest.main()
