//! Application support directories and atomic `0600` file persistence.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct AppDirs {
    pub root: PathBuf,
    pub cores_dir: PathBuf,
    pub current_json: PathBuf,
    pub home_dir: PathBuf,
    pub config_yaml: PathBuf,
    pub control_sock: PathBuf,
    pub secret_file: PathBuf,
    pub pid_file: PathBuf,
    pub settings_json: PathBuf,
    pub profiles_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppDirs {
    #[must_use]
    pub fn from_root(root: PathBuf) -> Self {
        Self {
            cores_dir: root.join("cores"),
            current_json: root.join("current.json"),
            home_dir: root.join("home"),
            config_yaml: root.join("config.yaml"),
            control_sock: root.join("controller.sock"),
            secret_file: root.join("secret"),
            pid_file: root.join("meow.pid"),
            settings_json: root.join("settings.json"),
            profiles_dir: root.join("profiles"),
            logs_dir: root.join("logs"),
            root,
        }
    }

    /// Resolves the platform application data directory (`~/Library/Application Support/Meow` on macOS).
    /// Setting `MEOW_DESKTOP_DEV=1` isolates into `Meow-Dev` so dev runs never touch an installed instance.
    #[must_use]
    pub fn default_platform() -> Self {
        let dev = std::env::var_os("MEOW_DESKTOP_DEV").is_some();
        let name = if dev { "Meow-Dev" } else { "Meow" };
        if let Ok(override_dir) = std::env::var("MEOW_DESKTOP_DATA_DIR")
            && !override_dir.trim().is_empty()
        {
            return Self::from_root(PathBuf::from(override_dir));
        }
        let base = if cfg!(target_os = "macos") {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join("Library")
                .join("Application Support")
                .join(name)
        } else if cfg!(target_os = "windows") {
            std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
                .join(name)
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join(name.to_ascii_lowercase())
        };
        Self::from_root(base)
    }

    pub fn ensure_layout(&self) -> io::Result<()> {
        for dir in [
            &self.root,
            &self.cores_dir,
            &self.home_dir,
            &self.profiles_dir,
            &self.logs_dir,
        ] {
            fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    #[must_use]
    pub fn profile_path(&self, id: &str) -> PathBuf {
        let safe: String = id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.profiles_dir.join(format!("{safe}.yaml"))
    }
}

/// Atomically writes sensitive data (config, secret, profiles) with `0600` permissions on Unix.
pub fn atomic_write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    atomic_write(path, bytes, true)
}

/// Atomically writes non-secret metadata (e.g. `current.json`, `settings.json`).
pub fn atomic_write_public(path: &Path, bytes: &[u8]) -> io::Result<()> {
    atomic_write(path, bytes, false)
}

fn atomic_write(path: &Path, bytes: &[u8], private: bool) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = if private { 0o600 } else { 0o644 };
        fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    let _ = private;
    fs::rename(&tmp, path)?;
    Ok(())
}
