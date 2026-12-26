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
    "check",
    "platform/tools/parts.sh",
    "brand.json",
}

FORCE_FULL_PREFIXES = (
    ".cargo/",
    ".github/",
    "platform/contract/",
    "platform/contract-proto/",
    "brand/",
    "strings/",
    "reference/",
)

BUILD_CONFIG_NAMES = {
    ".gitattributes",
    ".gitignore",
    "Cargo.toml",
    "Cargo.lock",
    "deny.toml",
    "rust-toolchain",
    "rust-toolchain.toml",
}

WASM_CRATES = {
    "core",
    "contract",
    "offline",
    "contract-proto",
    "bridge-wasm",
    "bridge-c",
}

PURE_CRATE_PREFIXES = (
    "platform/core/",
    "platform/offline/",
    "platform/games/",
    "platform/base/",
    "server/crates/server-domain/",
    "server/crates/server-rules/",
    "apps/desktop/",
    "apps/web/",
)

GUARD_SCRIPT_DUPLICATES = {
    "platform/tools/check_private.py",
    "platform/tools/check_tracked.py",
}

ALL_PARTS = ["guards", "rust", "wasm", "contract", "tools", "surfaces", "data", "android", "apple"]


@dataclass
class WorkspaceGraph:
    """Workspace crate paths and reverse-dependency edges."""

    crate_dirs: dict[str, str] = field(default_factory=dict)  # rel_dir -> pkg_name
    reverse_deps: dict[str, set[str]] = field(default_factory=lambda: defaultdict(set))
    all_crates: set[str] = field(default_factory=set)


def _cargo_env() -> dict[str, str]:
    return dict(os.environ)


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


def _git_paths(repo_root: Path, args: list[str], allowed: tuple[int, ...] = (0,)) -> list[str]:
    res = subprocess.run(
        ["git", "--no-optional-locks", "-c", "core.fsmonitor=false", *args],
        cwd=repo_root,
        capture_output=True,
        check=False,
    )
    if res.returncode not in allowed:
        error = os.fsdecode(res.stderr).strip()
        raise RuntimeError(f"{repo_root}: git {' '.join(args)} failed: {error}")
    return os.fsdecode(res.stdout).split("\0")[:-1]


def collect_changed_files(repo_root: Path = REPO_ROOT, base: str | None = None) -> list[str]:
    """Collect staged, unstaged, untracked, and optional base..HEAD paths, including moves."""
    diff_args = ["diff", "--no-ext-diff", "--no-textconv", "--no-renames", "--name-only", "-z"]
    paths = {
        *_git_paths(repo_root, [*diff_args, "--cached", "--"]),
        *_git_paths(repo_root, [*diff_args, "--"]),
        *_git_paths(repo_root, ["ls-files", "--others", "--exclude-standard", "-z", "--"]),
    }
    if base:
        _git_paths(repo_root, ["rev-parse", "--verify", "--quiet", f"{base}^{{commit}}"])
        paths.update(_git_paths(repo_root, [*diff_args, f"{base}...HEAD", "--"]))
    return sorted(paths)


def collect_dirty_packs(repo_root: Path = REPO_ROOT) -> set[str]:
    """Report local changes by independent pack name without running its tools or hooks."""
    packs = repo_root / "packs"
    if not packs.is_dir() or packs.is_symlink():
        return set()
    dirty = set()
    for pack in packs.iterdir():
        if pack.is_symlink() or not (pack / ".git").exists():
            continue
        # A status refresh can apply a configured clean filter when file metadata changes.
        # Disable each driver, as well as the filesystem monitor in _git_paths.
        filters = _git_paths(
            pack, ["config", "--null", "--name-only", "--get-regexp",
                   r"^filter\..*\.(clean|process|required)$"], allowed=(0, 1),
        )
        options = []
        for key in filters:
            value = "false" if key.endswith(".required") else ""
            options.extend(["-c", f"{key}={value}"])
        if _git_paths(
            pack, [*options, "status", "--porcelain=v1", "-z", "--untracked-files=normal",
                   "--no-renames", "--ignore-submodules=dirty"],
        ):
            dirty.add(pack.name)
    return dirty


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


def compute_plan(
    changed_files: list[str], graph: WorkspaceGraph, *, dirty_packs: set[str] | None = None
) -> dict[str, Any]:
    """Compute a sound verification plan from changed file paths."""
    normalized = sorted({Path(p).as_posix() for p in changed_files if p})

    force_full_reasons: list[str] = []
    seed_crates: set[str] = set()
    parts: set[str] = set()
    packs_impacted = set(dirty_packs or ())

    for path in normalized:
        if Path(path).is_absolute() or ".." in Path(path).parts:
            force_full_reasons.append(path)
            continue

        if path.startswith("packs/"):
            packs_impacted.add(path.split("/")[1])
            continue

        name = Path(path).name
        if path in FORCE_FULL_EXACT or path.startswith(FORCE_FULL_PREFIXES) or name in BUILD_CONFIG_NAMES:
            force_full_reasons.append(path)
            continue

        crate = _match_crate_for_path(path, graph.crate_dirs)
        if crate is not None and not name.endswith(".md"):
            seed_crates.add(crate)

        # Explicit non-Cargo cross-family consumers that Cargo metadata cannot see.
        if path in ("apps/web/src/surfaces/words.rs", "apps/web/src/surfaces/sizes.rs") and "desktop" in graph.all_crates:
            seed_crates.add("desktop")
        if path == "apps/web/style.css" and "launcher" in graph.all_crates:
            seed_crates.add("launcher")
        if path.startswith("server/crates/") and name.endswith(".rs"):
            parts.add("data")

        if path.startswith("data/"):
            parts.add("data")
        elif path.startswith("apps/harmony/"):
            parts.update({"guards", "surfaces"})
        elif name.endswith(".md"):
            if path != name and not path.startswith("docs/"):
                parts.add("guards")
        elif path.startswith("apps/apple/"):
            parts.update({"guards", "apple"})
        elif path.startswith("apps/android/"):
            # Harmony checks its dimensions and icons against the Android phone.
            parts.update({"guards", "surfaces", "android"})
        elif path.startswith(("apps/roku/", "apps/web/")):
            parts.update({"guards", "surfaces"})
        elif path.startswith(("apps/desktop/", "apps/xbox/")):
            parts.add("guards")
        elif path.startswith("platform/tools/"):
            parts.add("tools")
            if name.startswith("check_"):
                parts.add("guards")
        elif path.startswith("server/scripts/"):
            parts.add("guards")
        elif path.startswith("server/migrations/") and "wired" in graph.all_crates:
            seed_crates.add("wired")
            parts.add("guards")
        elif path.startswith("help/") and "server-help" in graph.all_crates:
            seed_crates.add("server-help")
        elif crate is None:
            force_full_reasons.append(path)

    default_fast_guards = [
        "platform/tools/check_layers.py",
        "platform/tools/check_private.py",
        "platform/tools/check_tracked.py",
    ]

    if force_full_reasons:
        return {
            "changed_files": normalized,
            "force_full": True,
            "force_full_reasons": force_full_reasons,
            "fast_guards": default_fast_guards,
            "rust_tier": "rust-wired",
            "include_wired": True,
            "rust_seed_crates": sorted(seed_crates),
            "rust_affected_crates": "ALL",
            "parts": list(ALL_PARTS),
            "packs_impacted": sorted(packs_impacted),
        }

    affected_crates = transitive_dependents(seed_crates, graph.reverse_deps)
    has_boundary_seed = any(
        crate in seed_crates and not (path + "/").startswith(PURE_CRATE_PREFIXES)
        for path, crate in graph.crate_dirs.items()
    )
    if has_boundary_seed or "wired" in affected_crates:
        rust_tier = "rust-wired"
        if "wired" in graph.all_crates:
            affected_crates.add("wired")
    elif affected_crates:
        rust_tier = "rust-unit"
    else:
        rust_tier = "none"

    if affected_crates & WASM_CRATES:
        parts.add("wasm")

    ordered_parts = [p for p in ALL_PARTS if p in parts]
    return {
        "changed_files": normalized,
        "force_full": False,
        "force_full_reasons": [],
        "fast_guards": default_fast_guards,
        "rust_tier": rust_tier,
        "include_wired": "wired" in affected_crates,
        "rust_seed_crates": sorted(seed_crates),
        "rust_affected_crates": sorted(affected_crates),
        "parts": ordered_parts,
        "packs_impacted": sorted(packs_impacted),
    }


def execute_plan(plan: dict[str, Any], repo_root: Path = REPO_ROOT) -> int:
    """Execute the computed verification plan."""
    env = _cargo_env()

    if plan["packs_impacted"]:
        names = ", ".join(repr(name) for name in plan["packs_impacted"])
        print(f"[diff-router] independent pack repos with changes: {names}", flush=True)

    if plan["force_full"]:
        print(f"[diff-router] force-full triggered by: {plan['force_full_reasons']}")
        res = subprocess.run(["./check", "--full"], cwd=repo_root, env=env, check=False)
        return res.returncode

    skip_guards = GUARD_SCRIPT_DUPLICATES if "guards" in plan["parts"] else set()
    for guard in plan["fast_guards"]:
        if guard in skip_guards:
            continue
        print(f"[diff-router] running fast guard: {guard}")
        res = subprocess.run([sys.executable, guard], cwd=repo_root, env=env, check=False)
        if res.returncode != 0:
            return res.returncode

    crates = plan["rust_affected_crates"]
    rust_tier = plan.get("rust_tier", "rust-wired")
    if crates:
        pkg_args: list[str] = []
        for c in crates:
            pkg_args.extend(["-p", c])
        print(f"[diff-router] running {rust_tier} fmt/clippy/test for {len(crates)} crate(s): {', '.join(crates)}")
        fmt = subprocess.run(
            ["cargo", "fmt", *pkg_args, "--", "--check"],
            cwd=repo_root,
            env=env,
            check=False,
        )
        if fmt.returncode != 0:
            return fmt.returncode
        clippy = subprocess.run(
            ["cargo", "clippy", "--locked", *pkg_args, "--all-targets", "--", "-D", "warnings"],
            cwd=repo_root,
            env=env,
            check=False,
        )
        if clippy.returncode != 0:
            return clippy.returncode
        test_env = env
        if "wired" in crates:
            prebuild = subprocess.run(
                ["cargo", "build", "--locked", "-p", "server", "-p", "finder-open-films"],
                cwd=repo_root,
                env=env,
                check=False,
            )
            if prebuild.returncode != 0:
                return prebuild.returncode
            test_env = {**env, "WIRED_BINARIES_READY": "1"}
        test = subprocess.run(
            ["cargo", "test", "--locked", *pkg_args, "--no-fail-fast"],
            cwd=repo_root,
            env=test_env,
            check=False,
        )
        if test.returncode != 0:
            return test.returncode

    if plan["parts"]:
        print(f"[diff-router] running ./check parts: {' '.join(plan['parts'])}")
        res = subprocess.run(["./check", "--full", *plan["parts"]], cwd=repo_root, env=env, check=False)
        if res.returncode != 0:
            return res.returncode

    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Diff-aware verification router for ./check --diff")
    parser.add_argument("--dry-run", action="store_true", help="Print JSON plan without running checks")
    source_group = parser.add_mutually_exclusive_group()
    source_group.add_argument(
        "--base",
        help="Git ref to diff committed changes against (unioned with working tree and untracked files)",
    )
    source_group.add_argument("--files", nargs="*", help="Explicit changed file list (default: git diff + untracked)")
    args = parser.parse_args()

    try:
        changed = args.files if args.files is not None else collect_changed_files(REPO_ROOT, base=args.base)
        dirty_packs = set() if args.files is not None else collect_dirty_packs(REPO_ROOT)
        graph = load_workspace_graph(REPO_ROOT)
        plan = compute_plan(changed, graph, dirty_packs=dirty_packs)
    except (OSError, RuntimeError, ValueError) as exc:
        print(f"[diff-router] {exc}", file=sys.stderr)
        return 1

    if args.dry_run:
        print(json.dumps(plan, indent=2))
        return 0

    return execute_plan(plan, REPO_ROOT)


if __name__ == "__main__":
    sys.exit(main())
