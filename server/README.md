# server

The one server of an open video platform: front door, accounts, library, rules, titles, pages,
search, playback answers, subtitles and marks.

It is one binary and a set of library crates, so a route test runs against the real router and a
crate edge stops what a module could not.

| Crate | Job |
|---|---|
| `server-accounts` | door, sessions, profiles, sign in, device sign in, mail |
| `server-catalog` | titles, vectors, index, the data manifest and its swap |
| `server-rules` | the one eligibility function, the proof types, safe answers |
| `server-library` | commands, changes, list, rating, position, taste |
| `server-pages` | pages, rows, hero, search, title pages, cursors |
| `server-play` | the play gate, one ranking, subtitles, skip marks |
| `server-api` | settings, the request guard, the router, jobs |
| `server` | the binary: `serve`, `migrate`, `index build`, `check pages` |

## Run

    SERVER_LISTEN=127.0.0.1:0 DATA_MANIFEST=/path/to/manifest.json server

Every setting is optional. A missing one turns its feature off, the server logs that at start, and
the feature's routes answer `unsupported` with a notice. `SERVER_LISTEN` alone stops a start, because
no address is built in. The full list is in `crates/server-api/src/config.rs`.

## Check

    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    python3 scripts/check_test_ids.py

Tests name the ledger ids they cover, so `check_test_ids.py` fails when a name claims an id that
`../platform/contract/ledger.csv` does not hold. The threat model and the failure matrix of the
cross project plan keep id lists of their own that reuse the ledger's letters, so a test that proves
one of those rows writes it under its own namespace: `tmt13_...` for threat T13, `fmg5_...` for gate
G5.

Tests that need a real database are in `../tests/wired`. They start a pinned Postgres of their own,
downloading it the first time, and apply the chain in `migrations/` to a new database.

DRM is on when `DRM_LICENSE_ADDRESS` names the licence service, and `DRM_ENABLED=false` turns it
off without taking the address out. While it is off no protected source is offered. `DRM_CERT_ADDRESS`
and `DRM_TOKEN` are optional.

Licensed under either of MIT or Apache 2.0, at your option.
