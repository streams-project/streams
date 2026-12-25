# Agents

Read [VISION.md](VISION.md) before making architectural or product decisions. It is a founder-approved statement of product intent describing what Streams is and why it exists — treat it as product direction, not an implementation-status report.

## Documentation & Rules

- [CONTRIBUTING.md](CONTRIBUTING.md) — core engineering rules (single source of truth for rules, no business logic in screens, falsifiable tests, and running `./check`).
- [platform/contract/README.md](platform/contract/README.md) — the contract between server, core, and clients.
- [README.md](README.md) — setup (`./up`), repository layout, and per-platform status notes.

## Workflow & Verification

- **Fast iteration:** Use `./check --diff` (or `./check --diff --base main` on a feature branch/worktree; add `--dry-run` to preview the plan) or `./check <part>` (`./check --list` shows `guards`, `rust`, `wasm`, `contract`, `tools`, `surfaces`, `data`, `android`, `apple`).
- **Before finishing a slice:** Run `./check` (or `./check --diff --base main` for cleanly scoped branch slices) and record the exact verification commands and results.
- **Keep the tree free of unignored scratch files:** `check_private.py`, `check_tracked.py`, `check_rings.py`, and `./check --diff` scan all unignored files on disk. Put local notes, dumps, or experiments in `.notes/`, `.tmp/`, or `.git/info/exclude`.
- **Independent pack repos:** Folders under `packs/` are separate Git repositories (gitignored from the root repo). Run git commands inside the specific pack repo when editing one.

## Handoffs & Parallel Work

Several sessions work on this repository. Do not rely on chat history to pass context:

- **Shared local notes path (worktree-safe):** Because `.notes/` is gitignored and lives in the primary checkout, resolve it from any worktree with:
  `NOTES_DIR="$(dirname "$(git rev-parse --git-common-dir)")/.notes"`
- **Resume cold:** Check `git status -s`, `git branch --show-current`, `git log -n 5 --oneline`, and `git worktree list`, then read `$NOTES_DIR/ACTIVE.md` (plus `$NOTES_DIR/handoffs/<track>.md` and `$NOTES_DIR/OWNER-PREFS.md` when relevant). Always trust git state over prose.
- **Preserve work before handing off:** Do track work in a dedicated branch/worktree rather than mixing unrelated dirty edits on `main`. Commit clean verified slices (or a clearly labeled `wip(<track>): ...` commit on the track branch), update your track row in `$NOTES_DIR/ACTIVE.md`, and write concise resume state to `$NOTES_DIR/handoffs/<track>.md` (goal, owned paths, verified commands, next steps, blockers, and any shared-file requests).
- **Parallel-safe lanes:** Independent tracks may run concurrently in separate worktrees across `apps/android/**`, `apps/apple/**`, `apps/web/**`, `apps/desktop/**`, `apps/harmony/**`, `apps/roku/**`, `server/**` (non-contract), `data/**`, and `finder/**`. (Note: `apps/harmony` checks dimensions/icons against `apps/android`, and `apps/desktop` tests read `apps/web/src/surfaces/{words,sizes}.rs`.)
- **Single-owner red-zone paths:** Never edit these concurrently across parallel worktrees: `strings/**`, `platform/contract/**`, `platform/contract-proto/**`, `platform/core/**`, `platform/offline/**`, `platform/bridges/**`, root `Cargo.toml`/`Cargo.lock`, `platform/tools/check_rings.py`, `check`, `platform/tools/parts.sh`, `.github/**`, and `brand.json`. List needed edits under `Shared-File Requests` in `$NOTES_DIR/handoffs/<track>.md` for a single integration pass.
