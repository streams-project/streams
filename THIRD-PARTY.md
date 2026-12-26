# Other people's work

Rust and Python dependencies are listed in `Cargo.lock` and `data/uv.lock`. Each states its own licence.
These are carried in this repository or fetched at run time.

| What | Where | Licence |
|---|---|---|
| hls.js 1.7.3 | `apps/web/vendor/` | Apache 2.0 |
| @bufbuild/protobuf 2.2.3 (runtime of the Roku client's protobuf code, with generators replaced) | `apps/roku/wire/runtime/` | Apache 2.0 and BSD-3-Clause |
| Inter | `apps/web/fonts/` | SIL Open Font License 1.1 |
| Remix Icon, IBM Carbon | `platform/icons/` | Apache 2.0 |
| Tabler Icons, Hugeicons Free, Phosphor | `platform/icons/` | MIT |
| Sofia Sans Extra Condensed, as outlines in the wordmark | `brand/streams/` | SIL Open Font License 1.1 |
| PostgreSQL 18.6, built by theseus-rs, fetched by `./up` and checked against a pinned hash | `launcher/src/postgres.rs` | PostgreSQL License |

Catalogue data can come from TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB.
