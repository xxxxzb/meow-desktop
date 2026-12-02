//! Login item registration (macOS LaunchAgent plist; disabled in dev builds).

use std::fs;
use std::path::PathBuf;

use thiserror::Error;

const PLIST_NAME: &str = "app.meow.desktop.plist";

#[derive(Debug, Error)]
pub enum LoginItemError {
    #[error("login item is disabled in development mode")]
    DisabledInDev,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub fn set_launch_at_login(enabled: bool) -> Result<(), LoginItemError> {
    if std::env::var_os("MEOW_DESKTOP_DEV").is_some() {
        return Err(LoginItemError::DisabledInDev);
    }
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    let Some(home) = std::env::var_os("HOME") else {
        return Ok(());
    };
    let dir = PathBuf::from(home).join("Library/LaunchAgents");
    let plist_path = dir.join(PLIST_NAME);
    if !enabled {
        let _ = fs::remove_file(&plist_path);
        return Ok(());
    }
    fs::create_dir_all(&dir)?;
    let exe = std::env::current_exe()?;
    let exe_str = exe.to_string_lossy();
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>app.meow.desktop</string>
  <key>ProgramArguments</key>
  <array>
    <string>{exe_str}</string>
    <string>--background</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
</dict>
</plist>
"#
    );
    fs::write(plist_path, content)?;
    Ok(())
}
