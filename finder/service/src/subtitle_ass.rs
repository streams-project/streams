//! Detection and conversion of SubStation Alpha (`.ass` / `.ssa`) subtitles into clean WebVTT so
//! downstream players and the server subtitle cleaner can consume anime and fansub tracks directly.

/// True when raw subtitle bytes look like an ASS/SSA script.
#[must_use]
pub fn is_ass_or_ssa(bytes: &[u8]) -> bool {
    let head = std::str::from_utf8(&bytes[..bytes.len().min(4096)]).unwrap_or("");
    let lower = head.to_ascii_lowercase();
    lower.contains("[script info]") || (lower.contains("[events]") && lower.contains("dialogue:"))
}

/// Convert ASS timestamp `H:MM:SS.cs` (centiseconds) into WebVTT `HH:MM:SS.mmm`.
fn convert_timestamp(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let mut parts = trimmed.split(':');
    let hours: u32 = parts.next()?.parse().ok()?;
    let minutes: u32 = parts.next()?.parse().ok()?;
    let sec_part = parts.next()?;
    let (secs_str, frac_str) = sec_part
        .split_once('.')
        .or_else(|| sec_part.split_once(','))?;
    let secs: u32 = secs_str.parse().ok()?;
    let ms: u32 = match frac_str.len() {
        1 => frac_str.parse::<u32>().ok()? * 100,
        2 => frac_str.parse::<u32>().ok()? * 10,
        3 => frac_str.parse::<u32>().ok()?,
        _ => frac_str.get(..3)?.parse::<u32>().ok()?,
    };
    Some(format!("{hours:02}:{minutes:02}:{secs:02}.{ms:03}"))
}

/// Strip `{...}` override blocks and check if the cue is a vector drawing command (`\p1`..`\p9`).
fn clean_ass_text(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    let mut drawing_mode = false;

    while let Some(ch) = chars.next() {
        if ch == '{' {
            let mut tag = String::new();
            for inner in chars.by_ref() {
                if inner == '}' {
                    break;
                }
                tag.push(inner);
            }
            let lower = tag.to_ascii_lowercase();
            // `\p1`..`\p9` turns on vector drawing coordinates; `\p0` turns it off.
            if lower.contains("\\p0") {
                drawing_mode = false;
            } else if lower.contains("\\p1")
                || lower.contains("\\p2")
                || lower.contains("\\p3")
                || lower.contains("\\p4")
                || lower.contains("\\p5")
                || lower.contains("\\p6")
                || lower.contains("\\p7")
                || lower.contains("\\p8")
                || lower.contains("\\p9")
            {
                drawing_mode = true;
            }
            continue;
        }
        if drawing_mode {
            continue;
        }
        if ch == '\\'
            && let Some(&next) = chars.peek()
        {
            match next {
                'N' | 'n' => {
                    chars.next();
                    out.push('\n');
                    continue;
                }
                'h' => {
                    chars.next();
                    out.push(' ');
                    continue;
                }
                _ => {}
            }
        }
        out.push(ch);
    }

    let cleaned = out
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<&str>>()
        .join("\n");
    (!cleaned.is_empty()).then_some(cleaned)
}

/// Convert an `.ass` or `.ssa` script into a clean `WEBVTT` string.
#[must_use]
pub fn ass_to_vtt(input: &str) -> String {
    let text = input
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");

    let mut in_events = false;
    let mut start_idx = 1usize;
    let mut end_idx = 2usize;
    let mut text_idx = 9usize;
    let mut cues: Vec<(String, String, String)> = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_events = line.eq_ignore_ascii_case("[events]");
            continue;
        }
        if !in_events {
            continue;
        }
        if let Some(rest) = line
            .strip_prefix("Format:")
            .or_else(|| line.strip_prefix("format:"))
        {
            let cols: Vec<String> = rest
                .split(',')
                .map(|c| c.trim().to_ascii_lowercase())
                .collect();
            if let Some(pos) = cols.iter().position(|c| c == "start") {
                start_idx = pos;
            }
            if let Some(pos) = cols.iter().position(|c| c == "end") {
                end_idx = pos;
            }
            if let Some(pos) = cols.iter().position(|c| c == "text") {
                text_idx = pos;
            }
            continue;
        }
        let Some(rest) = line
            .strip_prefix("Dialogue:")
            .or_else(|| line.strip_prefix("dialogue:"))
        else {
            continue;
        };
        // Split into `text_idx + 1` fields so commas inside dialogue text stay intact.
        let parts: Vec<&str> = rest.splitn(text_idx + 1, ',').collect();
        if parts.len() <= text_idx {
            continue;
        }
        let (Some(start), Some(end)) = (
            convert_timestamp(parts[start_idx]),
            convert_timestamp(parts[end_idx]),
        ) else {
            continue;
        };
        if end <= start {
            continue;
        }
        if let Some(cleaned) = clean_ass_text(parts[text_idx]) {
            cues.push((start, end, cleaned));
        }
    }

    cues.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let mut out = String::from("WEBVTT\n\n");
    for (start, end, body) in cues {
        out.push_str(&start);
        out.push_str(" --> ");
        out.push_str(&end);
        out.push('\n');
        out.push_str(&body);
        out.push_str("\n\n");
    }
    out
}
