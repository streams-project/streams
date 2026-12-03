#!/usr/bin/env python3
"""Unit tests for platform/tools/check_layers.py.

Run from anywhere with: python3 platform/tools/test_check_layers.py
"""

from __future__ import annotations

import importlib.util
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parent

spec = importlib.util.spec_from_file_location("check_layers", TOOLS / "check_layers.py")
layers = importlib.util.module_from_spec(spec)
spec.loader.exec_module(layers)


def make_metadata(
    workspace: list[str],
    edges: dict[str, list[tuple[str, list[str | None]]]],
) -> dict:
    """Build a minimal `cargo metadata --format-version=1` payload for testing.

    `edges` maps `crate_name -> [(dep_name, [kind, ...]), ...]` where each kind is
    `None` (normal), `"dev"`, or `"build"`.
    """
    names: set[str] = set(workspace)
    for src, deps in edges.items():
        names.add(src)
        for dst, _ in deps:
            names.add(dst)

    pkg_id = {name: f"pkg://{name}@0.1.0" for name in sorted(names)}
    packages = [{"id": pkg_id[name], "name": name} for name in sorted(names)]
    nodes = []
    for name in sorted(names):
        deps = [
            {
                "name": dst.replace("-", "_"),
                "pkg": pkg_id[dst],
                "dep_kinds": [{"kind": kind, "target": None} for kind in kinds],
            }
            for dst, kinds in edges.get(name, [])
        ]
        nodes.append(
            {
                "id": pkg_id[name],
                "dependencies": [pkg_id[dst] for dst, _ in edges.get(name, [])],
                "deps": deps,
            }
        )
    return {
        "packages": packages,
        "workspace_members": [pkg_id[name] for name in workspace],
        "resolve": {"nodes": nodes},
    }


def write_tree(root: Path, files: dict[str, str]) -> None:
    for rel, content in files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")


class MetadataTests(unittest.TestCase):
    def test_clean_workspace_passes(self):
        meta = make_metadata(
            workspace=["server-domain", "server-rules", "server-help", "contract"],
            edges={
                "server-domain": [("serde", [None]), ("uuid", [None]), ("sha2", [None])],
                "server-rules": [
                    ("server-domain", [None]),
                    ("contract", [None]),
                    ("serde", [None]),
                ],
                "server-help": [("contract", [None]), ("serde_json", [None])],
            },
        )
        self.assertEqual(layers.check_metadata(meta), [])

    def test_direct_banned_dep_fails_with_path(self):
        meta = make_metadata(
            workspace=["server-domain", "server-rules", "server-help"],
            edges={
                "server-domain": [("bcrypt", [None])],
                "server-rules": [("server-domain", [None])],
                "server-help": [],
            },
        )
        found = layers.check_metadata(meta)
        self.assertTrue(
            any("server-domain -> bcrypt" in line for line in found),
            f"expected direct path in {found}",
        )
        self.assertTrue(
            any("server-rules -> server-domain -> bcrypt" in line for line in found),
            f"expected transitive path via server-domain in {found}",
        )

    def test_transitive_banned_dep_fails_with_shortest_path(self):
        meta = make_metadata(
            workspace=["server-domain", "server-rules", "server-help", "server-accounts"],
            edges={
                "server-domain": [],
                "server-rules": [
                    ("helper-a", [None]),
                    ("server-accounts", [None]),
                ],
                "helper-a": [("helper-b", [None])],
                "helper-b": [("sqlx", [None])],
                "server-accounts": [("sqlx", [None]), ("sqlx-postgres", [None])],
                "sqlx-postgres": [("sqlx-core", [None])],
                "server-help": [],
            },
        )
        found = layers.check_metadata(meta)
        self.assertTrue(
            any("server-rules -> server-accounts -> sqlx" in line for line in found),
            f"expected shortest path to sqlx in {found}",
        )
        self.assertFalse(
            any("helper-a -> helper-b -> sqlx" in line for line in found),
            f"expected shortest path only, got {found}",
        )
        self.assertTrue(
            any(
                "server-rules -> server-accounts -> sqlx-postgres -> sqlx-core" in line
                for line in found
            ),
            f"expected transitive sqlx-core path in {found}",
        )

    def test_dev_only_deps_on_tokio_and_sqlx_pass(self):
        meta = make_metadata(
            workspace=["server-domain", "server-rules", "server-help"],
            edges={
                "server-domain": [
                    ("tokio", ["dev"]),
                    ("sqlx", ["dev"]),
                    ("rand", ["dev"]),
                ],
                "server-rules": [
                    ("server-domain", [None]),
                    ("tokio", ["dev"]),
                    ("sqlx", ["dev"]),
                ],
                "server-help": [("tokio", ["dev"])],
            },
        )
        self.assertEqual(layers.check_metadata(meta), [])

    def test_mixed_normal_and_dev_edge_is_not_skipped(self):
        meta = make_metadata(
            workspace=["server-domain", "server-rules", "server-help", "server-catalog"],
            edges={
                "server-domain": [],
                "server-rules": [("server-catalog", [None, "dev"])],
                "server-catalog": [("rusqlite", [None])],
                "server-help": [],
            },
        )
        found = layers.check_metadata(meta)
        self.assertTrue(
            any("server-rules -> server-catalog" in line for line in found),
            f"expected server-catalog finding in {found}",
        )
        self.assertTrue(
            any("server-rules -> server-catalog -> rusqlite" in line for line in found),
            f"expected rusqlite finding in {found}",
        )

    def test_missing_pure_crate_fails(self):
        meta = make_metadata(
            workspace=["server-rules", "server-help"],
            edges={"server-rules": [], "server-help": []},
        )
        found = layers.check_metadata(meta)
        self.assertEqual(len(found), 1)
        self.assertIn("server-domain", found[0])
        self.assertIn("missing", found[0])

    def test_pure_crate_depending_on_shell_crate_fails(self):
        for shell in (
            "server-accounts",
            "server-catalog",
            "server-library",
            "server-pages",
            "server-play",
            "server-api",
            "server",
        ):
            with self.subTest(shell=shell):
                meta = make_metadata(
                    workspace=["server-domain", "server-rules", "server-help", shell],
                    edges={
                        "server-domain": [],
                        "server-rules": [],
                        "server-help": [(shell, [None])],
                    },
                )
                found = layers.check_metadata(meta)
                self.assertTrue(
                    any(f"server-help -> {shell}" in line for line in found),
                    f"expected shell crate {shell} failure in {found}",
                )


class SourcePurityTests(unittest.TestCase):
    def test_clean_pure_sources_pass(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_tree(
                root,
                {
                    "server/crates/server-domain/src/lib.rs": (
                        "pub fn add(a: u64, b: u64) -> u64 { a + b }\n"
                    ),
                    "server/crates/server-rules/src/lib.rs": (
                        "pub fn check(x: bool) -> bool { !x }\n"
                    ),
                },
            )
            found, scanned = layers.check_source_purity(root)
            self.assertEqual(found, [])
            self.assertEqual(scanned, 2)

    def test_comments_strings_and_cfg_test_tail_are_ignored(self):
        src = """\
//! Mentions SystemTime::now(), std::fs::read, rand::rng(), bcrypt::verify in doc comment.
// Line comment: tokio::spawn, sqlx::query, reqwest::get, rusqlite::Connection
/* Block comment:
   /* nested comment: std::net::Ipv4Addr, std::process::Command */
   std::env::var, std::thread::spawn, Instant::now()
*/
// #[cfg(test)] in a comment does not truncate production code below.
pub fn pure_label() -> &'static str {
    let _slash = "http://example.invalid/SystemTime/std::fs";
    let _raw = r#"rand::rng() bcrypt::verify"#;
    let _quote = '"';
    "ok"
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_only_io_allowed() {
        let _ = std::time::SystemTime::now();
        let _ = std::fs::read("fixture");
        let _ = rand::rng();
        let _ = bcrypt::verify("1234", "hash");
    }
}
"""
        self.assertEqual(
            layers.scan_pure_source(src, "server/crates/server-domain/src/lib.rs"),
            [],
        )

    def test_cfg_test_in_comment_does_not_mask_production_violation(self):
        src = """\
// #[cfg(test)]
pub fn bad() {
    let _ = SystemTime::now();
}
"""
        found = layers.scan_pure_source(src, "server/crates/server-domain/src/clock.rs")
        self.assertEqual(len(found), 1)
        self.assertIn("clock.rs:3:", found[0])
        self.assertIn("SystemTime", found[0])

    def test_planted_forbidden_tokens_fail_with_line_numbers(self):
        cases = [
            ("SystemTime", "let _ = SystemTime::now();"),
            ("Instant::now", "let _ = Instant::now();"),
            ("std::fs", 'let _ = std::fs::read("a");'),
            ("std::net", "let _ = std::net::TcpListener::bind(\"127.0.0.1:0\");"),
            ("std::process", "let _ = std::process::id();"),
            ("std::env", 'let _ = std::env::var("HOME");'),
            ("std::thread", "let _ = std::thread::current();"),
            ("tokio::", "let _ = tokio::runtime::Runtime::new();"),
            ("sqlx::", "let _ = sqlx::query(\"select 1\");"),
            ("reqwest::", "let _ = reqwest::Client::new();"),
            ("rusqlite::", "let _ = rusqlite::Connection::open_in_memory();"),
            ("rand::", "let _ = rand::rng();"),
            ("bcrypt::", 'let _ = bcrypt::verify("1234", "hash");'),
        ]
        for expected_token, stmt in cases:
            with self.subTest(token=expected_token):
                with tempfile.TemporaryDirectory() as tmp:
                    root = Path(tmp)
                    write_tree(
                        root,
                        {
                            "server/crates/server-domain/src/lib.rs": (
                                f"pub fn f() {{\n    {stmt}\n}}\n"
                            ),
                            "server/crates/server-rules/src/lib.rs": "pub fn ok() {}\n",
                        },
                    )
                    found, _ = layers.check_source_purity(root)
                    self.assertEqual(len(found), 1, f"expected 1 finding for {expected_token}: {found}")
                    self.assertIn("server/crates/server-domain/src/lib.rs:2:", found[0])
                    self.assertIn(expected_token, found[0])


class DoorMintGuardTests(unittest.TestCase):
    def test_allowed_files_and_comments_pass(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_tree(
                root,
                {
                    "server/crates/server-domain/src/scope.rs": (
                        "impl ProfileScope { pub fn mint_for_door() {} }\n"
                    ),
                    "server/crates/server-domain/src/nested/helper.rs": (
                        "pub fn helper() { ProfileScope::mint_for_door(); }\n"
                    ),
                    "server/crates/server-accounts/src/door.rs": (
                        "pub fn open() { ProfileScope::mint_for_door(); }\n"
                    ),
                    "server/crates/server-api/src/routes.rs": (
                        "// Only door.rs may call mint_for_door\n"
                        "/* mint_for_door in block comment */\n"
                        "pub fn route() {}\n"
                    ),
                    "tests/wired/tests/ok.rs": "fn ok() {}\n",
                },
            )
            found, scanned = layers.check_door_mint(root)
            self.assertEqual(found, [])
            self.assertEqual(scanned, 5)

    def test_planted_mint_for_door_in_api_pages_or_tests_fails(self):
        bad_paths = (
            "server/crates/server-api/src/routes.rs",
            "server/crates/server-pages/src/home.rs",
            "server/crates/server-accounts/src/flows.rs",
            "server/crates/server-domain/tests/outside_src.rs",
            "tests/wired/tests/bypass.rs",
        )
        for bad_rel in bad_paths:
            with self.subTest(path=bad_rel):
                with tempfile.TemporaryDirectory() as tmp:
                    root = Path(tmp)
                    write_tree(
                        root,
                        {
                            "server/crates/server-domain/src/scope.rs": (
                                "impl ProfileScope { pub fn mint_for_door() {} }\n"
                            ),
                            "server/crates/server-accounts/src/door.rs": (
                                "pub fn open() { ProfileScope::mint_for_door(); }\n"
                            ),
                            "tests/wired/tests/clean.rs": "fn ok() {}\n",
                            bad_rel: "fn bypass() {\n    let _ = ProfileScope::mint_for_door();\n}\n",
                        },
                    )
                    found, _ = layers.check_door_mint(root)
                    self.assertEqual(len(found), 1, f"expected 1 finding for {bad_rel}: {found}")
                    self.assertIn(f"{bad_rel}:2:", found[0])
                    self.assertIn("mint_for_door", found[0])


if __name__ == "__main__":
    unittest.main()
