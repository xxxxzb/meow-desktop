//! OS file-manager reveal, folder opening, and safe external HTTPS URL launcher.

use std::path::Path;
use std::process::Command;

use url::Url;

pub fn open_directory(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("/usr/bin/open").arg(path).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer").arg(path).spawn();
    }
}

pub fn reveal_in_file_manager(path: &Path) {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("/usr/bin/open").arg("-R").arg(path).spawn();
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Some(parent) = path.parent() {
            open_directory(parent);
        }
    }
}

/// Opens a validated `https://` URL in the user's default browser.
///
/// # Errors
/// Returns an error if the URL is invalid, does not use `https`, lacks a host, or fails to launch.
pub fn open_external_url(raw_url: &str) -> Result<(), String> {
    let parsed = Url::parse(raw_url.trim()).map_err(|e| format!("无效链接：{e}"))?;
    if parsed.scheme() != "https" {
        return Err(format!("仅允许打开 HTTPS 链接，收到 {}", parsed.scheme()));
    }
    if parsed.host_str().is_none_or(str::is_empty) {
        return Err("链接缺少有效主机名".into());
    }
    let normalized = parsed.as_str();

    #[cfg(target_os = "macos")]
    {
        Command::new("/usr/bin/open")
            .args(["-u", normalized])
            .spawn()
            .map_err(|e| format!("无法打开外部浏览器：{e}"))?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(normalized)
            .spawn()
            .map_err(|e| format!("无法打开外部浏览器：{e}"))?;
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", normalized])
            .spawn()
            .map_err(|e| format!("无法打开外部浏览器：{e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_external_url_rejects_non_https_and_malformed_inputs() {
        assert!(open_external_url("http://example.com").is_err());
        assert!(open_external_url("file:///Applications/Meowoo.app").is_err());
        assert!(open_external_url("javascript:alert(1)").is_err());
        assert!(open_external_url("-a Calculator").is_err());
        assert!(open_external_url("https://").is_err());
    }
}
