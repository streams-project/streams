//! Privacy-preserving device telemetry bucketing.
//!
//! Collapses raw `User-Agent` strings and exact `WxH` screen dimensions into coarse OS family,
//! application class, and resolution tier labels so fingerprinting strings are never persisted.

use serde::{Deserialize, Serialize};

/// Coarse operating-system family derived from a `User-Agent` string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OsFamily {
    Windows,
    Macos,
    Ios,
    Android,
    Linux,
    Other,
}

impl OsFamily {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Macos => "macos",
            Self::Ios => "ios",
            Self::Android => "android",
            Self::Linux => "linux",
            Self::Other => "other",
        }
    }
}

/// Coarse client application class derived from a `User-Agent` string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppClass {
    TvApp,
    MobileApp,
    DesktopApp,
    WebBrowser,
    Other,
}

impl AppClass {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::TvApp => "tv_app",
            Self::MobileApp => "mobile_app",
            Self::DesktopApp => "desktop_app",
            Self::WebBrowser => "web_browser",
            Self::Other => "other",
        }
    }
}

/// Coarse resolution tier derived from a screen size string (`WxH`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenTier {
    Sd,
    Hd,
    Fhd,
    #[serde(rename = "4k")]
    FourK,
    Unknown,
}

impl ScreenTier {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Sd => "sd",
            Self::Hd => "hd",
            Self::Fhd => "fhd",
            Self::FourK => "4k",
            Self::Unknown => "unknown",
        }
    }
}

/// Coarse, non-fingerprinting device summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CoarseDeviceTelemetry {
    pub os_family: OsFamily,
    pub app_class: AppClass,
    pub screen_tier: ScreenTier,
}

impl CoarseDeviceTelemetry {
    /// Canonical coarse summary label (e.g. `"macos/web_browser/fhd"`).
    #[must_use]
    pub fn label(self) -> String {
        format!(
            "{}/{}/{}",
            self.os_family.word(),
            self.app_class.word(),
            self.screen_tier.word()
        )
    }
}

/// Bucket raw `user_agent` and `screen` telemetry into coarse non-identifying categories.
#[must_use]
pub fn bucket_device_telemetry(
    user_agent: Option<&str>,
    screen: Option<&str>,
) -> CoarseDeviceTelemetry {
    CoarseDeviceTelemetry {
        os_family: bucket_os(user_agent),
        app_class: bucket_app_class(user_agent),
        screen_tier: bucket_screen(screen),
    }
}

/// Collapse a raw `User-Agent` into a coarse [`OsFamily`].
#[must_use]
pub fn bucket_os(user_agent: Option<&str>) -> OsFamily {
    let Some(raw) = user_agent else {
        return OsFamily::Other;
    };
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return OsFamily::Other;
    }
    if lower.contains("iphone")
        || lower.contains("ipad")
        || lower.contains("ipod")
        || lower.contains("cfnetwork")
        || lower.contains("darwin") && lower.contains("ios")
        || lower.contains("tvos")
    {
        OsFamily::Ios
    } else if lower.contains("android") {
        OsFamily::Android
    } else if lower.contains("windows") || lower.contains("win64") || lower.contains("win32") {
        OsFamily::Windows
    } else if lower.contains("mac os x") || lower.contains("macintosh") || lower.contains("macos")
    {
        OsFamily::Macos
    } else if lower.contains("linux") || lower.contains("x11") {
        OsFamily::Linux
    } else {
        OsFamily::Other
    }
}

/// Collapse a raw `User-Agent` into a coarse [`AppClass`].
#[must_use]
pub fn bucket_app_class(user_agent: Option<&str>) -> AppClass {
    let Some(raw) = user_agent else {
        return AppClass::Other;
    };
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return AppClass::Other;
    }
    if lower.contains("roku")
        || lower.contains("appletv")
        || lower.contains("tvos")
        || lower.contains("androidtv")
        || lower.contains("android tv")
        || lower.contains("xbox")
        || lower.contains("smart-tv")
        || lower.contains("tizen")
        || lower.contains("webos")
    {
        AppClass::TvApp
    } else if lower.contains("tauri")
        || lower.contains("electron")
        || lower.contains("streams-desktop")
    {
        AppClass::DesktopApp
    } else if lower.contains("streams-ios")
        || lower.contains("streams-android")
        || lower.contains("okhttp")
        || lower.contains("alamofire")
        || lower.contains("dalvik")
    {
        AppClass::MobileApp
    } else if lower.contains("mozilla/")
        || lower.contains("chrome/")
        || lower.contains("safari/")
        || lower.contains("firefox/")
        || lower.contains("edg/")
    {
        AppClass::WebBrowser
    } else {
        AppClass::Other
    }
}

/// Collapse a raw screen resolution string (e.g. `"1920x1080"`) into a coarse [`ScreenTier`].
#[must_use]
pub fn bucket_screen(screen: Option<&str>) -> ScreenTier {
    let Some(raw) = screen else {
        return ScreenTier::Unknown;
    };
    let trimmed = raw.trim().to_ascii_lowercase();
    let Some((w_str, h_str)) = trimmed.split_once('x') else {
        return ScreenTier::Unknown;
    };
    let (Ok(w), Ok(h)) = (w_str.trim().parse::<u32>(), h_str.trim().parse::<u32>()) else {
        return ScreenTier::Unknown;
    };
    if w == 0 || h == 0 {
        return ScreenTier::Unknown;
    }
    let long = w.max(h);
    let short = w.min(h);
    if long >= 3840 || short >= 2160 {
        ScreenTier::FourK
    } else if long >= 1920 || short >= 1080 {
        ScreenTier::Fhd
    } else if long >= 1280 || short >= 720 {
        ScreenTier::Hd
    } else {
        ScreenTier::Sd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_user_agents_without_retaining_fingerprints() {
        let mac_browser = bucket_device_telemetry(
            Some("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5_1) AppleWebKit/605.1.15 Safari/605.1.15"),
            Some("2560x1440"),
        );
        assert_eq!(mac_browser.os_family, OsFamily::Macos);
        assert_eq!(mac_browser.app_class, AppClass::WebBrowser);
        assert_eq!(mac_browser.screen_tier, ScreenTier::Fhd);
        assert_eq!(mac_browser.label(), "macos/web_browser/fhd");

        let tv = bucket_device_telemetry(
            Some("StreamsTV/2.1 (AndroidTV; SHIELD Android TV Build/SR1A)"),
            Some("3840x2160"),
        );
        assert_eq!(tv.os_family, OsFamily::Android);
        assert_eq!(tv.app_class, AppClass::TvApp);
        assert_eq!(tv.screen_tier, ScreenTier::FourK);

        let mobile = bucket_device_telemetry(Some("Streams-iOS/1.0 CFNetwork/1494"), Some("390x844"));
        assert_eq!(mobile.os_family, OsFamily::Ios);
        assert_eq!(mobile.screen_tier, ScreenTier::Sd);

        let hd = bucket_device_telemetry(Some("Mozilla/5.0 (X11; Linux x86_64) Firefox/128.0"), Some("1366x768"));
        assert_eq!(hd.os_family, OsFamily::Linux);
        assert_eq!(hd.app_class, AppClass::WebBrowser);
        assert_eq!(hd.screen_tier, ScreenTier::Hd);

        let unknown = bucket_device_telemetry(None, Some("not-a-screen"));
        assert_eq!(unknown.os_family, OsFamily::Other);
        assert_eq!(unknown.app_class, AppClass::Other);
        assert_eq!(unknown.screen_tier, ScreenTier::Unknown);
    }
}
