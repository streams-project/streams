//! Bounded, zip-bomb-safe extraction of subtitle files (`.srt`, `.vtt`, `.ass`, `.ssa`) from PK
//! zip archives.

use std::io::Read;

/// Maximum uncompressed size of any extracted subtitle entry (matches server `MAX_BYTES`).
pub const MAX_ZIP_ENTRY_BYTES: usize = 3_000_000;
/// Maximum number of archive entries inspected before refusing.
pub const MAX_ZIP_ENTRIES: usize = 256;

/// Why extracting a subtitle from a zip archive failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZipError {
    NotAZip,
    NoSubtitle,
    TooLarge,
    TooManyEntries,
    Corrupt,
}

fn is_subtitle_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let valid_ext = lower.ends_with(".srt")
        || lower.ends_with(".vtt")
        || lower.ends_with(".ass")
        || lower.ends_with(".ssa");
    valid_ext
        && !lower.starts_with("__macosx")
        && !lower.contains("/._")
        && !lower.starts_with('.')
        && !lower.ends_with('/')
}

fn inflate_bounded(compressed: &[u8], method: u16, max_bytes: usize) -> Result<Vec<u8>, ZipError> {
    match method {
        0 => {
            if compressed.len() > max_bytes {
                return Err(ZipError::TooLarge);
            }
            Ok(compressed.to_vec())
        }
        8 => {
            let mut decoder = flate2::read::DeflateDecoder::new(compressed);
            let mut out = Vec::new();
            decoder
                .by_ref()
                .take(max_bytes as u64 + 1)
                .read_to_end(&mut out)
                .map_err(|_| ZipError::Corrupt)?;
            if out.len() > max_bytes {
                return Err(ZipError::TooLarge);
            }
            Ok(out)
        }
        _ => Err(ZipError::Corrupt),
    }
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let slice: [u8; 2] = bytes.get(at..at + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(slice))
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let slice: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(slice))
}

struct ZipEntry<'a> {
    name: String,
    method: u16,
    uncompressed_hint: usize,
    compressed: &'a [u8],
}

fn list_central_directory(zip_bytes: &[u8]) -> Result<Vec<ZipEntry<'_>>, ZipError> {
    let len = zip_bytes.len();
    if len < 22 {
        return Err(ZipError::NotAZip);
    }
    let min_search = len.saturating_sub(65_536 + 22);
    let eocd = (min_search..=len - 22)
        .rev()
        .find(|&i| zip_bytes.get(i..i + 4) == Some(b"PK\x05\x06"))
        .ok_or(ZipError::Corrupt)?;

    let cd_size = read_u32(zip_bytes, eocd + 12).ok_or(ZipError::Corrupt)? as usize;
    let cd_offset = read_u32(zip_bytes, eocd + 16).ok_or(ZipError::Corrupt)? as usize;
    let cd_end = cd_offset.checked_add(cd_size).ok_or(ZipError::Corrupt)?;
    if cd_end > len {
        return Err(ZipError::Corrupt);
    }

    let mut entries = Vec::new();
    let mut cur = cd_offset;
    let mut count = 0usize;
    while cur + 46 <= cd_end {
        if zip_bytes.get(cur..cur + 4) != Some(b"PK\x01\x02") {
            break;
        }
        count += 1;
        if count > MAX_ZIP_ENTRIES {
            return Err(ZipError::TooManyEntries);
        }
        let method = read_u16(zip_bytes, cur + 10).ok_or(ZipError::Corrupt)?;
        let comp_size = read_u32(zip_bytes, cur + 20).ok_or(ZipError::Corrupt)? as usize;
        let uncomp_size = read_u32(zip_bytes, cur + 24).ok_or(ZipError::Corrupt)? as usize;
        let fn_len = read_u16(zip_bytes, cur + 28).ok_or(ZipError::Corrupt)? as usize;
        let extra_len = read_u16(zip_bytes, cur + 30).ok_or(ZipError::Corrupt)? as usize;
        let comm_len = read_u16(zip_bytes, cur + 32).ok_or(ZipError::Corrupt)? as usize;
        let local_offset = read_u32(zip_bytes, cur + 42).ok_or(ZipError::Corrupt)? as usize;

        let name_end = cur
            .checked_add(46)
            .and_then(|v| v.checked_add(fn_len))
            .ok_or(ZipError::Corrupt)?;
        if name_end > cd_end {
            return Err(ZipError::Corrupt);
        }
        let name = String::from_utf8_lossy(&zip_bytes[cur + 46..name_end]).into_owned();
        if is_subtitle_filename(&name)
            && local_offset.checked_add(30).is_some_and(|end| end <= len)
            && zip_bytes.get(local_offset..local_offset + 4) == Some(b"PK\x03\x04")
        {
            let local_fn =
                read_u16(zip_bytes, local_offset + 26).ok_or(ZipError::Corrupt)? as usize;
            let local_extra =
                read_u16(zip_bytes, local_offset + 28).ok_or(ZipError::Corrupt)? as usize;
            let data_start = local_offset
                .checked_add(30)
                .and_then(|v| v.checked_add(local_fn))
                .and_then(|v| v.checked_add(local_extra))
                .ok_or(ZipError::Corrupt)?;
            let data_end = data_start.checked_add(comp_size).ok_or(ZipError::Corrupt)?;
            if data_end <= len {
                entries.push(ZipEntry {
                    name,
                    method,
                    uncompressed_hint: uncomp_size,
                    compressed: &zip_bytes[data_start..data_end],
                });
            }
        }
        cur = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comm_len))
            .ok_or(ZipError::Corrupt)?;
    }
    Ok(entries)
}

fn list_local_headers(zip_bytes: &[u8]) -> Result<Vec<ZipEntry<'_>>, ZipError> {
    let mut entries = Vec::new();
    let mut cursor = 0usize;
    let len = zip_bytes.len();
    let mut count = 0usize;
    while cursor + 30 <= len {
        if zip_bytes.get(cursor..cursor + 4) != Some(b"PK\x03\x04") {
            break;
        }
        count += 1;
        if count > MAX_ZIP_ENTRIES {
            return Err(ZipError::TooManyEntries);
        }
        let method = read_u16(zip_bytes, cursor + 8).ok_or(ZipError::Corrupt)?;
        let comp_size = read_u32(zip_bytes, cursor + 18).ok_or(ZipError::Corrupt)? as usize;
        let uncomp_size = read_u32(zip_bytes, cursor + 22).ok_or(ZipError::Corrupt)? as usize;
        let fn_len = read_u16(zip_bytes, cursor + 26).ok_or(ZipError::Corrupt)? as usize;
        let extra_len = read_u16(zip_bytes, cursor + 28).ok_or(ZipError::Corrupt)? as usize;
        let name_end = cursor
            .checked_add(30)
            .and_then(|v| v.checked_add(fn_len))
            .ok_or(ZipError::Corrupt)?;
        let data_start = name_end.checked_add(extra_len).ok_or(ZipError::Corrupt)?;
        if data_start > len {
            break;
        }
        let name = String::from_utf8_lossy(&zip_bytes[cursor + 30..name_end]).into_owned();
        let data_end = if comp_size > 0 {
            data_start.checked_add(comp_size).filter(|&end| end <= len)
        } else {
            None
        };
        if is_subtitle_filename(&name) {
            let compressed = match data_end {
                Some(end) => &zip_bytes[data_start..end],
                None => &zip_bytes[data_start..],
            };
            entries.push(ZipEntry {
                name,
                method,
                uncompressed_hint: uncomp_size,
                compressed,
            });
        }
        match data_end {
            Some(end) => cursor = end,
            None => break,
        }
    }
    Ok(entries)
}

/// Strict season/episode token match inside a release or archive filename (e.g. `S01E02`, `1x02`,
/// `Season 1 Episode 2`). Rejects files naming a different season or a prefix like `E01` vs `E11`.
#[must_use]
pub fn matches_episode_filename(name: &str, season: u32, episode: u32) -> bool {
    let bytes = name.as_bytes();
    let len = bytes.len();
    let lower: Vec<u8> = bytes.iter().map(u8::to_ascii_lowercase).collect();

    let is_sep = |idx: usize| !lower[idx].is_ascii_alphanumeric();
    let parse_digits = |mut i: usize| -> Option<(u32, usize)> {
        let start = i;
        while i < len && lower[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
        let val = std::str::from_utf8(&lower[start..i])
            .ok()?
            .parse::<u32>()
            .ok()?;
        Some((val, i))
    };

    let mut seen_season: Option<u32> = None;
    let mut matched_exact = false;
    let mut matched_ep_only = false;

    for i in 0..len {
        let boundary_before = i == 0 || is_sep(i - 1);
        if !boundary_before {
            continue;
        }
        // Pattern 1: S01E02 / S1.E2 / Season 1 Episode 2
        if lower[i] == b's' {
            let mut j = i + 1;
            if lower.get(i..i + 6) == Some(b"season") {
                j = i + 6;
            }
            while j < len && matches!(lower[j], b' ' | b'.' | b'-' | b'_') {
                j += 1;
            }
            if let Some((s_val, mut k)) = parse_digits(j) {
                seen_season.get_or_insert(s_val);
                while k < len && matches!(lower[k], b' ' | b'.' | b'-' | b'_') {
                    k += 1;
                }
                if k < len && lower[k] == b'e' {
                    let mut m = k + 1;
                    if lower.get(k..k + 7) == Some(b"episode") {
                        m = k + 7;
                    } else if lower.get(k..k + 2) == Some(b"ep") {
                        m = k + 2;
                    }
                    while m < len && matches!(lower[m], b' ' | b'.' | b'-' | b'_') {
                        m += 1;
                    }
                    if let Some((e_val, end)) = parse_digits(m)
                        && (end == len || !lower[end].is_ascii_digit())
                        && s_val == season
                        && e_val == episode
                    {
                        matched_exact = true;
                    }
                }
            }
        }
        // Pattern 2: 1x02
        if lower[i].is_ascii_digit()
            && let Some((s_val, k)) = parse_digits(i)
            && k < len
            && lower[k] == b'x'
            && let Some((e_val, end)) = parse_digits(k + 1)
            && (end == len || !lower[end].is_ascii_digit())
        {
            seen_season.get_or_insert(s_val);
            if s_val == season && e_val == episode {
                matched_exact = true;
            }
        }
        // Pattern 3: standalone E02 / Ep02 / Episode 02
        if lower[i] == b'e' {
            let mut m = i + 1;
            if lower.get(i..i + 7) == Some(b"episode") {
                m = i + 7;
            } else if lower.get(i..i + 2) == Some(b"ep") {
                m = i + 2;
            }
            while m < len && matches!(lower[m], b' ' | b'.' | b'-' | b'_') {
                m += 1;
            }
            if let Some((e_val, end)) = parse_digits(m)
                && (end == len || !lower[end].is_ascii_digit())
                && e_val == episode
            {
                matched_ep_only = true;
            }
        }
    }

    if matched_exact {
        return true;
    }
    if matched_ep_only && seen_season.is_none_or(|s| s == season) {
        return true;
    }
    false
}

/// Extract the matching subtitle entry (or first subtitle entry for movies) from a PK zip archive,
/// enforcing a strict `max_bytes` decompression cap to defeat zip bombs.
///
/// # Errors
/// Returns [`ZipError`] if the payload is not a zip archive, exceeds `max_bytes` or
/// `MAX_ZIP_ENTRIES`, is corrupt, or contains no matching subtitle file.
pub fn extract_subtitle_from_zip(
    zip_bytes: &[u8],
    episode: Option<(u32, u32)>,
    max_bytes: usize,
) -> Result<(String, Vec<u8>), ZipError> {
    if zip_bytes.len() < 30 || zip_bytes.get(0..4) != Some(b"PK\x03\x04") {
        return Err(ZipError::NotAZip);
    }
    let entries = match list_central_directory(zip_bytes) {
        Ok(found) if !found.is_empty() => found,
        Ok(_) => list_local_headers(zip_bytes)?,
        Err(ZipError::TooManyEntries) => return Err(ZipError::TooManyEntries),
        Err(_) => list_local_headers(zip_bytes)?,
    };
    if entries.is_empty() {
        return Err(ZipError::NoSubtitle);
    }

    let chosen = if let Some((season, ep)) = episode {
        if let Some(entry) = entries
            .iter()
            .find(|entry| matches_episode_filename(&entry.name, season, ep))
        {
            entry
        } else if entries.len() == 1 {
            &entries[0]
        } else {
            return Err(ZipError::NoSubtitle);
        }
    } else {
        &entries[0]
    };

    if chosen.uncompressed_hint > max_bytes {
        return Err(ZipError::TooLarge);
    }
    let bytes = inflate_bounded(chosen.compressed, chosen.method, max_bytes)?;
    Ok((chosen.name.clone(), bytes))
}
