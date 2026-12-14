# Finder Architecture Decision Records

Public architecture decisions governing the finder runtime, subtitle runtime, server integration, and pack isolation model.

## ADR-01: Pack Boundary & Public/Private Repository Split

- **Status**: Accepted
- **Context**: The core platform repository must stay clean, auditable, and free of operator-specific or third-party upstream integrations, while operators need to compose multiple independent video and subtitle packs.
- **Decision**: Keep all generic contracts (`platform/contract`), outbound HTTP safety (`platform/base/net-guard`), shared finder/subtitle runtimes (`finder/service`), reference open-films finder (`finder/open-films`), server integration (`server-play`, `server-api`), and supervisor (`launcher`) in the public repository. Operators place external packs under gitignored `packs/<name>/`, each in its own repository, communicating solely over loopback HTTP with a shared bearer token.
- **Consequences**: Packs can be added, upgraded, or removed without recompiling the server; public CI stays 100% offline and deterministic.

## ADR-02: Universal `net_guard` Enforcement & Protocol Primitives

- **Status**: Accepted
- **Context**: Outbound HTTP calls from packs risk SSRF against loopback/LAN services, credential leaks across cross-origin redirects, and unbounded memory usage on malicious responses.
- **Decision**: Route all pack outbound HTTP through `platform/base/net-guard`. Extend `net_guard::Ask` with `head()`, `propfind(url, depth)`, and sanitised `header(name, value)` (stripping CRLF and forbidden hop-by-hop/framing headers). Strip `Authorization`, `Cookie`, `Proxy-Authorization`, `Api-Key`, `X-Api-Key`, `X-Emby-Token`, and `X-Plex-Token` automatically on cross-origin redirects. Self-hosted LAN/loopback endpoints are reachable only when explicitly passed in `Guard::new(limits, &allowed_hosts)`.
- **Consequences**: Every video and subtitle pack inherits identical SSRF, timeout, body-size, and credential-hygiene guarantees.

## ADR-03: Additive `FindRequest` Enrichment & Per-Slot Health

- **Status**: Accepted
- **Context**: Non-English titles, anime, remakes, and ID-indexed media servers require richer catalogue context than `(title, name, year)` alone, and operators need visibility into which individual provider inside a multi-provider pack is resting.
- **Decision**:
  1. Add optional, wire-compatible fields `imdb_id`, `original_language`, `is_anime`, `other_names`, and `runtime_min` to `FindRequest` (proto field numbers 6–10), populated strictly from server-side catalogue data. Keep `FoundSource` unchanged.
  2. Add optional `slots: Vec<SlotHealth>` (`name`, `state`, `failures`, `resting_for_s`) to `FinderHealth` (proto field number 3), surfaced in `GET /v1/health` and `GET /internal/health`.
- **Consequences**: Older finders safely ignore new request fields; newer providers match international and ID-based media with higher precision; operators see exact per-provider circuit-breaker state.

## ADR-04: `finder/service` Runtime Upgrades & Shared Subtitle Runtime

- **Status**: Accepted
- **Context**: Repeated searches for popular titles caused redundant upstream calls; HTTP 429 rate limits were indistinguishable from generic 5xx errors; subtitle packs duplicated auth, HTTP plumbing, ZIP extraction, and caption conversion without shared guardrails.
- **Decision**:
  1. Add bounded positive/negative `moka` search caching to `finder/service`, configurable via `FINDER_CACHE_TTL_S`, `FINDER_NEGATIVE_CACHE_TTL_S`, and `FINDER_CACHE_MAX_ENTRIES`, populating the cache only once a search reaches a terminal `Found` or `NotFound`.
  2. Add `Failed::rate_limited(retry_after, reason)` so upstream `Retry-After` headers immediately drive per-slot backoff.
  3. Provide `finder_service::subtitle` (`SubtitleProvider`, `run`, `subtitle_zip`, `subtitle_ass`) with rotating constant-time bearer auth, strict locator ownership checks (`handles_locator`) before any outbound fetch, bounded ZIP-bomb-safe extraction, and ASS/SSA-to-WebVTT conversion.
- **Consequences**: Higher cache hit rates, clean rate-limit recovery, and uniform security across video and subtitle packs.

## ADR-05: Multi-Finder Composite Jobs, Multi-Subtitle Fan-Out & Ranking

- **Status**: Accepted
- **Context**: Previously, `HttpFinder` dropped all but the first partial job handle across multiple finders, `HttpSubtitles` supported only one subtitle pack, `AttemptKind::Dash` ranked below `Hls`, ranking did not diversify across hosts/providers, and anonymous reachability telemetry was never fed back into attempt ordering.
- **Decision**:
  1. Issue composite handles (`c:<uuid>`) in `HttpFinder` whenever two or more finders return `Partial`/`Pending`, storing all `(address, remote_job)` targets in a bounded TTL cache so `POST /v1/play/{id}/more` polls every remaining finder.
  2. Support comma-separated `SUBTITLE_URLS` (falling back to `SUBTITLE_URL`) with concurrent `JoinSet` search fan-out, locator-to-pack routing cache, catalogue metadata forwarding (`name`, `year`, `lang`), and a bounded subtitle list cache.
  3. Rank `Hls` and `Dash` equally in the top transport tier, apply soft host-failure penalties (`0` healthy, `1` failing) from cached anonymous reachability rollups (never dropping candidates), and interleave attempts round-robin across `(host, group)` buckets within each tier.
- **Consequences**: Late providers across multiple packs are no longer silently lost, playback recovers faster from single-CDN failures, and multiple subtitle packs compose seamlessly.

## ADR-06: Launcher Pack Discovery & Scoped Environment Forwarding

- **Status**: Accepted
- **Context**: Running multiple subtitle packs and configurable operator packs requires deterministic discovery and configuration passing without weakening the launcher's cleared-environment secret boundary.
- **Decision**:
  1. Discover every `packs/<name>/target/release/<name>` binary deterministically (sorted by name), classifying `subtitles` and `subtitles-*` as subtitle packs (passed via `SUBTITLE_URLS` and `SUBTITLE_URL`) and all others as video finders (passed via `FINDER_URLS`). Probe `/v1/health` on all video and subtitle packs concurrently at startup.
  2. Keep `env_clear()` on every spawned child and forward only base runtime vars, `PACK_CONFIG_DIR=<home>/packs/<name>`, optional `HOME`, an explicit allow-list of operational `FINDER_*` tuning vars, and pack-scoped `PACK_<UPPER_SNAKE_NAME>_*` vars.
- **Consequences**: Operators can configure any pack via environment variables or its private config folder while guaranteeing that database URLs, operator tokens, DRM keys, mail secrets, and other packs' credentials never cross pack boundaries.
