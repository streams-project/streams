# finder

The media and subtitle discovery runtime. A video finder answers `POST /v1/find`, `GET /v1/find/{job}` and `GET /v1/health`. A subtitle pack answers `GET /v1/subtitles/search`, `GET /v1/subtitles/fetch` and `GET /v1/health`. Each pack runs as its own process so an operator can run several side by side and swap any of them without touching the server.

- `service` (`finder-service`) provides everything a video or subtitle pack needs except its upstream providers: constant-time rotating bearer token checks, per-provider deadlines, in-flight request deduplication, bounded positive/negative result caching, progressive partial answers, per-provider circuit breakers with `Retry-After` honouring, per-slot health reporting, safe bounded ZIP extraction, ASS/SSA-to-WebVTT conversion, and SSRF-guarded outbound HTTP via `net_guard`.
- Open Films serves films the operator lists in a JSON file, each with its licence. The launcher loads the list in the server through `OPEN_FILMS_FILE`. For a separate deployment, run the standalone `finder-open-films` program with `FINDER_FILMS` and add its address to `FINDER_URLS`. Changes to the list take effect when its process restarts.
- `docs/ARCHITECTURE.md` documents the end-to-end finder, ranking, subtitle, security, and pack-integration architecture.
- `docs/ADRS.md` records the public architecture decisions (ADR-01 through ADR-06).

## Download permission

An operator can include a `download` object in the built-in Open Films list for an
HTTPS direct file. Its `total_bytes` is the exact file size, `sha256` is the
64-character lowercase hex digest of those bytes, and `expires_at_ms` is when the
permission ends, in milliseconds since the Unix epoch. Enable it only for files
whose licence allows offline copies. Existing list entries without this object
remain available for playback under their existing rules.

An active profile can request the grant with
`POST /v1/play/{id}/download` and an `attempt_id` from that play. Clients receive
the profile, title, asset URL, size, digest and expiry after eligibility is
checked. The grant describes a direct file without playback headers or DRM and
is intended for clients that enforce the profile and expiry in app-private storage.

## Not found, and nothing to look with

These are two different answers and the service keeps them apart.

A provider that was asked and held nothing is a not found: HTTP `200` with an empty source list, which the server turns into `404` (`no_source`).

A finder with nothing able to look has not searched at all. It answers HTTP `503` (`Service Unavailable`) with a reason, and the server treats that as unavailable rather than missing content. Two cases reach it: a finder started with no providers (for example `open-films` when its film list is missing or refused), and every provider resting after consecutive failures or rate limits.

A job handle is read by its own rule. It names a search that already ran, so `GET /v1/find/{job}` still answers with whatever that search found, regardless of how providers are doing now.

## More than one address for a film

One address for a whole catalogue is one outage away from nothing playing. A film list may hold as many rows for a title as the operator has addresses for it, and every one of them is answered; the server ranks them with provider/host diversity and soft reachability demotion, and a client falls over from one attempt to the next. Duplicate addresses and non-`https` addresses are refused when loading the list.

## Configuration

| Setting | Meaning | Default / if missing |
|---|---|---|
| `FINDER_BIND` | Address to listen on | Does not start, says so |
| `FINDER_SERVICE_TOKEN` | Bearer token the server sends | Finding is off, says so |
| `FINDER_SERVICE_TOKEN_NEXT` | Second token during a rotation | One token |
| `FINDER_FILMS` | Path to the film list (`open-films`) | No films: health is degraded and `/v1/find` answers `503` |
| `FINDER_PROVIDER_DEADLINE_MS` | Per-provider lookup deadline in milliseconds | `8000` |
| `FINDER_GRACE_MS` | Progressive grace window in milliseconds | `500` |
| `FINDER_JOB_KEEP_S` | How long partial job handles stay readable (seconds) | `90` |
| `FINDER_FAILURES_TO_REST` | Consecutive failures before a provider rests | `5` |
| `FINDER_REST_S` | Base circuit-breaker rest duration (seconds) | `300` |
| `FINDER_CACHE_TTL_S` | Positive search cache TTL (seconds; `0` disables) | `300` |
| `FINDER_NEGATIVE_CACHE_TTL_S` | Negative (`NotFound`) cache TTL (seconds; `0` disables) | `45` |
| `FINDER_CACHE_MAX_ENTRIES` | Maximum cached search entries | `2048` |

## Adding a pack

A pack is its own program in its own repository under `packs/<name>/`. The `packs/` folder is ignored by git so private or operator-specific packs never enter this repository.

- **Video packs**: `packs/<name>/target/release/<name>` (any name other than `subtitles` / `subtitles-*`). Implement `finder_service::Provider` and start the server with:

```rust
#[tokio::main]
async fn main() -> std::process::ExitCode {
    finder_service::run(vec![Arc::new(MyVideoProvider)]).await
}
```

- **Subtitle packs**: `packs/subtitles/target/release/subtitles` or `packs/subtitles-<name>/target/release/subtitles-<name>`. Implement `finder_service::subtitle::SubtitleProvider` and start the server with:

```rust
#[tokio::main]
async fn main() -> std::process::ExitCode {
    finder_service::subtitle::run(vec![Arc::new(MySubtitleProvider)]).await
}
```

### Pack environment isolation

The launcher starts every pack with a cleared process environment and passes only:

- `FINDER_BIND`, `FINDER_SERVICE_TOKEN` (and `FINDER_FILMS` for video finders)
- `PACK_CONFIG_DIR=<stack_home>/packs/<name>`
- `HOME` (if set in the operator's shell)
- Safe operational `FINDER_*` tuning variables listed above
- Pack-scoped `PACK_<UPPER_SNAKE_NAME>_*` variables (for example `PACK_MY_PACK_*` for `packs/my-pack/`)

Server secrets (`DATABASE_URL`, `OPERATOR_TOKEN`, `DRM_*`, `MAIL_*`, `FINDER_TOKEN`, `FINDER_URLS`) and other packs' `PACK_*` variables are never forwarded.

Licensed under either of MIT or Apache 2.0, at your option.
