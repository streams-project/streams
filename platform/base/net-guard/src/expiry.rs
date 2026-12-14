//! Explicit expiry hints from media URLs and calendar conversion for HTTP dates.

/// Expiry hints may shorten reuse. They never grant access or extend policy limits.
/// Ignore fragments, which are not sent to the origin. Use the earliest explicit
/// deadline even when a provider supplies multiple signing schemes.
#[must_use]
pub fn url_expiry_ms(url: &str) -> Option<u64> {
    let (_, query) = url.split('#').next()?.split_once('?')?;
    let mut earliest = None;
    let mut signed_at = None;
    let mut valid_for = None;
    let remember = |slot: &mut Option<u64>, value: u64| {
        *slot = Some(slot.map_or(value, |old| old.min(value)));
    };
    for pair in query.split('&') {
        let Some((name, value)) = pair.split_once('=') else {
            continue;
        };
        let name = name.trim();
        let value = value.trim();
        if name.eq_ignore_ascii_case("expires") || name.eq_ignore_ascii_case("exp") {
            if let Ok(seconds) = value.parse() {
                remember(&mut earliest, seconds);
            }
        } else if name.eq_ignore_ascii_case("hdnts") {
            for field in value.split('~') {
                if let Some(("exp", seconds)) = field.split_once('=')
                    && let Ok(seconds) = seconds.parse()
                {
                    remember(&mut earliest, seconds);
                }
            }
        } else if name.eq_ignore_ascii_case("x-amz-date") {
            if let Some(seconds) = signing_time(value) {
                remember(&mut signed_at, seconds);
            }
        } else if name.eq_ignore_ascii_case("x-amz-expires")
            && let Ok(seconds) = value.parse()
        {
            remember(&mut valid_for, seconds);
        }
    }
    if let (Some(start), Some(duration)) = (signed_at, valid_for)
        && let Some(end) = start.checked_add(duration)
    {
        remember(&mut earliest, end);
    }
    // Integer values on the public wire must remain exactly representable.
    earliest?.checked_mul(1_000).filter(|&end| end < (1 << 53))
}

fn signing_time(value: &str) -> Option<u64> {
    if value.len() != 16
        || !value.is_ascii()
        || value.as_bytes()[8] != b'T'
        || !value.ends_with('Z')
    {
        return None;
    }
    let hour = value[9..11].parse().ok()?;
    let minute = value[11..13].parse().ok()?;
    let second = value[13..15].parse().ok()?;
    if hour >= 24 || minute >= 60 || second >= 60 {
        return None;
    }
    unix_timestamp(
        value[..4].parse().ok()?,
        value[4..6].parse().ok()?,
        value[6..8].parse().ok()?,
        (hour, minute, second),
    )?
    .try_into()
    .ok()
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Convert a proleptic Gregorian `(year, month, day)` date to days since `1970-01-01`.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let d = i64::from(day);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Convert Gregorian calendar fields to UTC Unix seconds. Supports HTTP leap-second notation.
#[must_use]
pub fn unix_timestamp(year: i64, month: u32, day: u32, hms: (u32, u32, u32)) -> Option<i64> {
    if !(1970..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || hms.0 >= 24
        || hms.1 >= 60
        || hms.2 > 60
    {
        return None;
    }
    let max_day = days_in_month(year, month);
    if day == 0 || day > max_day {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let secs_of_day = i64::from(hms.0) * 3600 + i64::from(hms.1) * 60 + i64::from(hms.2);
    days.checked_mul(86_400)?.checked_add(secs_of_day)
}
