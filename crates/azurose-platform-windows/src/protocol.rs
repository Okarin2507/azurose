//! Pure, cross-platform Windows integration helpers: single-instance pipe/mutex naming,
//! wire protocol encode/decode, tray tooltip clamping, and SMTC TimeSpan conversion.

use std::path::Path;

/// Maximum wire payload read from one secondary-instance pipe connection (64 KiB).
pub const MAX_WIRE_BYTES: usize = 64 * 1024;
/// Maximum UTF-16 code units in `NOTIFYICONDATAW::szTip` (excluding trailing NUL).
pub const MAX_TRAY_TOOLTIP_UTF16: usize = 127;

/// Message forwarded from a second launch to the running primary instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SingleInstanceCommand {
    Raise,
    OpenUris(Vec<String>),
}

/// Stable 64-bit FNV-1a hash used to scope mutex/pipe names per app data directory.
pub(crate) fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn app_dir_hash(app_dir: &Path) -> u64 {
    // Normalize case and separators so `C:\Users\A\.azurose` and `c:/users/a/.azurose` map to
    // the same single-instance lock on case-insensitive Windows volumes.
    let norm = app_dir
        .to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase();
    fnv1a_64(norm.as_bytes())
}

/// Per-session Win32 named mutex name (`Local\azurose-instance-<hash16>`).
pub fn mutex_name(app_dir: &Path) -> String {
    format!("Local\\azurose-instance-{:016x}", app_dir_hash(app_dir))
}

/// Per-app-dir Win32 named pipe path (`\\.\pipe\azurose-instance-<hash16>`).
pub fn pipe_name(app_dir: &Path) -> String {
    format!(r"\\.\pipe\azurose-instance-{:016x}", app_dir_hash(app_dir))
}

/// Encodes launch arguments into the line-delimited wire protocol without ever splitting UTF-8.
pub fn encode_launch_args(args: &[String]) -> Vec<u8> {
    let mut out = String::new();
    let mut any_open = false;
    for arg in args {
        let trimmed = arg.trim();
        if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.contains(['\r', '\n', '\0']) {
            continue;
        }
        let line_len = "OPEN:".len() + trimmed.len() + 1;
        if out.len() + line_len > MAX_WIRE_BYTES {
            break;
        }
        out.push_str("OPEN:");
        out.push_str(trimmed);
        out.push('\n');
        any_open = true;
    }
    if !any_open {
        out.push_str("RAISE\n");
    }
    out.into_bytes()
}

/// Parses a wire payload received from a secondary launch.
pub fn parse_wire_payload(raw: &[u8]) -> Option<SingleInstanceCommand> {
    let text = std::str::from_utf8(raw).ok()?;
    let mut uris = Vec::new();
    let mut saw_raise = false;
    for line in text.lines() {
        let line = line.trim();
        if line == "RAISE" {
            saw_raise = true;
        } else if let Some(uri) = line.strip_prefix("OPEN:") {
            let uri = uri.trim();
            if !uri.is_empty() && !uri.contains('\0') {
                uris.push(uri.to_owned());
            }
        }
    }
    if !uris.is_empty() {
        Some(SingleInstanceCommand::OpenUris(uris))
    } else if saw_raise {
        Some(SingleInstanceCommand::Raise)
    } else {
        None
    }
}

/// Clamps a tray tooltip to `NOTIFYICONDATAW::szTip`'s 127 UTF-16 code unit limit (preserving
/// UTF-16 surrogate pairs and adding an ellipsis when truncated).
pub fn clamp_tooltip(title: &str) -> String {
    let total_u16: usize = title.chars().map(char::len_utf16).sum();
    if total_u16 <= MAX_TRAY_TOOLTIP_UTF16 {
        return title.to_owned();
    }
    let budget = MAX_TRAY_TOOLTIP_UTF16.saturating_sub(1); // reserve 1 UTF-16 unit for '…'
    let mut out = String::new();
    let mut used = 0;
    for ch in title.chars() {
        let w = ch.len_utf16();
        if used + w > budget {
            break;
        }
        out.push(ch);
        used += w;
    }
    out.push('…');
    out
}

/// Converts microseconds (Azurose `MediaSession`) to WinRT `TimeSpan.Duration` (100-ns ticks).
pub fn us_to_timespan_100ns(us: i64) -> i64 {
    us.max(0).saturating_mul(10)
}

/// Converts WinRT `TimeSpan.Duration` (100-ns ticks) back to microseconds.
pub fn timespan_100ns_to_us(ticks_100ns: i64) -> i64 {
    ticks_100ns.max(0) / 10
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutex_and_pipe_names_are_case_and_separator_invariant() {
        let a = Path::new(r"C:\Users\Okarin\AppData\Roaming\Azurose\");
        let b = Path::new("c:/users/okarin/appdata/roaming/azurose");
        assert_eq!(mutex_name(a), mutex_name(b));
        assert_eq!(pipe_name(a), pipe_name(b));
        assert!(mutex_name(a).starts_with(r"Local\azurose-instance-"));
        assert!(pipe_name(a).starts_with(r"\\.\pipe\azurose-instance-"));
    }

    #[test]
    fn wire_protocol_round_trips_raise_and_open_uris() {
        let raise = encode_launch_args(&[]);
        assert_eq!(parse_wire_payload(&raise), Some(SingleInstanceCommand::Raise));

        let flags_only = encode_launch_args(&["--minimized".to_owned(), "  ".to_owned()]);
        assert_eq!(
            parse_wire_payload(&flags_only),
            Some(SingleInstanceCommand::Raise)
        );

        let paths = vec![
            r"C:\Music\01.flac".to_owned(),
            "bad\ninjection".to_owned(),
            r"D:\Albums\02.mp3".to_owned(),
        ];
        let payload = encode_launch_args(&paths);
        assert_eq!(
            parse_wire_payload(&payload),
            Some(SingleInstanceCommand::OpenUris(vec![
                r"C:\Music\01.flac".to_owned(),
                r"D:\Albums\02.mp3".to_owned(),
            ]))
        );
    }

    #[test]
    fn tooltip_clamps_to_utf16_limit_without_splitting_surrogates() {
        let short = "Azurose — Track";
        assert_eq!(clamp_tooltip(short), short);

        // 100 emoji (each 2 UTF-16 code units = 200 units) must clamp <= 127 UTF-16 units.
        let emoji = "🎵".repeat(100);
        let clamped = clamp_tooltip(&emoji);
        let u16_len: usize = clamped.chars().map(char::len_utf16).sum();
        assert!(u16_len <= MAX_TRAY_TOOLTIP_UTF16);
        assert!(clamped.ends_with('…'));
    }

    #[test]
    fn timespan_conversion_clamps_negative_and_scales_by_10() {
        assert_eq!(us_to_timespan_100ns(-50), 0);
        assert_eq!(us_to_timespan_100ns(1_500_000), 15_000_000);
        assert_eq!(timespan_100ns_to_us(15_000_000), 1_500_000);
        assert_eq!(timespan_100ns_to_us(-10), 0);
    }
}
