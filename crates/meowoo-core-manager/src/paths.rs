//! Application support directories and atomic `0600` file persistence.

use std::ffi::OsStr;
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
    pub traffic_ledger_json: PathBuf,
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
            traffic_ledger_json: root.join("traffic_ledger.json"),
            profiles_dir: root.join("profiles"),
            logs_dir: root.join("logs"),
            root,
        }
    }

    /// Resolves the platform application data directory (`~/Library/Application Support/Meowoo` on macOS).
    /// Setting `MEOWOO_DEV=1` isolates into `Meowoo-Dev` so dev runs never touch an installed instance.
    #[must_use]
    pub fn default_platform() -> Self {
        let dev = std::env::var_os("MEOWOO_DEV").is_some();
        let override_dir = std::env::var_os("MEOWOO_DATA_DIR");
        let root = resolve_platform_root(
            dev,
            override_dir.as_deref(),
            std::env::var_os("HOME").as_deref(),
            std::env::var_os("APPDATA").as_deref(),
            std::env::var_os("XDG_DATA_HOME").as_deref(),
        );
        Self::from_root(root)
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
        let safe = sanitize_profile_id(id);
        self.profiles_dir.join(format!("{safe}.yaml"))
    }

    /// Private (`0600`) sidecar storing the external filesystem path for a linked local-file profile.
    #[must_use]
    pub fn profile_source_path(&self, id: &str) -> PathBuf {
        let safe = sanitize_profile_id(id);
        self.profiles_dir.join(format!("{safe}.source"))
    }
}

fn sanitize_profile_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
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
    let mut tmp_name = path.as_os_str().to_os_string();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    #[cfg(unix)]
    {
        use std::io::Write as _;
        use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
        let mode = if private { 0o600 } else { 0o644 };
        let write_res = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(mode)
            .open(&tmp)
            .and_then(|mut file| {
                file.write_all(bytes)?;
                file.set_permissions(fs::Permissions::from_mode(mode))
            });
        if let Err(err) = write_res {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = private;
        if let Err(err) = fs::write(&tmp, bytes) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

fn resolve_platform_root(
    dev: bool,
    override_dir: Option<&OsStr>,
    home: Option<&OsStr>,
    appdata: Option<&OsStr>,
    xdg_data_home: Option<&OsStr>,
) -> PathBuf {
    let name = if dev { "Meowoo-Dev" } else { "Meowoo" };
    if let Some(dir) = override_dir
        && !dir.to_string_lossy().trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    if cfg!(target_os = "macos") {
        home.map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("Library")
            .join("Application Support")
            .join(name)
    } else if cfg!(target_os = "windows") {
        appdata
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join(name)
    } else {
        xdg_data_home
            .map(PathBuf::from)
            .or_else(|| home.map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join(name.to_ascii_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_root_uses_fresh_meowoo_dir_and_respects_dev_and_override() {
        let home = Some(OsStr::new("/tmp/fake-home"));
        let prod = resolve_platform_root(false, None, home, None, None);
        let dev = resolve_platform_root(true, None, home, None, None);
        #[cfg(target_os = "macos")]
        {
            assert_eq!(
                prod,
                PathBuf::from("/tmp/fake-home/Library/Application Support/Meowoo")
            );
            assert_eq!(
                dev,
                PathBuf::from("/tmp/fake-home/Library/Application Support/Meowoo-Dev")
            );
        }
        let custom = resolve_platform_root(
            false,
            Some(OsStr::new("/tmp/custom-meowoo")),
            home,
            None,
            None,
        );
        assert_eq!(custom, PathBuf::from("/tmp/custom-meowoo"));

        let empty_override =
            resolve_platform_root(false, Some(OsStr::new("   ")), home, None, None);
        assert_eq!(empty_override, prod);
    }

    #[test]
    fn profile_source_path_sanitizes_id_and_atomic_write_private_sets_0600() {
        let tmp = std::env::temp_dir().join(format!("meowoo-paths-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let dirs = AppDirs::from_root(tmp.clone());
        dirs.ensure_layout().expect("layout");

        let yaml_path = dirs.profile_path("../evil/local-1");
        let source_path = dirs.profile_source_path("../evil/local-1");
        assert_eq!(yaml_path.parent(), Some(dirs.profiles_dir.as_path()));
        assert_eq!(source_path.parent(), Some(dirs.profiles_dir.as_path()));
        assert_eq!(
            yaml_path.file_name().and_then(|s| s.to_str()),
            Some("___evil_local-1.yaml")
        );
        assert_eq!(
            source_path.file_name().and_then(|s| s.to_str()),
            Some("___evil_local-1.source")
        );

        atomic_write_private(&source_path, b"/tmp/example.yaml").expect("write private");
        assert_eq!(
            fs::read_to_string(&source_path).unwrap(),
            "/tmp/example.yaml"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(&source_path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "private source sidecar must be 0600");
        }
        let _ = fs::remove_dir_all(&tmp);
    }
}
