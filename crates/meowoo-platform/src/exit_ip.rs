//! Exit IP discovery through Meowoo's own loopback mixed proxy (`https://1.1.1.1/cdn-cgi/trace`).
//!
//! The public IP is kept in memory only and never logged or written to disk.

use std::net::IpAddr;
use std::time::Duration;

const TRACE_URL: &str = "https://1.1.1.1/cdn-cgi/trace";
const MAX_BODY_BYTES: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExitIpLookup {
    pub ip: String,
    pub country_code: Option<String>,
    pub location_label: Option<String>,
}

pub async fn lookup_exit_ip(mixed_port: u16) -> Option<ExitIpLookup> {
    let proxy = reqwest::Proxy::all(format!("http://127.0.0.1:{mixed_port}")).ok()?;
    let client = reqwest::Client::builder()
        .proxy(proxy)
        .timeout(Duration::from_secs(8))
        .build()
        .ok()?;
    let resp = client.get(TRACE_URL).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    let slice = &bytes[..bytes.len().min(MAX_BODY_BYTES)];
    parse_trace(&String::from_utf8_lossy(slice))
}

#[must_use]
pub fn parse_trace(body: &str) -> Option<ExitIpLookup> {
    let mut ip: Option<String> = None;
    let mut loc: Option<String> = None;
    for line in body.lines() {
        if let Some(val) = line.strip_prefix("ip=") {
            let trimmed = val.trim();
            if trimmed.parse::<IpAddr>().is_ok() {
                ip = Some(trimmed.to_string());
            }
        } else if let Some(val) = line.strip_prefix("loc=") {
            let code = val.trim().to_ascii_uppercase();
            if code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic()) {
                loc = Some(code);
            }
        }
    }
    let ip = ip?;
    let location_label = loc.as_deref().map(country_name_zh).map(String::from);
    Some(ExitIpLookup {
        ip,
        country_code: loc,
        location_label,
    })
}

fn country_name_zh(code: &str) -> &'static str {
    match code {
        "JP" => "日本",
        "HK" => "中国香港",
        "SG" => "新加坡",
        "US" => "美国",
        "TW" => "中国台湾",
        "GB" => "英国",
        "DE" => "德国",
        "NL" => "荷兰",
        "FR" => "法国",
        "KR" => "韩国",
        "CN" => "中国",
        _ => "海外节点",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cloudflare_trace_and_validates_ip() {
        let trace = "fl=1\nip=203.0.113.24\nloc=JP\n";
        let got = parse_trace(trace).unwrap();
        assert_eq!(got.ip, "203.0.113.24");
        assert_eq!(got.country_code.as_deref(), Some("JP"));
        assert_eq!(got.location_label.as_deref(), Some("日本"));

        assert!(parse_trace("ip=not-an-ip\nloc=JP\n").is_none());
    }
}
