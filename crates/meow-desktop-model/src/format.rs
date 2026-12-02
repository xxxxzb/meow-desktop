//! Pure display formatters, region classification, Fake-IP checks, and secret redaction.

use crate::types::RegionCode;

/// Formats a bytes-per-second rate into `(numeric_str, unit)` matching the precision-instrument design.
#[must_use]
pub fn format_rate(bps: u64) -> (String, &'static str) {
    const MIB: f64 = 1_048_576.0;
    const KIB: f64 = 1_024.0;
    if bps >= 1_048_576 {
        let mb = bps as f64 / MIB;
        if mb >= 10.0 {
            (format!("{mb:.1}"), "MB/s")
        } else {
            (format!("{mb:.2}"), "MB/s")
        }
    } else if bps >= 1_024 {
        let kb = (bps as f64 / KIB).round() as u64;
        (kb.to_string(), "KB/s")
    } else {
        (bps.to_string(), "B/s")
    }
}

#[must_use]
pub fn format_rate_inline(bps: u64) -> String {
    let (v, u) = format_rate(bps);
    format!("{v} {u}")
}

/// Compact two-line menu bar rate format such as `"8.49M"` or `"656K"`.
#[must_use]
pub fn format_rate_compact(bps: u64) -> String {
    if bps >= 1_048_576 {
        let mb = bps as f64 / 1_048_576.0;
        if mb >= 10.0 {
            format!("{mb:.1}M")
        } else {
            format!("{mb:.2}M")
        }
    } else if bps >= 1_024 {
        let kb = (bps as f64 / 1_024.0).round() as u64;
        format!("{kb}K")
    } else {
        format!("{bps}B")
    }
}

/// Formats cumulative byte totals into `(numeric_str, unit)`.
#[must_use]
pub fn format_bytes_parts(bytes: u64) -> (String, &'static str) {
    const GIB: f64 = 1_073_741_824.0;
    const MIB: f64 = 1_048_576.0;
    const KIB: f64 = 1_024.0;
    if bytes >= 1_073_741_824 {
        (format!("{:.2}", bytes as f64 / GIB), "GB")
    } else if bytes >= 1_048_576 {
        let mb = bytes as f64 / MIB;
        if mb >= 100.0 {
            (format!("{mb:.0}"), "MB")
        } else {
            (format!("{mb:.1}"), "MB")
        }
    } else if bytes >= 1_024 {
        (format!("{:.0}", bytes as f64 / KIB), "KB")
    } else {
        (bytes.to_string(), "B")
    }
}

#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    let (v, u) = format_bytes_parts(bytes);
    format!("{v} {u}")
}

#[must_use]
pub fn format_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

#[must_use]
pub fn format_duration_short(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    }
}

/// Formats an integer with ASCII thousands separators (`1284` -> `"1,284"`).
#[must_use]
pub fn format_count(n: u64) -> String {
    let raw = n.to_string();
    let mut out = String::with_capacity(raw.len() + raw.len() / 3);
    for (idx, ch) in raw.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

/// Classifies a proxy node name into a region bucket using provider-agnostic keyword matching.
#[must_use]
pub fn classify_region(name: &str) -> RegionCode {
    let upper = name.to_ascii_uppercase();
    if name.contains("香港")
        || name.contains("🇭🇰")
        || contains_word(&upper, "HK")
        || upper.contains("HONG KONG")
    {
        RegionCode::Hk
    } else if name.contains("日本")
        || name.contains("东京")
        || name.contains("大阪")
        || name.contains("🇯🇵")
        || contains_word(&upper, "JP")
        || upper.contains("TOKYO")
        || upper.contains("JAPAN")
    {
        RegionCode::Jp
    } else if name.contains("新加坡")
        || name.contains("狮城")
        || name.contains("🇸🇬")
        || contains_word(&upper, "SG")
        || upper.contains("SINGAPORE")
    {
        RegionCode::Sg
    } else if name.contains("美国")
        || name.contains("洛杉矶")
        || name.contains("圣何塞")
        || name.contains("纽约")
        || name.contains("西雅图")
        || name.contains("🇺🇸")
        || contains_word(&upper, "US")
        || upper.contains("AMERICA")
    {
        RegionCode::Us
    } else if name.contains("台湾")
        || name.contains("台北")
        || name.contains("🇹🇼")
        || contains_word(&upper, "TW")
        || upper.contains("TAIWAN")
    {
        RegionCode::Tw
    } else if name.contains("英国")
        || name.contains("伦敦")
        || name.contains("德国")
        || name.contains("法兰克福")
        || name.contains("荷兰")
        || name.contains("法国")
        || name.contains("欧洲")
        || name.contains("🇬🇧")
        || name.contains("🇩🇪")
        || contains_word(&upper, "GB")
        || contains_word(&upper, "UK")
        || contains_word(&upper, "DE")
        || contains_word(&upper, "NL")
        || contains_word(&upper, "FR")
        || contains_word(&upper, "EU")
    {
        RegionCode::Eu
    } else {
        RegionCode::Other
    }
}

/// Two-letter badge shown on node tiles and exit cards (e.g. `JP`, `HK`, `GB`, `DE`).
#[must_use]
pub fn country_badge(name: &str) -> &'static str {
    let upper = name.to_ascii_uppercase();
    if name.contains("伦敦")
        || name.contains("英国")
        || name.contains("🇬🇧")
        || contains_word(&upper, "GB")
        || contains_word(&upper, "UK")
    {
        return "GB";
    }
    if name.contains("法兰克福")
        || name.contains("德国")
        || name.contains("🇩🇪")
        || contains_word(&upper, "DE")
    {
        return "DE";
    }
    if name.contains("荷兰") || name.contains("🇳🇱") || contains_word(&upper, "NL") {
        return "NL";
    }
    if name.contains("法国") || name.contains("🇫🇷") || contains_word(&upper, "FR") {
        return "FR";
    }
    classify_region(name).badge()
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    haystack
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| part == needle)
}

/// Returns true if an IPv4 string falls in RFC 2544 benchmark range `198.18.0.0/15` (standard Fake-IP pool).
#[must_use]
pub fn is_fake_ip(ip: &str) -> bool {
    let mut octets = ip.trim().split('.');
    let Some(a) = octets.next().and_then(|s| s.parse::<u8>().ok()) else {
        return false;
    };
    let Some(b) = octets.next().and_then(|s| s.parse::<u8>().ok()) else {
        return false;
    };
    let Some(_) = octets.next().and_then(|s| s.parse::<u8>().ok()) else {
        return false;
    };
    let Some(_) = octets.next().and_then(|s| s.parse::<u8>().ok()) else {
        return false;
    };
    octets.next().is_none() && a == 198 && (b == 18 || b == 19)
}

/// Redacts a subscription URL down to `scheme://host` so tokens/paths never leak into UI, logs, or errors.
#[must_use]
pub fn redact_subscription_url(url: &str) -> String {
    let trimmed = url.trim();
    if let Some((scheme, rest)) = trimmed.split_once("://") {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = authority.rsplit('@').next().unwrap_or(authority);
        if !host.is_empty() {
            return format!("{scheme}://{host}");
        }
    }
    "订阅链接".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_rates_bytes_and_counts() {
        assert_eq!(format_rate(13_002_342), ("12.4".into(), "MB/s"));
        assert_eq!(format_rate(966_656), ("944".into(), "KB/s"));
        assert_eq!(format_bytes(3_446_711_255), "3.21 GB");
        assert_eq!(format_count(1284), "1,284");
        assert_eq!(format_count(52341), "52,341");
        assert_eq!(format_uptime(3 * 3600 + 12 * 60 + 49), "03:12:49");
    }

    #[test]
    fn classifies_regions_and_fake_ip() {
        assert_eq!(classify_region("东京 03"), RegionCode::Jp);
        assert_eq!(country_badge("伦敦 01"), "GB");
        assert_eq!(country_badge("法兰克福 01"), "DE");
        assert!(is_fake_ip("198.18.0.42"));
        assert!(!is_fake_ip("120.92.78.97"));
        assert_eq!(
            redact_subscription_url(
                "https://user:secret@sub.example.com/api/v1/subscribe?token=abc"
            ),
            "https://sub.example.com"
        );
    }
}
