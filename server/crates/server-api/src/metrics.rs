//! Lock-free (`AtomicU64`) per-route-group request, 5xx error, and latency-bucket counters.
//! Exposed on `GET /internal/metrics` so high-volume reads cannot mask write-endpoint latency
//! or error cliffs.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::http::StatusCode;
use serde::Serialize;

/// Disjoint route groups tracked independently in lock-free counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum RouteGroup {
    Screens = 0,
    Titles = 1,
    Play = 2,
    Commands = 3,
    Auth = 4,
    Search = 5,
    Other = 6,
}

impl RouteGroup {
    /// Classify a request URI path into one isolated route group.
    #[must_use]
    pub fn classify(path: &str) -> Self {
        if path == "/v1/nav" || path.starts_with("/v1/screens/") || path.starts_with("/v1/more/") {
            Self::Screens
        } else if path == "/v1/public/trending"
            || path.starts_with("/v1/public/titles/")
            || path.starts_with("/v1/titles/")
        {
            Self::Titles
        } else if path == "/v1/play"
            || path.starts_with("/v1/play/")
            || path == "/v1/subtitles"
            || path.starts_with("/v1/subtitles/")
            || path == "/v1/reports"
        {
            Self::Play
        } else if path == "/v1/commands"
            || path == "/v1/changes"
            || path == "/v1/notifications"
            || path.starts_with("/v1/notifications/")
            || path == "/v1/profiles/me/settings"
        {
            Self::Commands
        } else if path.starts_with("/v1/auth/")
            || path == "/v1/account"
            || path.starts_with("/v1/account/")
            || path == "/v1/devices"
            || path.starts_with("/v1/devices/")
            || path == "/v1/profiles"
            || path.starts_with("/v1/profiles/")
            || path == "/v1/consent"
        {
            Self::Auth
        } else if path == "/v1/search" || path.starts_with("/v1/search/") {
            Self::Search
        } else {
            Self::Other
        }
    }
}

#[derive(Debug, Default)]
struct GroupCounters {
    requests: AtomicU64,
    errors_5xx: AtomicU64,
    le_10ms: AtomicU64,
    bt_10_50ms: AtomicU64,
    bt_50_250ms: AtomicU64,
    bt_250_1000ms: AtomicU64,
    gt_1000ms: AtomicU64,
}

impl GroupCounters {
    fn record(&self, status: StatusCode, elapsed: Duration) {
        self.requests.fetch_add(1, Ordering::Relaxed);
        if status.is_server_error() {
            self.errors_5xx.fetch_add(1, Ordering::Relaxed);
        }
        let ms = Duration::from_millis;
        let bucket = if elapsed <= ms(10) {
            &self.le_10ms
        } else if elapsed <= ms(50) {
            &self.bt_10_50ms
        } else if elapsed <= ms(250) {
            &self.bt_50_250ms
        } else if elapsed <= ms(1_000) {
            &self.bt_250_1000ms
        } else {
            &self.gt_1000ms
        };
        bucket.fetch_add(1, Ordering::Relaxed);
    }

    fn snapshot(&self) -> RouteGroupSnapshot {
        RouteGroupSnapshot {
            requests: self.requests.load(Ordering::Relaxed),
            errors_5xx: self.errors_5xx.load(Ordering::Relaxed),
            latency_buckets_ms: LatencyBucketsSnapshot {
                le_10: self.le_10ms.load(Ordering::Relaxed),
                bt_10_50: self.bt_10_50ms.load(Ordering::Relaxed),
                bt_50_250: self.bt_50_250ms.load(Ordering::Relaxed),
                bt_250_1000: self.bt_250_1000ms.load(Ordering::Relaxed),
                gt_1000: self.gt_1000ms.load(Ordering::Relaxed),
            },
        }
    }
}

/// Non-overlapping latency histogram counts in milliseconds.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct LatencyBucketsSnapshot {
    pub le_10: u64,
    pub bt_10_50: u64,
    pub bt_50_250: u64,
    pub bt_250_1000: u64,
    pub gt_1000: u64,
}

/// Counters for one isolated route group.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RouteGroupSnapshot {
    pub requests: u64,
    pub errors_5xx: u64,
    pub latency_buckets_ms: LatencyBucketsSnapshot,
}

/// Per-route-group metrics map in fixed JSON keys.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RouteGroupsSnapshot {
    pub screens: RouteGroupSnapshot,
    pub titles: RouteGroupSnapshot,
    pub play: RouteGroupSnapshot,
    pub commands: RouteGroupSnapshot,
    pub auth: RouteGroupSnapshot,
    pub search: RouteGroupSnapshot,
    pub other: RouteGroupSnapshot,
}

/// Top-level JSON snapshot returned by `GET /internal/metrics`.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct InternalMetrics {
    pub max_in_flight_requests: usize,
    pub route_groups: RouteGroupsSnapshot,
}

/// Fixed-slot atomic counters for every route group.
#[derive(Debug, Default)]
pub struct RouteMetrics {
    groups: [GroupCounters; 7],
}

impl RouteMetrics {
    /// Record one completed HTTP response into its route group's counters.
    pub fn record(&self, group: RouteGroup, status: StatusCode, elapsed: Duration) {
        self.groups[group as usize].record(status, elapsed);
    }

    /// Counters are sampled independently and can differ by concurrent updates.
    #[must_use]
    pub fn snapshot(&self, max_in_flight_requests: usize) -> InternalMetrics {
        InternalMetrics {
            max_in_flight_requests,
            route_groups: RouteGroupsSnapshot {
                screens: self.groups[RouteGroup::Screens as usize].snapshot(),
                titles: self.groups[RouteGroup::Titles as usize].snapshot(),
                play: self.groups[RouteGroup::Play as usize].snapshot(),
                commands: self.groups[RouteGroup::Commands as usize].snapshot(),
                auth: self.groups[RouteGroup::Auth as usize].snapshot(),
                search: self.groups[RouteGroup::Search as usize].snapshot(),
                other: self.groups[RouteGroup::Other as usize].snapshot(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_groups_classify_and_accumulate_independently() {
        assert_eq!(
            RouteGroup::classify("/v1/screens/home"),
            RouteGroup::Screens
        );
        assert_eq!(RouteGroup::classify("/v1/nav"), RouteGroup::Screens);
        assert_eq!(RouteGroup::classify("/v1/more/cur"), RouteGroup::Screens);
        assert_eq!(
            RouteGroup::classify("/v1/titles/movie/1"),
            RouteGroup::Titles
        );
        assert_eq!(
            RouteGroup::classify("/v1/public/trending"),
            RouteGroup::Titles
        );
        assert_eq!(RouteGroup::classify("/v1/play"), RouteGroup::Play);
        assert_eq!(RouteGroup::classify("/v1/play/abc/marks"), RouteGroup::Play);
        assert_eq!(RouteGroup::classify("/v1/subtitles"), RouteGroup::Play);
        assert_eq!(RouteGroup::classify("/v1/commands"), RouteGroup::Commands);
        assert_eq!(
            RouteGroup::classify("/v1/profiles/me/settings"),
            RouteGroup::Commands
        );
        assert_eq!(RouteGroup::classify("/v1/auth/password"), RouteGroup::Auth);
        assert_eq!(RouteGroup::classify("/v1/profiles"), RouteGroup::Auth);
        assert_eq!(RouteGroup::classify("/v1/search"), RouteGroup::Search);
        assert_eq!(
            RouteGroup::classify("/v1/search/suggest"),
            RouteGroup::Search
        );
        assert_eq!(RouteGroup::classify("/v1/hello"), RouteGroup::Other);
        assert_eq!(RouteGroup::classify("/internal/metrics"), RouteGroup::Other);

        let metrics = RouteMetrics::default();
        for _ in 0..5 {
            metrics.record(
                RouteGroup::Screens,
                StatusCode::OK,
                Duration::from_millis(4),
            );
        }
        metrics.record(
            RouteGroup::Commands,
            StatusCode::INTERNAL_SERVER_ERROR,
            Duration::from_millis(120),
        );
        metrics.record(
            RouteGroup::Play,
            StatusCode::SERVICE_UNAVAILABLE,
            Duration::from_millis(1_250),
        );

        let snap = metrics.snapshot(2048);
        assert_eq!(snap.max_in_flight_requests, 2048);
        assert_eq!(snap.route_groups.screens.requests, 5);
        assert_eq!(snap.route_groups.screens.errors_5xx, 0);
        assert_eq!(snap.route_groups.screens.latency_buckets_ms.le_10, 5);

        assert_eq!(snap.route_groups.commands.requests, 1);
        assert_eq!(snap.route_groups.commands.errors_5xx, 1);
        assert_eq!(snap.route_groups.commands.latency_buckets_ms.bt_50_250, 1);

        assert_eq!(snap.route_groups.play.requests, 1);
        assert_eq!(snap.route_groups.play.errors_5xx, 1);
        assert_eq!(snap.route_groups.play.latency_buckets_ms.gt_1000, 1);
    }
}
