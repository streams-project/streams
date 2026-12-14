#!/usr/bin/env python3
"""Sound diff-aware verification router for ./check --diff.

Computes the conservative verification plan for staged, unstaged, and untracked
changes using `cargo metadata` transitive reverse dependencies plus explicit
rules for native surfaces, contracts, data, tools, build scripts, and packs.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from collections import defaultdict, deque
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]

FORCE_FULL_EXACT = {
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "check",
    "platform/tools/parts.sh",
}

FORCE_FULL_PREFIXES = (
    "platform/contract/",
    "platform/contract-proto/",
)

WASM_CRATES = {
    "core",
    "contract",
    "offline",
    "contract-proto",
    "bridge-wasm",
    "bridge-c",
}

ALL_PARTS = ["guards", "rust", "wasm", "contract", "tools", "surfaces", "data", "android", "apple"]


@dataclass
class WorkspaceGraph:
    """Workspace crate paths and reverse-dependency edges."""

    crate_dirs: dict[str, str] = field(default_factory=dict)  # rel_dir -> pkg_name
    reverse_deps: dict[str, set[str]] = field(default_factory=lambda: defaultdict(set))
    all_crates: set[str] = field(default_factory=set)


def _cargo_env() -> dict[str, str]:
    env = dict(os.environ)
    env.setdefault("RUSTUP_TOOLCHAIN", "stable")
    return env


def load_workspace_graph(repo_root: Path = REPO_ROOT) -> WorkspaceGraph:
    """Load Cargo workspace members and reverse-dependency edges."""
    res = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=repo_root,
        env=_cargo_env(),
        capture_output=True,
        text=True,
        check=False,
    )
    if res.returncode != 0:
        raise RuntimeError(f"cargo metadata failed: {res.stderr.strip()}")
    data: dict[str, Any] = json.loads(res.stdout)
    graph = WorkspaceGraph()
    workspace_ids = set(data.get("workspace_members", []))
    id_to_name: dict[str, str] = {}

    for pkg in data.get("packages", []):
        if pkg.get("id") not in workspace_ids:
            continue
        name = pkg["name"]
        id_to_name[pkg["id"]] = name
        graph.all_crates.add(name)
        manifest = Path(pkg["manifest_path"]).resolve()
        try:
            rel_dir = manifest.parent.relative_to(repo_root.resolve()).as_posix()
        except ValueError:
            rel_dir = ""
        graph.crate_dirs[rel_dir] = name

    workspace_names = set(graph.all_crates)
    for pkg in data.get("packages", []):
        if pkg.get("id") not in workspace_ids:
            continue
        pkg_name = pkg["name"]
        for dep in pkg.get("dependencies", []):
            dep_name = dep.get("name")
            if dep_name in workspace_names:
                graph.reverse_deps[dep_name].add(pkg_name)

    return graph


def collect_changed_files(repo_root: Path = REPO_ROOT) -> list[str]:
    """Collect staged, unstaged, and untracked files relative to repo_root."""
    commands = [
        ["git", "diff", "--cached", "--name-only"],
        ["git", "diff", "--name-only"],
        ["git", "ls-files", "--others", "--exclude-standard"],
    ]
    changed: set[str] = set()
    for cmd in commands:
        res = subprocess.run(cmd, cwd=repo_root, capture_output=True, text=True, check=False)
        if res.returncode == 0:
            for line in res.stdout.splitlines():
                p = line.strip()
                if p:
                    changed.add(Path(p).as_posix())
    return sorted(changed)


def transitive_dependents(seeds: set[str], reverse_deps: dict[str, set[str]]) -> set[str]:
    """Compute transitive reverse-dependency closure for affected workspace crates."""
    visited = set(seeds)
    queue = deque(seeds)
    while queue:
        cur = queue.popleft()
        for parent in reverse_deps.get(cur, ()):
            if parent not in visited:
                visited.add(parent)
                queue.append(parent)
    return visited


def _match_crate_for_path(rel_path: str, crate_dirs: dict[str, str]) -> str | None:
    best_dir = ""
    best_crate: str | None = None
    for cdir, cname in crate_dirs.items():
        if not cdir:
            continue
        if rel_path == cdir or rel_path.startswith(cdir + "/"):
            if len(cdir) > len(best_dir):
                best_dir = cdir
                best_crate = cname
    return best_crate


def compute_plan(changed_files: list[str], graph: WorkspaceGraph) -> dict[str, Any]:
    """Compute a sound verification plan from changed file paths."""
    normalized = sorted({Path(p).as_posix().lstrip("./") for p in changed_files if p.strip()})

    force_full_reasons: list[str] = []
    seed_crates: set[str] = set()
    parts: set[str] = set()
    packs_impacted: set[str] = set()

    for path in normalized:
        if path in FORCE_FULL_EXACT or any(path.startswith(pref) for pref in FORCE_FULL_PREFIXES):
            force_full_reasons.append(path)
            continue

        if path.startswith("packs/"):
            seg = path.split("/")
            if len(seg) >= 2 and seg[1]:
                packs_impacted.add(seg[1])
            continue

        if path.startswith("apps/apple/"):
            parts.add("apple")
        elif path.startswith("apps/android/"):
            parts.add("android")
        elif path.startswith(("apps/roku/", "apps/harmony/", "apps/web/")):
            parts.add("surfaces")
        elif path.startswith("data/"):
            parts.add("data")
        elif path.startswith("platform/tools/"):
            parts.add("tools")
            if Path(path).name.startswith("check_"):
                parts.add("guards")
        elif path.startswith(("strings/", "brand/")) or path == "brand.json":
            parts.update({"guards", "surfaces"})
        elif path.startswith("server/scripts/") or path.startswith("server/migrations/"):
            parts.add("guards")

        crate = _match_crate_for_path(path, graph.crate_dirs)
        if crate is not None:
            seed_crates.add(crate)

    if force_full_reasons:
        return {
            "changed_files": normalized,
            "force_full": True,
            "force_full_reasons": force_full_reasons,
            "fast_guards": ["platform/tools/check_layers.py", "platform/tools/check_private.py"],
            "rust_seed_crates": sorted(seed_crates),
            "rust_affected_crates": "ALL",
            "parts": list(ALL_PARTS),
            "packs_impacted": sorted(packs_impacted),
        }

    affected_crates = transitive_dependents(seed_crates, graph.reverse_deps)
    if affected_crates & WASM_CRATES:
        parts.add("wasm")

    ordered_parts = [p for p in ALL_PARTS if p in parts]
    return {
        "changed_files": normalized,
        "force_full": False,
        "force_full_reasons": [],
        "fast_guards": ["platform/tools/check_layers.py", "platform/tools/check_private.py"],
        "rust_seed_crates": sorted(seed_crates),
        "rust_affected_crates": sorted(affected_crates),
        "parts": ordered_parts,
        "packs_impacted": sorted(packs_impacted),
    }


def execute_plan(plan: dict[str, Any], repo_root: Path = REPO_ROOT) -> int:
    """Execute the computed verification plan."""
    env = _cargo_env()

    for guard in plan["fast_guards"]:
        print(f"[diff-router] running fast guard: {guard}")
        res = subprocess.run([sys.executable, guard], cwd=repo_root, env=env, check=False)
        if res.returncode != 0:
            return res.returncode

    if plan["force_full"]:
        print(f"[diff-router] force-full triggered by: {plan['force_full_reasons']}")
        res = subprocess.run(["./check", "--full"], cwd=repo_root, env=env, check=False)
        return res.returncode

    crates = plan["rust_affected_crates"]
    if crates:
        pkg_args: list[str] = []
        for c in crates:
            pkg_args.extend(["-p", c])
        print(f"[diff-router] running targeted clippy/test for {len(crates)} crate(s): {', '.join(crates)}")
        clippy = subprocess.run(
            ["cargo", "clippy", "--locked", *pkg_args, "--all-targets", "--", "-D", "warnings"],
            cwd=repo_root,
            env=env,
            check=False,
        )
        if clippy.returncode != 0:
            return clippy.returncode
        test = subprocess.run(
            ["cargo", "test", "--locked", *pkg_args, "--no-fail-fast"],
            cwd=repo_root,
            env=env,
            check=False,
        )
        if test.returncode != 0:
            return test.returncode

    if plan["parts"]:
        print(f"[diff-router] running ./check parts: {' '.join(plan['parts'])}")
        res = subprocess.run(["./check", "--full", *plan["parts"]], cwd=repo_root, env=env, check=False)
        if res.returncode != 0:
            return res.returncode

    if plan["packs_impacted"]:
        print(f"[diff-router] note: independent pack repos modified: {', '.join(plan['packs_impacted'])}")

    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Diff-aware verification router for ./check --diff")
    parser.add_argument("--dry-run", action="store_true", help="Print JSON plan without running checks")
    parser.add_argument("--files", nargs="*", help="Explicit changed file list (default: git diff + untracked)")
    args = parser.parse_args()

    changed = args.files if args.files is not None else collect_changed_files(REPO_ROOT)
    graph = load_workspace_graph(REPO_ROOT)
    plan = compute_plan(changed, graph)

    if args.dry_run:
        print(json.dumps(plan, indent=2))
        return 0

    return execute_plan(plan, REPO_ROOT)


if __name__ == "__main__":
    sys.exit(main())
