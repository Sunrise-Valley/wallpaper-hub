// SPDX-License-Identifier: LicenseRef-MIT-NC
//
//! XDG paths shared by the kernel and the Hub.
//!
//! * application data: `$XDG_DATA_HOME/wallpaper-hub` (default `~/.local/share/wallpaper-hub`)
//! * user config: `$XDG_CONFIG_HOME` (default `~/.config`)
//! * default wallpaper library root: `${XDG_PICTURES_DIR:-$HOME/Pictures}/Wallpapers`
//! * legacy library root: `$HOME/Templates` (kept as a secondary root; never migrated)

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Default local-library subdirectory name under the system Pictures directory.
pub const WALLPAPERS_DIR_NAME: &str = "Wallpapers";
/// Legacy default library directory name (kept as a legacy secondary root).
pub const LEGACY_DIR_NAME: &str = "Templates";

/// Legacy application IDs used for configuration migration, newest first.
pub const LEGACY_APP_IDS: &[&str] = &[
    "io.github.sunrise_valley.WallpaperHub",
    "io.github.wallpaperhub.WallpaperHub",
];
/// Current application ID.
///
/// Flathub maps `io.github.*` IDs to `https://github.com/<owner>/<repo>` by replacing
/// `_` with `-` (case-insensitive).
pub const APP_ID: &str = "io.github.sunrise_valley.wallpaper_hub";

fn nonempty_absolute(v: Option<&OsStr>) -> Option<PathBuf> {
    let v = v?;
    if v.is_empty() {
        return None;
    }
    let p = PathBuf::from(v);
    p.is_absolute().then_some(p)
}

/// Per-user runtime directory (`$XDG_RUNTIME_DIR`), falling back to the
/// conventional `/run/user/1000` path like the original Hub client did.
pub fn runtime_dir() -> PathBuf {
    runtime_dir_in(std::env::var_os("XDG_RUNTIME_DIR").as_deref())
}

fn runtime_dir_in(value: Option<&OsStr>) -> PathBuf {
    nonempty_absolute(value).unwrap_or_else(|| PathBuf::from("/run/user/1000"))
}

/// Control socket owned by the host kernel service. Lives in its own
/// `$XDG_RUNTIME_DIR/wallpaper-hub/` directory; clients also recognize the
/// legacy `$XDG_RUNTIME_DIR/we-native.sock` path for compatibility.
pub fn kernel_socket_path() -> PathBuf {
    runtime_dir().join("wallpaper-hub").join("kernel.sock")
}

/// Legacy kernel socket location used by older releases.
pub fn legacy_kernel_socket_path() -> PathBuf {
    runtime_dir().join("we-native.sock")
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn xdg_data_home() -> PathBuf {
    xdg_data_home_in(std::env::var_os("XDG_DATA_HOME").as_deref(), &home())
}

fn xdg_data_home_in(value: Option<&OsStr>, home: &Path) -> PathBuf {
    nonempty_absolute(value).unwrap_or_else(|| home.join(".local/share"))
}

pub fn xdg_config_home() -> PathBuf {
    xdg_config_home_in(std::env::var_os("XDG_CONFIG_HOME").as_deref(), &home())
}

fn xdg_config_home_in(value: Option<&OsStr>, home: &Path) -> PathBuf {
    nonempty_absolute(value).unwrap_or_else(|| home.join(".config"))
}

/// Application data directory. `WPHUB_DATA_DIR` overrides it for scripted tests.
pub fn data_dir() -> PathBuf {
    if let Some(d) = nonempty_absolute(std::env::var_os("WPHUB_DATA_DIR").as_deref()) {
        return d;
    }
    xdg_data_home().join("wallpaper-hub")
}

fn pictures_dir_in(home: &Path, env: Option<&OsStr>, user_dirs: Option<&str>) -> PathBuf {
    if let Some(p) = nonempty_absolute(env) {
        return p;
    }
    if let Some(text) = user_dirs {
        for line in text.lines() {
            let Some(value) = line.trim().strip_prefix("XDG_PICTURES_DIR=") else {
                continue;
            };
            let value = value.trim().trim_matches('"').trim();
            if value.is_empty() {
                break;
            }
            let path = if value == "$HOME" || value == "${HOME}" {
                home.to_path_buf()
            } else if let Some(rest) = value
                .strip_prefix("$HOME/")
                .or_else(|| value.strip_prefix("${HOME}/"))
            {
                home.join(rest)
            } else {
                PathBuf::from(value)
            };
            if path.is_absolute() {
                return path;
            }
        }
    }
    home.join("Pictures")
}

/// System Pictures directory: `XDG_PICTURES_DIR` -> `user-dirs.dirs` -> `~/Pictures`.
pub fn pictures_dir() -> PathBuf {
    let home = home();
    let env = std::env::var_os("XDG_PICTURES_DIR");
    let user_dirs = std::fs::read_to_string(xdg_config_home().join("user-dirs.dirs")).ok();
    pictures_dir_in(&home, env.as_deref(), user_dirs.as_deref())
}

/// Default wallpaper library root: `<Pictures>/Wallpapers`.
pub fn default_wallpaper_root() -> PathBuf {
    pictures_dir().join(WALLPAPERS_DIR_NAME)
}

/// Legacy wallpaper library root: `~/Templates` (kept as a secondary root).
pub fn legacy_wallpaper_root() -> PathBuf {
    home().join(LEGACY_DIR_NAME)
}

fn copy_missing_file(src: &Path, dst: &Path) -> bool {
    if dst.exists() {
        return false;
    }
    let Ok(md) = std::fs::symlink_metadata(src) else {
        return false;
    };
    if md.file_type().is_symlink() || !md.is_file() {
        return false;
    }
    match std::fs::copy(src, dst) {
        Ok(_) => {
            eprintln!("[迁移] {} → {}", src.display(), dst.display());
            true
        }
        Err(e) => {
            eprintln!("[迁移] 复制 {} 失败：{e}", src.display());
            false
        }
    }
}

/// Copy known files from an old data directory to the new one, without overwriting
/// existing files or moving the directory. A marker skips files already migrated.
pub fn migrate_known_files(old: &Path, new: &Path, files: &[&str], marker_name: &str) {
    if old == new || !old.is_dir() {
        return;
    }
    let marker = new.join(marker_name);
    if marker.exists() {
        return;
    }
    if let Err(e) = std::fs::create_dir_all(new) {
        eprintln!("[迁移] 建不了 {}：{e}", new.display());
        return;
    }
    for name in files {
        copy_missing_file(&old.join(name), &new.join(name));
    }
    let _ = std::fs::write(marker, format!("migrated from {}\n", old.display()));
}

/// Copy the legacy `~/.local/share/wallpaper-hub` files into the XDG data directory.
/// Each caller chooses its file list and marker (Hub vs kernel migration batches).
pub fn migrate_legacy_data_files(files: &[&str], marker_name: &str) {
    if std::env::var_os("WPHUB_DATA_DIR").is_some() {
        return;
    }
    let old = home().join(".local/share/wallpaper-hub");
    let new = data_dir();
    migrate_known_files(&old, &new, files, marker_name);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn tmpdir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "we-core-paths-{tag}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn data_home_prefers_absolute_xdg_value() {
        let home = Path::new("/home/u");
        assert_eq!(
            xdg_data_home_in(Some(OsStr::new("/data")), home),
            PathBuf::from("/data")
        );
        assert_eq!(
            xdg_data_home_in(Some(OsStr::new("relative")), home),
            PathBuf::from("/home/u/.local/share"),
            "relative paths are ignored per XDG spec"
        );
        assert_eq!(xdg_data_home_in(None, home), PathBuf::from("/home/u/.local/share"));
        assert_eq!(
            xdg_config_home_in(Some(OsStr::new("/cfg")), home),
            PathBuf::from("/cfg")
        );
    }

    #[test]
    fn pictures_prefers_env_then_user_dirs_then_fallback() {
        let home = Path::new("/home/u");
        assert_eq!(
            pictures_dir_in(home, Some(OsStr::new("/pics")), None),
            PathBuf::from("/pics")
        );
        assert_eq!(
            pictures_dir_in(
                home,
                None,
                Some("# comment\nXDG_PICTURES_DIR=\"$HOME/图片\"\n")
            ),
            PathBuf::from("/home/u/图片")
        );
        assert_eq!(
            pictures_dir_in(home, None, Some("XDG_PICTURES_DIR=\"$HOME\"")),
            PathBuf::from("/home/u")
        );
        assert_eq!(
            pictures_dir_in(home, None, Some("XDG_PICTURES_DIR=\"relative\"")),
            PathBuf::from("/home/u/Pictures")
        );
        assert_eq!(pictures_dir_in(home, None, None), PathBuf::from("/home/u/Pictures"));
    }

    #[test]
    fn legacy_data_migration_copies_known_files_only() {
        let root = tmpdir("migrate");
        let old = root.join("old");
        let new = root.join("new");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("library_dirs"), "/walls\n").unwrap();
        std::fs::write(old.join("steam_token.json"), "secret").unwrap();
        std::fs::write(old.join("videos"), "not migrated").unwrap();

        migrate_known_files(&old, &new, &["library_dirs", "steam_token.json"], ".marker");
        assert_eq!(std::fs::read_to_string(new.join("library_dirs")).unwrap(), "/walls\n");
        assert!(!new.join("videos").exists());
        assert!(new.join(".marker").exists());

        std::fs::write(new.join("library_dirs"), "/new\n").unwrap();
        migrate_known_files(&old, &new, &["library_dirs", "steam_token.json"], ".marker");
        assert_eq!(std::fs::read_to_string(new.join("library_dirs")).unwrap(), "/new\n");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn kernel_socket_lives_in_its_own_runtime_dir_with_legacy_companion() {
        let rt = PathBuf::from("/run/user/1000");
        assert_eq!(
            runtime_dir_in(Some(OsStr::new("/run/user/1000"))),
            rt
        );
        assert_eq!(
            runtime_dir_in(Some(OsStr::new("relative"))),
            PathBuf::from("/run/user/1000")
        );
        let sock = kernel_socket_path();
        assert!(sock.ends_with("wallpaper-hub/kernel.sock"), "{sock:?}");
        assert!(
            legacy_kernel_socket_path().ends_with("we-native.sock"),
            "{:?}",
            legacy_kernel_socket_path()
        );
    }

    #[test]
    fn data_dir_falls_back_to_local_share() {
        let home = home();
        if std::env::var_os("XDG_DATA_HOME").is_none()
            && std::env::var_os("WPHUB_DATA_DIR").is_none()
        {
            assert_eq!(data_dir(), home.join(".local/share/wallpaper-hub"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn migrated_token_keeps_0600() {
        use std::os::unix::fs::PermissionsExt;
        let root = tmpdir("token-mode");
        let old = root.join("old.json");
        let new = root.join("new.json");
        std::fs::write(&old, "token").unwrap();
        std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o600)).unwrap();
        copy_missing_file(&old, &new);
        assert_eq!(
            std::fs::metadata(&new).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let _ = std::fs::remove_dir_all(root);
    }
}
