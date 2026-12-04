//! Pure traffic split-attribution, local hourly bucketing, 90-day retention, and node multiplier engine.
//!
//! This module performs zero I/O and depends on no external time crates: callers supply explicit
//! `unix_secs` and `tz_offset_secs` (seconds east of UTC), keeping all calculations deterministic.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::api::ConnectionsSnapshot;

/// Default retention horizon for local hourly traffic buckets (90 days).
pub const TRAFFIC_RETENTION_DAYS: i64 = 90;

/// Retention horizon in local hours (`90 * 24 = 2160`).
pub const TRAFFIC_RETENTION_HOURS: i64 = TRAFFIC_RETENTION_DAYS * 24;

/// Seconds per hour.
pub const SECS_PER_HOUR: i64 = 3_600;

/// Seconds per civil day (without leap seconds).
pub const SECS_PER_DAY: i64 = 86_400;

/// Scaling factor for [`NodeMultiplier`] (`1000` represents `1.0x`).
pub const MULTIPLIER_SCALE: u32 = 1_000;

/// Upper bound accepted by [`parse_node_multiplier`] (`20.0x`), filtering out architecture/cipher tokens
/// such as `x32`, `x64`, `x86`, `x509`, and `x25519`.
pub const MAX_PARSED_MULTIPLIER_MILLI: u32 = 20 * MULTIPLIER_SCALE;

/// Returns `true` if `year` is a leap year in the proleptic Gregorian calendar.
#[must_use]
pub const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Returns the number of calendar days in `(year, month)` for `month in 1..=12`, or `0` otherwise.
#[must_use]
pub const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Proleptic Gregorian civil date (`YYYY-MM-DD`) implemented without external date/time crates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CivilDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl CivilDate {
    /// Validates and constructs a [`CivilDate`].
    #[must_use]
    pub const fn try_new(year: i32, month: u8, day: u8) -> Option<Self> {
        let max_day = days_in_month(year, month);
        if max_day == 0 || day == 0 || day > max_day {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Converts days since `1970-01-01` into a [`CivilDate`] using Howard Hinnant's algorithm.
    #[must_use]
    pub const fn from_unix_days(days: i64) -> Self {
        let z = days.saturating_add(719_468);
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097) as u64;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        Self {
            year,
            month: m as u8,
            day: d as u8,
        }
    }

    /// Converts this date into signed days since `1970-01-01`.
    #[must_use]
    pub const fn to_unix_days(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400) as u64;
        let m = self.month as u64;
        let d = self.day as u64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d.saturating_sub(1);
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe as i64 - 719_468
    }

    /// Computes the local [`CivilDate`] for a Unix timestamp and fixed UTC offset in seconds.
    #[must_use]
    pub const fn from_unix_secs(unix_secs: i64, tz_offset_secs: i32) -> Self {
        let local_secs = unix_secs.saturating_add(tz_offset_secs as i64);
        Self::from_unix_days(local_secs.div_euclid(SECS_PER_DAY))
    }

    /// Returns the date shifted by `delta_days` calendar days.
    #[must_use]
    pub const fn add_days(self, delta_days: i64) -> Self {
        Self::from_unix_days(self.to_unix_days().saturating_add(delta_days))
    }

    /// Returns the local hour key (`00:00` of this date) since local `1970-01-01T00:00`.
    #[must_use]
    pub const fn start_local_hour(self) -> i64 {
        self.to_unix_days().saturating_mul(24)
    }

    /// Returns the local seconds timestamp (`00:00:00` of this date) since local `1970-01-01T00:00:00`.
    #[must_use]
    pub const fn start_local_secs(self) -> i64 {
        self.to_unix_days().saturating_mul(SECS_PER_DAY)
    }
}

impl Default for CivilDate {
    fn default() -> Self {
        Self {
            year: 1970,
            month: 1,
            day: 1,
        }
    }
}

impl fmt::Display for CivilDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for CivilDate {
    type Err = &'static str;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        let mut parts = trimmed.split('-');
        let year = parts
            .next()
            .ok_or("missing year")?
            .parse::<i32>()
            .map_err(|_| "invalid year")?;
        let month = parts
            .next()
            .ok_or("missing month")?
            .parse::<u8>()
            .map_err(|_| "invalid month")?;
        let day = parts
            .next()
            .ok_or("missing day")?
            .parse::<u8>()
            .map_err(|_| "invalid day")?;
        if parts.next().is_some() {
            return Err("unexpected extra date component");
        }
        Self::try_new(year, month, day).ok_or("calendar date out of range")
    }
}

/// Converts a Unix timestamp and UTC offset (seconds east of UTC) into a local hour bucket key.
#[must_use]
pub const fn local_hour_from_unix(unix_secs: i64, tz_offset_secs: i32) -> i64 {
    unix_secs
        .saturating_add(tz_offset_secs as i64)
        .div_euclid(SECS_PER_HOUR)
}

/// Converts a local hour bucket key back into `(CivilDate, hour_of_day)` where `hour_of_day` is `0..24`.
#[must_use]
pub const fn local_date_and_hour(local_hour: i64) -> (CivilDate, u8) {
    let day = local_hour.div_euclid(24);
    let hour = local_hour.rem_euclid(24) as u8;
    (CivilDate::from_unix_days(day), hour)
}

/// Converts a local hour bucket key into its local [`CivilDate`].
#[must_use]
pub const fn local_date_from_hour(local_hour: i64) -> CivilDate {
    CivilDate::from_unix_days(local_hour.div_euclid(24))
}

/// Four mutually exclusive split-traffic attribution categories.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrafficCategory {
    Proxy,
    Direct,
    Reject,
    Unattributed,
}

/// Upload and download byte pair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct TrafficBytes {
    pub upload: u64,
    pub download: u64,
}

impl TrafficBytes {
    pub const ZERO: Self = Self {
        upload: 0,
        download: 0,
    };

    #[must_use]
    pub const fn new(upload: u64, download: u64) -> Self {
        Self { upload, download }
    }

    #[must_use]
    pub const fn total(self) -> u64 {
        self.upload.saturating_add(self.download)
    }

    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.upload == 0 && self.download == 0
    }

    #[must_use]
    pub const fn saturating_add(self, rhs: Self) -> Self {
        Self {
            upload: self.upload.saturating_add(rhs.upload),
            download: self.download.saturating_add(rhs.download),
        }
    }

    pub fn add_assign(&mut self, rhs: Self) {
        self.upload = self.upload.saturating_add(rhs.upload);
        self.download = self.download.saturating_add(rhs.download);
    }
}

/// Traffic partitioned across proxy, direct, reject, and unattributed buckets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct TrafficBreakdown {
    pub proxy: TrafficBytes,
    pub direct: TrafficBytes,
    pub reject: TrafficBytes,
    pub unattributed: TrafficBytes,
}

impl TrafficBreakdown {
    pub const ZERO: Self = Self {
        proxy: TrafficBytes::ZERO,
        direct: TrafficBytes::ZERO,
        reject: TrafficBytes::ZERO,
        unattributed: TrafficBytes::ZERO,
    };

    #[must_use]
    pub const fn total(self) -> TrafficBytes {
        TrafficBytes {
            upload: self
                .proxy
                .upload
                .saturating_add(self.direct.upload)
                .saturating_add(self.reject.upload)
                .saturating_add(self.unattributed.upload),
            download: self
                .proxy
                .download
                .saturating_add(self.direct.download)
                .saturating_add(self.reject.download)
                .saturating_add(self.unattributed.download),
        }
    }

    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.proxy.is_zero()
            && self.direct.is_zero()
            && self.reject.is_zero()
            && self.unattributed.is_zero()
    }

    pub fn add_category(&mut self, category: TrafficCategory, bytes: TrafficBytes) {
        match category {
            TrafficCategory::Proxy => self.proxy.add_assign(bytes),
            TrafficCategory::Direct => self.direct.add_assign(bytes),
            TrafficCategory::Reject => self.reject.add_assign(bytes),
            TrafficCategory::Unattributed => self.unattributed.add_assign(bytes),
        }
    }

    pub fn add_assign(&mut self, rhs: Self) {
        self.proxy.add_assign(rhs.proxy);
        self.direct.add_assign(rhs.direct);
        self.reject.add_assign(rhs.reject);
        self.unattributed.add_assign(rhs.unattributed);
    }

    #[must_use]
    pub const fn saturating_add(self, rhs: Self) -> Self {
        Self {
            proxy: self.proxy.saturating_add(rhs.proxy),
            direct: self.direct.saturating_add(rhs.direct),
            reject: self.reject.saturating_add(rhs.reject),
            unattributed: self.unattributed.saturating_add(rhs.unattributed),
        }
    }
}

/// Classifies a connection's `chains` list following `meow-rs` leaf-first ordering (`chains[0]` is
/// the final outbound leaf and `chains.last()` is the top-level matched policy group).
///
/// Returns `(category, proxy_leaf_name)` where `proxy_leaf_name` is `Some(leaf)` only for
/// [`TrafficCategory::Proxy`].
#[must_use]
pub fn classify_chains(chains: &[String]) -> (TrafficCategory, Option<&str>) {
    let Some(leaf) = chains
        .iter()
        .map(|hop| hop.trim())
        .find(|hop| !hop.is_empty())
    else {
        return (TrafficCategory::Unattributed, None);
    };

    if leaf.eq_ignore_ascii_case("DIRECT")
        || leaf.eq_ignore_ascii_case("PASS")
        || leaf.eq_ignore_ascii_case("PASS-RULE")
        || leaf.eq_ignore_ascii_case("COMPATIBLE")
    {
        return (TrafficCategory::Direct, None);
    }

    if leaf.eq_ignore_ascii_case("REJECT")
        || leaf.eq_ignore_ascii_case("REJECT-DROP")
        || leaf.eq_ignore_ascii_case("BLOCK")
    {
        return (TrafficCategory::Reject, None);
    }

    if leaf.eq_ignore_ascii_case("DNS") || leaf.eq_ignore_ascii_case("GLOBAL") {
        return (TrafficCategory::Unattributed, None);
    }

    (TrafficCategory::Proxy, Some(leaf))
}

/// Fixed-point billing multiplier stored in milli-units (`1000` = `1.0x`, `1500` = `1.5x`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeMultiplier(u32);

impl NodeMultiplier {
    /// Free node multiplier (`0.0x`).
    pub const ZERO: Self = Self(0);
    /// Standard unscaled multiplier (`1.0x`).
    pub const ONE: Self = Self(MULTIPLIER_SCALE);

    /// Constructs a multiplier directly from milli-units (`1500` = `1.5x`).
    #[must_use]
    pub const fn from_milli(milli: u32) -> Self {
        Self(milli)
    }

    /// Converts a finite, non-negative floating-point multiplier into milli-units.
    #[must_use]
    pub fn try_from_f64(value: f64) -> Option<Self> {
        if !value.is_finite() || value < 0.0 {
            return None;
        }
        let scaled = (value * f64::from(MULTIPLIER_SCALE)).round();
        if scaled > f64::from(u32::MAX) {
            return None;
        }
        Some(Self(scaled as u32))
    }

    /// Returns the raw milli-unit representation (`1000` = `1.0x`).
    #[must_use]
    pub const fn milli(self) -> u32 {
        self.0
    }

    /// Returns the multiplier as an `f64`.
    #[must_use]
    pub fn as_f64(self) -> f64 {
        f64::from(self.0) / f64::from(MULTIPLIER_SCALE)
    }

    /// Applies this multiplier to a byte count using round-half-up integer arithmetic.
    #[must_use]
    pub const fn apply_bytes(self, bytes: u64) -> u64 {
        let product = (bytes as u128).saturating_mul(self.0 as u128);
        let rounded =
            product.saturating_add((MULTIPLIER_SCALE / 2) as u128) / (MULTIPLIER_SCALE as u128);
        if rounded > u64::MAX as u128 {
            u64::MAX
        } else {
            rounded as u64
        }
    }

    /// Applies this multiplier to both upload and download byte counts.
    #[must_use]
    pub const fn apply_traffic(self, traffic: TrafficBytes) -> TrafficBytes {
        TrafficBytes {
            upload: self.apply_bytes(traffic.upload),
            download: self.apply_bytes(traffic.download),
        }
    }
}

impl Default for NodeMultiplier {
    fn default() -> Self {
        Self::ONE
    }
}

impl fmt::Display for NodeMultiplier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let whole = self.0 / MULTIPLIER_SCALE;
        let frac = self.0 % MULTIPLIER_SCALE;
        if frac == 0 {
            write!(f, "{whole}x")
        } else if frac.is_multiple_of(100) {
            write!(f, "{whole}.{}x", frac / 100)
        } else if frac.is_multiple_of(10) {
            write!(f, "{whole}.{:02}x", frac / 10)
        } else {
            write!(f, "{whole}.{frac:03}x")
        }
    }
}

/// Resolves the effective billing multiplier for a proxy node name, checking explicit per-node
/// overrides before falling back to [`parse_node_multiplier`] and finally [`NodeMultiplier::ONE`].
#[must_use]
pub fn effective_node_multiplier(
    node_name: &str,
    overrides: Option<&BTreeMap<String, NodeMultiplier>>,
) -> NodeMultiplier {
    if let Some(override_mult) = overrides.and_then(|map| map.get(node_name)) {
        return *override_mult;
    }
    parse_node_multiplier(node_name).unwrap_or(NodeMultiplier::ONE)
}

/// Parses a traffic billing multiplier embedded in a proxy node name.
///
/// Recognizes standard notations such as `2x`, `1.5X`, `0.5×`, `x2`, `×1.5`, `0x`, `2倍`,
/// `0.5倍率`, and `倍率:1.5`, including inside brackets (`[1.5x]`, `(0.5×)`, `【2倍】`) or
/// adjacent to CJK text (`香港2x高速`).
///
/// Rejects false positives commonly found in proxy node names:
/// - Zero-padded node indices (`香港 X01`, `香港 02x`, `HK 01`)
/// - Protocol, cipher, and client names (`VLESS-XTLS`, `X25519`, `Hysteria2`, `Hy2x`, `CN2X`,
///   `XHTTP`, `ClashX`, `x64`, `x32`, `x86`)
/// - Airport/region codes and words ending in `X` (`LAX1`, `PHX2`, `TX01`, `box2`)
/// - Hex literals and ratios (`0x10`, `0xFF`, `4x4`, `16x9`, `1920x1080`)
#[must_use]
pub fn parse_node_multiplier(node_name: &str) -> Option<NodeMultiplier> {
    if let Some(m) = parse_chinese_multiplier(node_name) {
        return Some(m);
    }
    if let Some(m) = parse_times_sign_multiplier(node_name) {
        return Some(m);
    }
    parse_ascii_x_multiplier(node_name)
}

fn is_ascii_word_or_dot(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '.'
}

fn prev_char(s: &str, byte_idx: usize) -> Option<char> {
    s.get(..byte_idx)?.chars().next_back()
}

fn next_char(s: &str, byte_idx: usize) -> Option<char> {
    s.get(byte_idx..)?.chars().next()
}

/// Parses an unsigned decimal multiplier literal (`0`, `0.5`, `1.25`, `2`, `10`, `20.0`) into milli-units.
///
/// Rejects multi-digit leading-zero integers (`01`, `02`, `003`) to avoid misclassifying
/// zero-padded node serial numbers (`X01`, `02x`), and enforces `<= MAX_PARSED_MULTIPLIER_MILLI`.
fn parse_multiplier_number(raw: &str) -> Option<NodeMultiplier> {
    if raw.is_empty() {
        return None;
    }
    let (int_part, frac_part) = match raw.split_once('.') {
        Some((i, f)) => {
            if i.is_empty() || f.is_empty() || f.contains('.') {
                return None;
            }
            (i, Some(f))
        }
        None => (raw, None),
    };

    if !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if int_part.len() > 1 && int_part.starts_with('0') {
        return None;
    }

    let whole = int_part.parse::<u32>().ok()?;
    let mut milli = whole.checked_mul(MULTIPLIER_SCALE)?;

    if let Some(frac) = frac_part {
        if !frac.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let mut frac_milli = 0u32;
        let mut weight = 100u32;
        for (idx, b) in frac.bytes().enumerate() {
            let digit = u32::from(b - b'0');
            if idx < 3 {
                frac_milli += digit * weight;
                weight /= 10;
            } else if idx == 3 && digit >= 5 {
                frac_milli += 1;
            }
        }
        milli = milli.checked_add(frac_milli)?;
    }

    if milli > MAX_PARSED_MULTIPLIER_MILLI {
        return None;
    }
    Some(NodeMultiplier::from_milli(milli))
}

fn scan_number_forward(s: &str, start: usize) -> Option<(&str, usize)> {
    let bytes = s.as_bytes();
    let mut end = start;
    let mut seen_dot = false;
    while end < bytes.len() {
        let b = bytes[end];
        if b.is_ascii_digit() {
            end += 1;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
            end += 1;
        } else {
            break;
        }
    }
    if end == start {
        return None;
    }
    // Do not swallow a trailing dot with no fractional digits.
    if bytes[end - 1] == b'.' {
        end -= 1;
    }
    if end == start {
        return None;
    }
    Some((&s[start..end], end))
}

fn scan_number_backward(s: &str, end: usize) -> Option<(&str, usize)> {
    let bytes = s.as_bytes();
    let mut start = end;
    let mut seen_dot = false;
    while start > 0 {
        let b = bytes[start - 1];
        if b.is_ascii_digit() {
            start -= 1;
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
            start -= 1;
        } else {
            break;
        }
    }
    if start == end {
        return None;
    }
    if bytes[start] == b'.' {
        return None;
    }
    Some((&s[start..end], start))
}

/// Parses Chinese notations: `<num>倍`, `<num>倍率`, `倍率[:：= ]<num>`.
fn parse_chinese_multiplier(name: &str) -> Option<NodeMultiplier> {
    // 1) Prefix keyword form: `倍率:1.5`, `倍率：2`, `倍率=0.5`, `倍率 1.5`.
    // When preceded by a descriptive modifier such as `低倍率` / `高倍率` / `无倍率` / `免倍率`,
    // require an explicit key-value separator (`:`, `：`, `=`) so node indices like
    // `"香港 低倍率 2 [0.2x]"` or `"高倍率_3"` are never mistaken for multipliers.
    for (idx, _) in name.match_indices("倍率") {
        let has_modifier_prefix = prev_char(name, idx).is_some_and(|c| {
            matches!(
                c,
                '低' | '高' | '无' | '免' | '零' | '双' | '多' | '超' | '特'
            )
        });

        let mut cursor = idx + "倍率".len();
        let mut saw_explicit_kv_sep = false;
        while let Some(ch) = next_char(name, cursor) {
            if matches!(ch, ':' | '：' | '=') {
                saw_explicit_kv_sep = true;
                cursor += ch.len_utf8();
            } else if ch == ' ' || ch == '\t' {
                cursor += ch.len_utf8();
            } else {
                break;
            }
        }
        if has_modifier_prefix && !saw_explicit_kv_sep {
            continue;
        }
        if let Some((num_str, end)) = scan_number_forward(name, cursor) {
            let after_ok = next_char(name, end).is_none_or(|c| !is_ascii_word_or_dot(c));
            if after_ok && let Some(mult) = parse_multiplier_number(num_str) {
                return Some(mult);
            }
        }
    }

    // 2) Suffix form: `<num>倍` / `<num>倍率` (skip `倍速`, and only allow whitespace before bare `倍`).
    for (idx, _) in name.match_indices('倍') {
        let rest = &name[idx..];
        if rest.starts_with("倍速") {
            continue;
        }
        let is_beilv_suffix = rest.starts_with("倍率");
        let mut num_end = idx;
        if !is_beilv_suffix {
            while let Some(ch) = prev_char(name, num_end) {
                if ch == ' ' || ch == '\t' {
                    num_end -= ch.len_utf8();
                } else {
                    break;
                }
            }
        }
        if let Some((num_str, start)) = scan_number_backward(name, num_end) {
            let before_ok = prev_char(name, start).is_none_or(|c| !is_ascii_word_or_dot(c));
            if before_ok && let Some(mult) = parse_multiplier_number(num_str) {
                return Some(mult);
            }
        }
    }

    None
}

/// Parses Unicode multiplication sign forms: `<num>×` and `×<num>`.
fn parse_times_sign_multiplier(name: &str) -> Option<NodeMultiplier> {
    for (idx, _) in name.match_indices('×') {
        let after_sign = idx + '×'.len_utf8();

        let direct_digit_before = prev_char(name, idx).is_some_and(|c| c.is_ascii_digit());
        let direct_digit_after = next_char(name, after_sign).is_some_and(|c| c.is_ascii_digit());

        // Reject tightly attached ratios like `4×4`.
        if direct_digit_before && direct_digit_after {
            continue;
        }

        let mut left_end = idx;
        while let Some(ch) = prev_char(name, left_end) {
            if ch == ' ' || ch == '\t' {
                left_end -= ch.len_utf8();
            } else {
                break;
            }
        }
        let mut right_start = after_sign;
        while let Some(ch) = next_char(name, right_start) {
            if ch == ' ' || ch == '\t' {
                right_start += ch.len_utf8();
            } else {
                break;
            }
        }

        let spaced_digit_before = prev_char(name, left_end).is_some_and(|c| c.is_ascii_digit());
        let spaced_digit_after = next_char(name, right_start).is_some_and(|c| c.is_ascii_digit());

        // Reject symmetric spaced ratios/expressions like `4 × 4` or `2 × 0.5`.
        if !direct_digit_before && !direct_digit_after && spaced_digit_before && spaced_digit_after
        {
            continue;
        }

        // Direct suffix `<num>×` (e.g. `2×`, `2× 节点`) or spaced suffix `<num> ×` when no number follows.
        let allow_suffix = direct_digit_before
            || (!direct_digit_after && !spaced_digit_after && spaced_digit_before);
        if allow_suffix && let Some((num_str, start)) = scan_number_backward(name, left_end) {
            let before_ok = prev_char(name, start).is_none_or(|c| !is_ascii_word_or_dot(c));
            let after_ok = next_char(name, after_sign).is_none_or(|c| !is_ascii_word_or_dot(c));
            if before_ok
                && after_ok
                && let Some(mult) = parse_multiplier_number(num_str)
            {
                return Some(mult);
            }
        }

        // Direct prefix `×<num>` (e.g. `×0.5`, `香港 2 ×0.5`) or spaced prefix `× <num>` when no number precedes.
        let allow_prefix = direct_digit_after
            || (!direct_digit_before && !spaced_digit_before && spaced_digit_after);
        if allow_prefix && let Some((num_str, end)) = scan_number_forward(name, right_start) {
            let before_ok = prev_char(name, idx).is_none_or(|c| !is_ascii_word_or_dot(c));
            let after_ok = next_char(name, end).is_none_or(|c| !is_ascii_word_or_dot(c));
            if before_ok
                && after_ok
                && let Some(mult) = parse_multiplier_number(num_str)
            {
                return Some(mult);
            }
        }
    }
    None
}

/// Parses ASCII `x` / `X` multiplier forms (`2x`, `1.5X`, `x2`, `X0.5`, `0x`) with strict boundary guards.
fn parse_ascii_x_multiplier(name: &str) -> Option<NodeMultiplier> {
    let bytes = name.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        if b != b'x' && b != b'X' {
            continue;
        }
        let after_x = idx + 1;

        // Suffix form: `<num>x` — directly adjacent digit before `x`, no ASCII word/dot after `x`.
        if idx > 0 && bytes[idx - 1].is_ascii_digit() {
            let after_ok = next_char(name, after_x).is_none_or(|c| !is_ascii_word_or_dot(c));
            if after_ok && let Some((num_str, start)) = scan_number_backward(name, idx) {
                let before_ok = prev_char(name, start).is_none_or(|c| !is_ascii_word_or_dot(c));
                if before_ok && let Some(mult) = parse_multiplier_number(num_str) {
                    return Some(mult);
                }
            }
            continue;
        }

        // Prefix form: `x<num>` — no ASCII word/dot before `x`, directly adjacent digit after `x`.
        let before_ok = prev_char(name, idx).is_none_or(|c| !is_ascii_word_or_dot(c));
        if before_ok
            && after_x < bytes.len()
            && bytes[after_x].is_ascii_digit()
            && let Some((num_str, end)) = scan_number_forward(name, after_x)
        {
            let after_ok = next_char(name, end).is_none_or(|c| !is_ascii_word_or_dot(c));
            if after_ok && let Some(mult) = parse_multiplier_number(num_str) {
                return Some(mult);
            }
        }
    }
    None
}

/// Output of ingesting a single [`ConnectionsSnapshot`] into [`TrafficAttributionTracker`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrafficTickDelta {
    /// Positive global byte increment derived from `snapshot.upload_total` / `snapshot.download_total`.
    pub global_delta: TrafficBytes,
    /// Conservative four-way attribution whose sum always equals [`Self::global_delta`].
    pub breakdown: TrafficBreakdown,
    /// Multiplier-weighted proxy traffic used for local subscription quota estimation.
    pub proxy_weighted: TrafficBytes,
    /// `true` if a global counter drop was detected (core restart / counter reset).
    pub core_restarted: bool,
}

impl TrafficTickDelta {
    /// Verifies the strict traffic conservation invariant:
    /// `proxy + direct + reject + unattributed == global_delta` for both upload and download.
    #[must_use]
    pub const fn conserves_traffic(&self) -> bool {
        let sum = self.breakdown.total();
        sum.upload == self.global_delta.upload && sum.download == self.global_delta.download
    }

    #[must_use]
    pub const fn is_zero(&self) -> bool {
        self.global_delta.is_zero() && self.breakdown.is_zero() && self.proxy_weighted.is_zero()
    }
}

/// Stateful per-connection-ID differ that attributes global traffic increments into
/// proxy / direct / reject / unattributed categories while strictly conserving total traffic.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrafficAttributionTracker {
    prev_upload_total: u64,
    prev_download_total: u64,
    prev_connections: BTreeMap<String, TrafficBytes>,
}

impl TrafficAttributionTracker {
    /// Creates a fresh tracker starting from zero counters (suitable when supervising a fresh core).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adopts an existing snapshot as the baseline without emitting a traffic delta.
    ///
    /// Useful when attaching to an already-running external core whose pre-existing counters
    /// should not be counted as new traffic.
    pub fn adopt_baseline(&mut self, snapshot: &ConnectionsSnapshot) {
        self.prev_upload_total = snapshot.upload_total;
        self.prev_download_total = snapshot.download_total;
        self.prev_connections = collect_snapshot_connections(snapshot);
    }

    /// Explicitly resets session counters after a known core restart.
    pub fn reset_for_core_restart(&mut self) {
        self.prev_upload_total = 0;
        self.prev_download_total = 0;
        self.prev_connections.clear();
    }

    /// Returns the number of currently tracked active connections.
    #[must_use]
    pub fn tracked_connection_count(&self) -> usize {
        self.prev_connections.len()
    }

    /// Ingests a `/connections` snapshot and returns the exact attributed delta.
    ///
    /// Guarantees `delta.breakdown.total() == delta.global_delta` (for both upload and download)
    /// across normal ticks, short-lived connections closed between polls, core counter resets,
    /// reused connection IDs, and snapshot counter skew.
    #[must_use]
    pub fn ingest(
        &mut self,
        snapshot: &ConnectionsSnapshot,
        multiplier_overrides: Option<&BTreeMap<String, NodeMultiplier>>,
    ) -> TrafficTickDelta {
        let core_restarted = snapshot.upload_total < self.prev_upload_total
            || snapshot.download_total < self.prev_download_total;

        if core_restarted {
            self.prev_connections.clear();
        }

        let global_delta = TrafficBytes {
            upload: if core_restarted {
                snapshot.upload_total
            } else {
                snapshot.upload_total - self.prev_upload_total
            },
            download: if core_restarted {
                snapshot.download_total
            } else {
                snapshot.download_total - self.prev_download_total
            },
        };

        // Deduplicate by connection ID within a single snapshot, retaining the highest counters.
        let mut deduped: BTreeMap<&str, (&[String], TrafficBytes)> = BTreeMap::new();
        for conn in &snapshot.connections {
            let id = conn.id.trim();
            if id.is_empty() {
                continue;
            }
            let curr = TrafficBytes::new(conn.upload, conn.download);
            deduped
                .entry(id)
                .and_modify(|(chains, prev_seen)| {
                    if curr.upload >= prev_seen.upload {
                        prev_seen.upload = curr.upload;
                    }
                    if curr.download >= prev_seen.download {
                        prev_seen.download = curr.download;
                    }
                    if chains.is_empty() && !conn.chains.is_empty() {
                        *chains = conn.chains.as_slice();
                    }
                })
                .or_insert((conn.chains.as_slice(), curr));
        }

        let mut raw_breakdown = TrafficBreakdown::ZERO;
        let mut raw_proxy_weighted = TrafficBytes::ZERO;
        let mut next_connections = BTreeMap::new();

        for (id, (chains, curr)) in deduped {
            let prev = self
                .prev_connections
                .get(id)
                .copied()
                .unwrap_or(TrafficBytes::ZERO);
            // If an individual connection counter dropped in either direction without a global
            // reset, treat it as a newly started connection that reused the ID (resetting both
            // upload and download baselines consistently with `core_restarted`).
            let conn_reused = curr.upload < prev.upload || curr.download < prev.download;
            let conn_delta = if conn_reused {
                curr
            } else {
                TrafficBytes {
                    upload: curr.upload - prev.upload,
                    download: curr.download - prev.download,
                }
            };

            next_connections.insert(id.to_string(), curr);

            if conn_delta.is_zero() {
                continue;
            }

            let (category, leaf_node) = classify_chains(chains);
            raw_breakdown.add_category(category, conn_delta);
            if let Some(leaf) = leaf_node {
                let mult = effective_node_multiplier(leaf, multiplier_overrides);
                raw_proxy_weighted.add_assign(mult.apply_traffic(conn_delta));
            }
        }

        self.prev_upload_total = snapshot.upload_total;
        self.prev_download_total = snapshot.download_total;
        self.prev_connections = next_connections;

        let (up_attr, up_proxy_weighted) = reconcile_direction(
            [
                raw_breakdown.proxy.upload,
                raw_breakdown.direct.upload,
                raw_breakdown.reject.upload,
                raw_breakdown.unattributed.upload,
            ],
            raw_proxy_weighted.upload,
            global_delta.upload,
        );
        let (down_attr, down_proxy_weighted) = reconcile_direction(
            [
                raw_breakdown.proxy.download,
                raw_breakdown.direct.download,
                raw_breakdown.reject.download,
                raw_breakdown.unattributed.download,
            ],
            raw_proxy_weighted.download,
            global_delta.download,
        );

        let breakdown = TrafficBreakdown {
            proxy: TrafficBytes::new(up_attr[0], down_attr[0]),
            direct: TrafficBytes::new(up_attr[1], down_attr[1]),
            reject: TrafficBytes::new(up_attr[2], down_attr[2]),
            unattributed: TrafficBytes::new(up_attr[3], down_attr[3]),
        };

        TrafficTickDelta {
            global_delta,
            breakdown,
            proxy_weighted: TrafficBytes::new(up_proxy_weighted, down_proxy_weighted),
            core_restarted,
        }
    }
}

fn collect_snapshot_connections(snapshot: &ConnectionsSnapshot) -> BTreeMap<String, TrafficBytes> {
    let mut map = BTreeMap::new();
    for conn in &snapshot.connections {
        let id = conn.id.trim();
        if id.is_empty() {
            continue;
        }
        let curr = TrafficBytes::new(conn.upload, conn.download);
        map.entry(id.to_string())
            .and_modify(|prev: &mut TrafficBytes| {
                prev.upload = prev.upload.max(curr.upload);
                prev.download = prev.download.max(curr.download);
            })
            .or_insert(curr);
    }
    map
}

/// Reconciles `[proxy, direct, reject, unattributed]` raw connection deltas against `global_delta`
/// so their sum equals `global_delta` down to the single byte.
///
/// - When `raw_sum <= global_delta`: assigns the unexplained residual (typically short-lived
///   connections that closed between polls) to `unattributed` (index `3`).
/// - When `raw_sum > global_delta` (concurrent snapshot skew): scales down proportionally via
///   exact `u128` Hamilton largest-remainder apportionment, and scales `raw_proxy_weighted` by the
///   matching proxy ratio.
fn reconcile_direction(
    raw: [u64; 4],
    raw_proxy_weighted: u64,
    global_delta: u64,
) -> ([u64; 4], u64) {
    if global_delta == 0 {
        return ([0; 4], 0);
    }

    let raw_sum = u128::from(raw[0]) + u128::from(raw[1]) + u128::from(raw[2]) + u128::from(raw[3]);
    let target = u128::from(global_delta);

    if raw_sum <= target {
        let gap = (target - raw_sum) as u64;
        return (
            [raw[0], raw[1], raw[2], raw[3].saturating_add(gap)],
            raw_proxy_weighted,
        );
    }

    // Proportional downscale with Hamilton largest-remainder apportionment.
    let mut scaled = [0u64; 4];
    let mut remainders = [0u128; 4];
    let mut sum_scaled = 0u64;

    for i in 0..4 {
        let numer = u128::from(raw[i]) * target;
        let q = (numer / raw_sum) as u64;
        scaled[i] = q;
        remainders[i] = numer % raw_sum;
        sum_scaled += q;
    }

    let leftover = global_delta - sum_scaled;
    let mut order = [0usize, 1, 2, 3];
    order.sort_by(|&a, &b| remainders[b].cmp(&remainders[a]).then_with(|| a.cmp(&b)));

    for &idx in order.iter().take(leftover as usize) {
        scaled[idx] += 1;
    }

    let scaled_proxy_weighted = if raw[0] == 0 {
        0
    } else {
        let scaled_w = (u128::from(raw_proxy_weighted) * u128::from(scaled[0])
            + u128::from(raw[0]) / 2)
            / u128::from(raw[0]);
        if scaled_w > u128::from(u64::MAX) {
            u64::MAX
        } else {
            scaled_w as u64
        }
    };

    (scaled, scaled_proxy_weighted)
}

/// Aggregated traffic stored for a single local calendar hour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HourlyTrafficBucket {
    pub breakdown: TrafficBreakdown,
    pub proxy_weighted: TrafficBytes,
}

impl HourlyTrafficBucket {
    pub const ZERO: Self = Self {
        breakdown: TrafficBreakdown::ZERO,
        proxy_weighted: TrafficBytes::ZERO,
    };

    #[must_use]
    pub const fn total(self) -> TrafficBytes {
        self.breakdown.total()
    }

    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.breakdown.is_zero() && self.proxy_weighted.is_zero()
    }

    pub fn record_delta(&mut self, delta: &TrafficTickDelta) {
        self.breakdown.add_assign(delta.breakdown);
        self.proxy_weighted.add_assign(delta.proxy_weighted);
    }

    pub fn add_assign(&mut self, rhs: Self) {
        self.breakdown.add_assign(rhs.breakdown);
        self.proxy_weighted.add_assign(rhs.proxy_weighted);
    }
}

/// Aggregated traffic for a single local calendar day (`YYYY-MM-DD`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyTrafficSummary {
    pub date: CivilDate,
    pub breakdown: TrafficBreakdown,
    pub proxy_weighted: TrafficBytes,
}

impl DailyTrafficSummary {
    #[must_use]
    pub const fn total(self) -> TrafficBytes {
        self.breakdown.total()
    }
}

/// Local-hour bucketed traffic ledger with automatic 90-day retention pruning.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HourlyTrafficLedger {
    /// Map from `local_hour` (`(unix_secs + tz_offset_secs).div_euclid(3600)`) to bucket totals.
    pub buckets: BTreeMap<i64, HourlyTrafficBucket>,
}

impl HourlyTrafficLedger {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.buckets.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buckets.is_empty()
    }

    #[must_use]
    pub fn earliest_local_hour(&self) -> Option<i64> {
        self.buckets.keys().next().copied()
    }

    #[must_use]
    pub fn latest_local_hour(&self) -> Option<i64> {
        self.buckets.keys().next_back().copied()
    }

    /// Records a tick delta into the local hour bucket for `(unix_secs, tz_offset_secs)` and
    /// prunes buckets strictly older than [`TRAFFIC_RETENTION_DAYS`] (90 days).
    pub fn record(&mut self, unix_secs: i64, tz_offset_secs: i32, delta: &TrafficTickDelta) {
        let local_hour = local_hour_from_unix(unix_secs, tz_offset_secs);
        self.record_at_local_hour(local_hour, delta);
    }

    /// Records a tick delta directly at `local_hour` and prunes buckets strictly older than 90 days.
    pub fn record_at_local_hour(&mut self, local_hour: i64, delta: &TrafficTickDelta) {
        if !delta.is_zero() {
            self.buckets
                .entry(local_hour)
                .or_default()
                .record_delta(delta);
        }
        let anchor_hour = self
            .latest_local_hour()
            .map_or(local_hour, |latest| latest.max(local_hour));
        let cutoff = anchor_hour.saturating_sub(TRAFFIC_RETENTION_HOURS);
        let _ = self.prune_before(cutoff);
    }

    /// Removes all hourly buckets with `local_hour < cutoff_local_hour` and returns the count removed.
    pub fn prune_before(&mut self, cutoff_local_hour: i64) -> usize {
        let kept = self.buckets.split_off(&cutoff_local_hour);
        let removed = self.buckets.len();
        self.buckets = kept;
        removed
    }

    /// Prunes buckets strictly older than 90 days relative to `(now_unix_secs, tz_offset_secs)`.
    pub fn prune_for_timestamp(&mut self, now_unix_secs: i64, tz_offset_secs: i32) -> usize {
        let now_hour = local_hour_from_unix(now_unix_secs, tz_offset_secs);
        self.prune_before(now_hour.saturating_sub(TRAFFIC_RETENTION_HOURS))
    }

    /// Sums all buckets in the half-open local-hour interval `[start_inclusive, end_exclusive)`.
    #[must_use]
    pub fn sum_hour_range(&self, start_inclusive: i64, end_exclusive: i64) -> HourlyTrafficBucket {
        if end_exclusive <= start_inclusive {
            return HourlyTrafficBucket::ZERO;
        }
        let mut total = HourlyTrafficBucket::ZERO;
        for (_, bucket) in self.buckets.range(start_inclusive..end_exclusive) {
            total.add_assign(*bucket);
        }
        total
    }

    /// Sums all buckets in the half-open local date interval `[start_inclusive, end_exclusive)`.
    #[must_use]
    pub fn sum_date_range(
        &self,
        start_inclusive: CivilDate,
        end_exclusive: CivilDate,
    ) -> HourlyTrafficBucket {
        self.sum_hour_range(
            start_inclusive.start_local_hour(),
            end_exclusive.start_local_hour(),
        )
    }

    /// Aggregates stored hourly buckets into chronological daily summaries over `[start_inclusive, end_exclusive)`.
    ///
    /// Only dates with recorded traffic are returned unless callers want dense padding.
    #[must_use]
    pub fn daily_summaries(
        &self,
        start_inclusive: CivilDate,
        end_exclusive: CivilDate,
    ) -> Vec<DailyTrafficSummary> {
        let start_h = start_inclusive.start_local_hour();
        let end_h = end_exclusive.start_local_hour();
        if end_h <= start_h {
            return Vec::new();
        }
        let mut by_day: BTreeMap<CivilDate, HourlyTrafficBucket> = BTreeMap::new();
        for (&hour, bucket) in self.buckets.range(start_h..end_h) {
            let date = local_date_from_hour(hour);
            by_day.entry(date).or_default().add_assign(*bucket);
        }
        by_day
            .into_iter()
            .map(|(date, bucket)| DailyTrafficSummary {
                date,
                breakdown: bucket.breakdown,
                proxy_weighted: bucket.proxy_weighted,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;
    use crate::api::ConnectionEntry;

    fn conn(id: &str, up: u64, down: u64, chains: &[&str]) -> ConnectionEntry {
        ConnectionEntry {
            id: id.into(),
            upload: up,
            download: down,
            chains: chains.iter().map(|s| (*s).to_string()).collect(),
            ..ConnectionEntry::default()
        }
    }

    fn snap(
        up_total: u64,
        down_total: u64,
        connections: Vec<ConnectionEntry>,
    ) -> ConnectionsSnapshot {
        ConnectionsSnapshot {
            upload_total: up_total,
            download_total: down_total,
            memory: 0,
            connections,
        }
    }

    #[test]
    fn civil_date_round_trips_across_leap_and_century_boundaries() {
        let samples = [
            (1900, 2, 28),
            (1900, 3, 1),
            (1969, 12, 31),
            (1970, 1, 1),
            (2000, 2, 29),
            (2024, 2, 29),
            (2026, 2, 28),
            (2026, 12, 31),
            (2027, 1, 1),
            (2100, 2, 28),
            (2100, 3, 1),
            (2400, 2, 29),
        ];
        for (y, m, d) in samples {
            let date = CivilDate::try_new(y, m, d).expect("valid date");
            let days = date.to_unix_days();
            assert_eq!(CivilDate::from_unix_days(days), date, "round-trip {date}");
            assert_eq!(date.to_string().parse::<CivilDate>().unwrap(), date);
        }

        // Invalid leap days rejected.
        assert!(CivilDate::try_new(1900, 2, 29).is_none());
        assert!(CivilDate::try_new(2026, 2, 29).is_none());
        assert!(CivilDate::try_new(2100, 2, 29).is_none());
        assert!(CivilDate::try_new(2026, 4, 31).is_none());
        assert!(CivilDate::try_new(2026, 13, 1).is_none());
        assert!(CivilDate::try_new(2026, 0, 1).is_none());
        assert!("2026-02-29".parse::<CivilDate>().is_err());

        // Consecutive day continuity across 1999..=2005 (covers century leap year 2000 + 2004).
        let mut cursor = CivilDate::try_new(1999, 1, 1).unwrap();
        let start_day = cursor.to_unix_days();
        for offset in 1..=2500 {
            cursor = cursor.add_days(1);
            assert_eq!(cursor.to_unix_days(), start_day + offset);
        }
    }

    #[test]
    fn chains_classification_honors_meow_rs_leaf_first_order() {
        // Leaf-first: ["香港 01", "节点选择"] -> Proxy("香港 01")
        assert_eq!(
            classify_chains(&["香港 01".into(), "节点选择".into()]),
            (TrafficCategory::Proxy, Some("香港 01"))
        );
        // Leaf-first: ["DIRECT", "节点选择"] -> Direct (NOT Proxy!)
        assert_eq!(
            classify_chains(&["DIRECT".into(), "节点选择".into()]),
            (TrafficCategory::Direct, None)
        );
        assert_eq!(
            classify_chains(&["pass".into(), "RuleGroup".into()]),
            (TrafficCategory::Direct, None)
        );
        assert_eq!(
            classify_chains(&["PASS-RULE".into()]),
            (TrafficCategory::Direct, None)
        );
        assert_eq!(
            classify_chains(&["COMPATIBLE".into(), "Auto".into()]),
            (TrafficCategory::Direct, None)
        );
        // Reject variants
        assert_eq!(
            classify_chains(&["REJECT".into(), "广告拦截".into()]),
            (TrafficCategory::Reject, None)
        );
        assert_eq!(
            classify_chains(&["REJECT-DROP".into(), "广告拦截".into()]),
            (TrafficCategory::Reject, None)
        );
        assert_eq!(
            classify_chains(&["block".into(), "Ads".into()]),
            (TrafficCategory::Reject, None)
        );
        // Proxy leaf under a group named with DIRECT/REJECT keywords still classifies by leaf.
        assert_eq!(
            classify_chains(&["日本 02 1.5x".into(), "DIRECT-Backup".into()]),
            (TrafficCategory::Proxy, Some("日本 02 1.5x"))
        );
        // Empty / whitespace / internal unresolved builtins -> Unattributed
        assert_eq!(classify_chains(&[]), (TrafficCategory::Unattributed, None));
        assert_eq!(
            classify_chains(&["   ".into(), "".into()]),
            (TrafficCategory::Unattributed, None)
        );
        assert_eq!(
            classify_chains(&["DNS".into()]),
            (TrafficCategory::Unattributed, None)
        );
        assert_eq!(
            classify_chains(&["GLOBAL".into()]),
            (TrafficCategory::Unattributed, None)
        );
        // Proxy leaf under GLOBAL group -> Proxy!
        assert_eq!(
            classify_chains(&["新加坡 01".into(), "GLOBAL".into()]),
            (TrafficCategory::Proxy, Some("新加坡 01"))
        );
    }

    #[test]
    fn node_multiplier_parses_valid_tags_and_avoids_protocol_or_index_false_positives() {
        let expected_hits = [
            ("🇭🇰 香港 01 2x", 2_000),
            ("🇯🇵 日本 东京 02 | 1.5X", 1_500),
            ("🇺🇸 美国 [0.5x] Reality", 500),
            ("🇸🇬 新加坡 (×2)", 2_000),
            ("香港 IPLC x2", 2_000),
            ("香港 IPLC X1.5", 1_500),
            ("香港 IEPL 0.25×", 250),
            ("香港 免费 0x", 0),
            ("香港 免费 0.0x", 0),
            ("香港 免费 0倍", 0),
            ("香港 IEPL 2倍", 2_000),
            ("香港 IEPL 1.5 倍", 1_500),
            ("日本 0.2倍率", 200),
            ("【3倍】台湾 专线", 3_000),
            ("美国 倍率:1.5", 1_500),
            ("美国 倍率：0.5", 500),
            ("美国 倍率=2.5", 2_500),
            ("香港2x高速", 2_000),
            ("2x香港专线", 2_000),
            ("香港 01 0.1x", 100),
            ("香港 01 20x", 20_000),
            ("香港-01-1.25x", 1_250),
            ("香港_01_x0.5", 500),
        ];
        for (name, milli) in expected_hits {
            assert_eq!(
                parse_node_multiplier(name),
                Some(NodeMultiplier::from_milli(milli)),
                "expected {milli} milli for node '{name}'"
            );
        }

        let false_positives = [
            "🇭🇰 香港 01",
            "🇭🇰 香港-02",
            "香港 X01",
            "香港 X02",
            "美国 x01",
            "日本 02x",
            "日本 003x",
            "LAX1 洛杉矶",
            "LAX2 洛杉矶",
            "PHX2 凤凰城",
            "TX01 腾讯",
            "VLESS-XTLS-Vision",
            "Reality-X25519",
            "Reality x25519",
            "Hysteria2 01",
            "Hy2x 测试",
            "CN2X 精品",
            "SS-2022 01",
            "TUICv5 03",
            "XHTTP 01",
            "Xray1.8 节点",
            "ClashX 专线",
            "V2RayX 02",
            "Linux x64 节点",
            "Win x32 节点",
            "Server x86 节点",
            "Cert x509",
            "节点 0x10",
            "节点 0xFF",
            "节点 0x01",
            "4x4 专线",
            "16x9 影视",
            "1920x1080 4K",
            "4×4 专线",
            "香港 1.2.3x",
            "香港 .5x",
            "box2 节点",
            "max3 节点",
            "2xNode",
            "香港 25x 超标",
        ];
        for name in false_positives {
            assert_eq!(
                parse_node_multiplier(name),
                None,
                "false positive on node '{name}'"
            );
            assert_eq!(effective_node_multiplier(name, None), NodeMultiplier::ONE);
        }

        // Override wins over parsed name.
        let mut overrides = BTreeMap::new();
        overrides.insert("香港 01 2x".to_string(), NodeMultiplier::from_milli(500));
        assert_eq!(
            effective_node_multiplier("香港 01 2x", Some(&overrides)),
            NodeMultiplier::from_milli(500)
        );
    }

    #[test]
    fn tracker_conserves_traffic_across_normal_closed_restarted_and_skewed_snapshots() {
        let mut tracker = TrafficAttributionTracker::new();

        // Tick 1: Proxy (2x node) + Direct + Reject + short-lived unattributed gap.
        let s1 = snap(
            1_000,
            5_000,
            vec![
                conn("c1", 400, 2_000, &["香港 01 2x", "节点选择"]),
                conn("c2", 300, 1_500, &["DIRECT", "国内直连"]),
                conn("c3", 100, 500, &["REJECT-DROP", "广告拦截"]),
            ],
        );
        let d1 = tracker.ingest(&s1, None);
        assert!(!d1.core_restarted);
        assert!(d1.conserves_traffic());
        assert_eq!(d1.global_delta, TrafficBytes::new(1_000, 5_000));
        assert_eq!(d1.breakdown.proxy, TrafficBytes::new(400, 2_000));
        assert_eq!(d1.breakdown.direct, TrafficBytes::new(300, 1_500));
        assert_eq!(d1.breakdown.reject, TrafficBytes::new(100, 500));
        assert_eq!(d1.breakdown.unattributed, TrafficBytes::new(200, 1_000));
        assert_eq!(d1.proxy_weighted, TrafficBytes::new(800, 4_000));

        // Tick 2: c1 continues, c2 closes (leaving unattributed residual), c4 starts with empty chains.
        let s2 = snap(
            1_600,
            7_000,
            vec![
                conn("c1", 600, 3_000, &["香港 01 2x", "节点选择"]),
                conn("c4", 100, 400, &[]),
            ],
        );
        let d2 = tracker.ingest(&s2, None);
        assert!(!d2.core_restarted);
        assert!(d2.conserves_traffic());
        assert_eq!(d2.global_delta, TrafficBytes::new(600, 2_000));
        assert_eq!(d2.breakdown.proxy, TrafficBytes::new(200, 1_000));
        assert_eq!(d2.breakdown.direct, TrafficBytes::ZERO);
        assert_eq!(d2.breakdown.reject, TrafficBytes::ZERO);
        assert_eq!(d2.breakdown.unattributed, TrafficBytes::new(400, 1_000));
        assert_eq!(d2.proxy_weighted, TrafficBytes::new(400, 2_000));
        assert_eq!(tracker.tracked_connection_count(), 2);

        // Tick 3: Snapshot skew where connection deltas exceed global delta -> proportional downscale
        // still preserves exact conservation.
        let s3 = snap(
            1_700, // +100 global upload
            7_100, // +100 global download
            vec![
                conn("c1", 900, 3_300, &["香港 01 2x", "节点选择"]), // +300 up, +300 down
                conn("c5", 100, 100, &["DIRECT"]),                   // +100 up, +100 down
            ],
        );
        let d3 = tracker.ingest(&s3, None);
        assert!(d3.conserves_traffic());
        assert_eq!(d3.global_delta, TrafficBytes::new(100, 100));
        assert_eq!(d3.breakdown.proxy, TrafficBytes::new(75, 75));
        assert_eq!(d3.breakdown.direct, TrafficBytes::new(25, 25));
        assert_eq!(d3.breakdown.reject, TrafficBytes::ZERO);
        assert_eq!(d3.breakdown.unattributed, TrafficBytes::ZERO);
        assert_eq!(d3.proxy_weighted, TrafficBytes::new(150, 150));

        // Tick 4: Core restart (global counters drop below previous values, even reusing id "c1").
        let s4 = snap(
            250,
            900,
            vec![conn("c1", 150, 600, &["日本 01 0.5x", "自动选择"])],
        );
        let d4 = tracker.ingest(&s4, None);
        assert!(d4.core_restarted);
        assert!(d4.conserves_traffic());
        assert_eq!(d4.global_delta, TrafficBytes::new(250, 900));
        assert_eq!(d4.breakdown.proxy, TrafficBytes::new(150, 600));
        assert_eq!(d4.breakdown.unattributed, TrafficBytes::new(100, 300));
        assert_eq!(d4.proxy_weighted, TrafficBytes::new(75, 300));

        // Tick 5: Zero global increment with noisy connection growth -> all categories 0.
        let s5 = snap(
            250,
            900,
            vec![conn("c1", 200, 700, &["日本 01 0.5x", "自动选择"])],
        );
        let d5 = tracker.ingest(&s5, None);
        assert!(!d5.core_restarted);
        assert!(d5.conserves_traffic());
        assert!(d5.is_zero());
    }

    #[test]
    fn tracker_handles_partial_counter_drop_and_adopt_baseline() {
        let mut tracker = TrafficAttributionTracker::new();
        let initial = snap(
            0,
            5_000,
            vec![conn("old", 0, 5_000, &["香港 01", "节点选择"])],
        );
        tracker.adopt_baseline(&initial);
        assert_eq!(tracker.tracked_connection_count(), 1);

        // Only download_total dropped (core restarted and sent upload before first poll).
        let after_restart = snap(120, 300, vec![conn("new", 100, 250, &["DIRECT"])]);
        let d = tracker.ingest(&after_restart, None);
        assert!(d.core_restarted);
        assert!(d.conserves_traffic());
        assert_eq!(d.global_delta, TrafficBytes::new(120, 300));
        assert_eq!(d.breakdown.direct, TrafficBytes::new(100, 250));
        assert_eq!(d.breakdown.unattributed, TrafficBytes::new(20, 50));
    }

    #[test]
    fn ledger_buckets_by_local_hour_and_prunes_beyond_90_days() {
        let tz_utc8 = 8 * 3_600;
        // 2026-09-01T16:30:00Z == 2026-09-02T00:30:00+08:00 (next local day!)
        let day_sep2_utc8 = CivilDate::try_new(2026, 9, 2).unwrap();
        let unix_sep2_0030 = day_sep2_utc8.start_local_secs() + 1_800 - i64::from(tz_utc8);
        assert_eq!(
            CivilDate::from_unix_secs(unix_sep2_0030, tz_utc8),
            day_sep2_utc8
        );
        assert_eq!(
            local_date_and_hour(local_hour_from_unix(unix_sep2_0030, tz_utc8)),
            (day_sep2_utc8, 0)
        );

        let mut ledger = HourlyTrafficLedger::new();
        let tick = TrafficTickDelta {
            global_delta: TrafficBytes::new(10, 90),
            breakdown: TrafficBreakdown {
                proxy: TrafficBytes::new(10, 90),
                ..TrafficBreakdown::ZERO
            },
            proxy_weighted: TrafficBytes::new(15, 135),
            core_restarted: false,
        };

        let base_hour = day_sep2_utc8.start_local_hour();
        ledger.record_at_local_hour(base_hour, &tick);
        ledger.record_at_local_hour(base_hour + 1, &tick);
        assert_eq!(ledger.len(), 2);

        // Exactly 90 days (2160h) after base_hour: base_hour is right at the boundary (kept).
        ledger.record_at_local_hour(base_hour + TRAFFIC_RETENTION_HOURS, &tick);
        assert_eq!(ledger.len(), 3);
        assert!(ledger.buckets.contains_key(&base_hour));

        // 90 days + 1 hour after base_hour: base_hour is strictly older than 90 days -> pruned;
        // base_hour + 1 is exactly 90 days old -> kept.
        ledger.record_at_local_hour(base_hour + TRAFFIC_RETENTION_HOURS + 1, &tick);
        assert!(!ledger.buckets.contains_key(&base_hour));
        assert!(ledger.buckets.contains_key(&(base_hour + 1)));
        assert_eq!(ledger.len(), 3);
    }
}
