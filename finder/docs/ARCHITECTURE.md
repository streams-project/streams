# Finder & Subtitle Architecture

This document describes the public discovery runtime (`finder/service`), the server integration (`server-play`, `server-api`), the process supervisor (`launcher`), and the outbound network boundary (`platform/base/net-guard`).

## 1. Component Overview

```mermaid
flowchart LR
    Client["Client"] -->|"POST /v1/play, /v1/play/{id}/more, GET /v1/subtitles"| API["server-api"]
    API -->|"Eligibility + CatalogItem facts"| Play["server-play (Play gate)"]
    Play -->|"HttpFinder fan-out + composite jobs"| F1["finder-open-films"]
    Play -->|"HttpFinder fan-out + composite jobs"| F2["packs/<video-pack>"]
    API -->|"HttpSubtitles fan-out + locator routing"| S1["packs/subtitles"]
    API -->|"HttpSubtitles fan-out + locator routing"| S2["packs/subtitles-<extra>"]
    F2 -->|"net_guard::Guard"| U1["Upstream Media Hosts"]
    S1 -->|"net_guard::Guard"| U2["Upstream Subtitle Hosts"]
```

### Responsibilities by layer

- **`platform/contract` & `platform/contract-proto`**: Versioned wire schemas (`FindRequest`, `FindAnswer`, `FoundSource`, `FinderHealth`, `SlotHealth`). Optional request metadata (`imdb_id`, `original_language`, `is_anime`, `other_names`, `runtime_min`) is additive and backward-compatible.
- **`platform/base/net-guard`**: Shared SSRF-safe HTTP client used by the server and every pack. Supports `GET`, `POST`, `HEAD`, and `PROPFIND` (`Depth: 0|1`), sanitised custom request headers, bounded response bodies, strict per-request timeouts, private/loopback IP blocking (with explicit host allow-list exceptions for configured local endpoints), and cross-origin redirect stripping of `Authorization` and credential headers.
- **`finder/service`**: Reusable runtime library for both video finders (`finder_service::run`) and subtitle packs (`finder_service::subtitle::run`).
- **`server-play`**:
  - `Play` gate: enforces viewer age/region eligibility before any finder call, constructs `FindRequest` from catalogue facts only (clients cannot steer title/year/language), ranks attempts, and manages session-bound play IDs.
  - `HttpFinder`: fans out `/v1/find` across all configured `FINDER_URLS`, merges results, deduplicates by URL, and issues composite job handles (`c:<uuid>`) when two or more finders return `Partial` or `Pending` so `POST /v1/play/{id}/more` polls every remaining finder.
  - `rank`: filters by client `CapabilityCard`, orders `Hls`/`Dash` equally ahead of `File` and `Embed`, applies soft reachability demotion from anonymous host failure rollups, and interleaves attempts round-robin across `(host, group)` buckets within each quality tier.
  - `HttpSubtitles` & `Subtitles`: fans out `/v1/subtitles/search` across all configured `SUBTITLE_URLS` (or `SUBTITLE_URL`), caches normalised subtitle lists in a bounded TTL cache, routes `/v1/subtitles/fetch` back to the owning pack by locator, and cleans/shifts cues.
- **`server-api`**: Wires `Config` (`FINDER_URLS`, `SUBTITLE_URLS`, `SUBTITLE_URL`), caches today's anonymous host-penalty snapshot for 60 seconds (invalidated on `POST /v1/play/{id}/events`), forwards catalogue metadata (`name`, `year`, `original_language`) to subtitle search, and exposes finder + per-slot health in `GET /internal/health`.
- **`launcher`**: Discovers compiled packs under `packs/<name>/target/release/<name>`, separates video finders from subtitle packs (`subtitles` and `subtitles-*`), spawns every pack with a cleared environment and strict `PACK_<NAME>_*` / operational `FINDER_*` allow-list, and probes `/v1/health` on all video and subtitle packs concurrently.

## 2. Video Finder Runtime (`finder/service`)

### Search lifecycle

1. **Authentication**: Constant-time comparison against `FINDER_SERVICE_TOKEN` (and optional `FINDER_SERVICE_TOKEN_NEXT` for zero-downtime token rotation). Missing or empty token returns `503`.
2. **Cache lookup**: Bounded `moka` cache keyed by `(title, episode)` stores positive `Found` answers (`FINDER_CACHE_TTL_S`, default 300s) and clean `NotFound` answers (`FINDER_NEGATIVE_CACHE_TTL_S`, default 45s). `Partial`/`Pending` answers are never cached prematurely; once background providers settle into a final `Found` or `NotFound`, the cache is populated.
3. **In-flight deduplication**: Concurrent requests for the same `(title, episode)` attach to one shared search job instead of fanning out duplicate upstream traffic.
4. **Progressive fan-out**: Every non-resting provider runs concurrently under a `JoinSet` with a per-provider deadline (`FINDER_PROVIDER_DEADLINE_MS`). When at least one provider yields sources, the runtime waits up to `FINDER_GRACE_MS` for additional fast providers before returning `Partial` with a `job` handle.
5. **Failure isolation & circuit breaker**: Each provider runs inside an isolated `Slot`:
   - `Failed::unavailable(reason)` increments consecutive failures; reaching `FINDER_FAILURES_TO_REST` (default 5) puts the slot to rest for `FINDER_REST_S` (default 300s).
   - `Failed::rate_limited(retry_after, reason)` honours the upstream `Retry-After` duration (clamped to `[1s, 3600s]`) immediately so rate-limited providers back off cleanly without burning through retry quotas.
   - `GET /v1/health` exposes overall `ServiceState` (`ready`, `degraded`, `down`) alongside a `slots` array detailing each provider's `name`, `state`, `failures`, and optional `resting_for_s`.

## 3. Subtitle Pack Runtime (`finder/service::subtitle`)

Subtitle packs share the same security and operational guarantees as video finders:

- **Routes**:
  - `GET /v1/health` — unauthenticated `FinderHealth` with per-provider `slots`.
  - `GET /v1/subtitles/search?title=<key>[&season=S&episode=E][&name=...][&year=...][&lang=...]` — authenticated parallel fan-out across all registered `SubtitleProvider`s, deduplicating by locator.
  - `GET /v1/subtitles/fetch?locator=<locator>` — authenticated fetch routed strictly to the provider(s) whose `handles_locator(&locator)` returns `true`. Unknown or disallowed locators return `400 Bad Request` before any outbound network call (preventing arbitrary-URL SSRF).
- **Safe ZIP extraction (`subtitle_zip`)**: Enforces a hard compressed-input cap (10 MiB), decompressed output cap (3 MiB), entry-count cap (64), compression-ratio cap (100x), and rejects path-traversal entries (`..`, leading `/`, `\`, NUL).
- **ASS/SSA conversion (`subtitle_ass`)**: Parses `[Events]` dialogue lines, strips override tags (`{\...}`), converts `\N`/`\n` line breaks, skips drawing commands (`\p1`), and emits valid WebVTT so downstream caption parsers handle anime/styled subtitles uniformly.

## 4. Ranking, Diversity & Reachability Demotion

`server-play/src/rank.rs` transforms raw `FoundSource` items into ranked `Attempt` entries:

1. **Safety & capability filter**: Drops non-HTTPS URLs, strips disallowed headers (allowing only `Referer`, `Origin`, `User-Agent`), drops embeds unless enabled, filters containers/codecs/DRM against the client's `CapabilityCard`.
2. **Tier key**:
   - `AttemptKind::Hls` and `AttemptKind::Dash` share the top transport tier (`2`), ahead of `File` (`1`) and `Embed` (`0`).
   - Within a transport tier, soft reachability penalty (`0` healthy/unknown, `1` failing) sorts healthier hosts first without ever dropping a candidate.
   - Audio language preference (viewer language, then original language) breaks ties within the same transport and health tier.
3. **Host & provider diversity**: Inside each `(kind, penalty, audio)` tier, candidates are grouped by `(host, group)` and interleaved round-robin so a single failing CDN or provider cannot occupy the first N playback attempts.
4. **Anonymous reachability feedback**: `POST /v1/play/{id}/events` writes anonymous `(class, host, day)` counters with no account or profile column. `server-play::host_penalties_from` assigns soft penalty `1` when `tries >= 5` and at least `60%` of tries failed or ended without a first frame.

## 5. Testing Strategy

- **Unit & contract tests**: Pure-Rust tests in `net-guard`, `finder-service`, `server-play`, `server-api`, and `launcher` verify SSRF rules, header sanitisation, ZIP-bomb rejection, ASS conversion, circuit breakers, caching, composite job merging, diversity interleaving, soft reachability demotion, and pack env isolation.
- **Synthetic local mocks**: Integration tests bind ephemeral loopback HTTP servers (`127.0.0.1:0`) with explicit `Guard::new(limits, &allowed_hosts)` allow-lists so CI runs deterministically with zero external network dependencies.
- **Layer & contract guards**:
  - `platform/tools/check_layers.py` enforces hexagonal crate boundaries (`server-domain`, `server-rules`, `server-help` stay pure).
  - `server/scripts/check_test_ids.py` verifies contract requirement IDs referenced in test names.
  - `platform/tools/check_private.py` ensures no private pack details, secrets, or local paths enter the public tree.
