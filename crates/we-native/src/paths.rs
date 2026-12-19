// SPDX-License-Identifier: MIT
//
//! XDG 路径（内核侧）与旧数据迁移。
//!
//! 规则与界面侧 `wallpaper-hub/src/paths.rs` 一致：内核不能依赖 cosmic-config，
//! 但两边必须读同一份 XDG data 目录和同一份 `library_dirs` 状态文件。

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// 本地库默认子目录名（放在系统“图片”目录下）。
pub const WALLPAPERS_DIR_NAME: &str = "Wallpapers";
/// 旧版本的默认库目录名（保留为 legacy 次级根）。
pub const LEGACY_DIR_NAME: &str = "Templates";
/// 当前应用 ID（cosmic 配置目录名）。
pub const APP_ID: &str = "io.github.sunrise_valley.wallpaper_hub";
/// 旧应用 ID（只用于读取升级前的 cosmic 配置，按新→旧排列）。
pub const LEGACY_APP_IDS: &[&str] = &[
    "io.github.sunrise_valley.WallpaperHub",
    "io.github.wallpaperhub.WallpaperHub",
];

fn nonempty_absolute(v: Option<&OsStr>) -> Option<PathBuf> {
    let v = v?;
    if v.is_empty() {
        return None;
    }
    let p = PathBuf::from(v);
    p.is_absolute().then_some(p)
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn xdg_data_home() -> PathBuf {
    nonempty_absolute(std::env::var_os("XDG_DATA_HOME").as_deref())
        .unwrap_or_else(|| home().join(".local/share"))
}

pub fn data_dir() -> PathBuf {
    if let Some(d) = nonempty_absolute(std::env::var_os("WPHUB_DATA_DIR").as_deref()) {
        return d;
    }
    xdg_data_home().join("wallpaper-hub")
}

fn xdg_config_home() -> PathBuf {
    nonempty_absolute(std::env::var_os("XDG_CONFIG_HOME").as_deref())
        .unwrap_or_else(|| home().join(".config"))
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

/// 系统“图片”目录：`XDG_PICTURES_DIR` → `user-dirs.dirs` → `~/Pictures`。
pub fn pictures_dir() -> PathBuf {
    let home = home();
    let env = std::env::var_os("XDG_PICTURES_DIR");
    let user_dirs = std::fs::read_to_string(xdg_config_home().join("user-dirs.dirs")).ok();
    pictures_dir_in(&home, env.as_deref(), user_dirs.as_deref())
}

pub fn default_wallpaper_root() -> PathBuf {
    pictures_dir().join(WALLPAPERS_DIR_NAME)
}

pub fn legacy_wallpaper_root() -> PathBuf {
    home().join(LEGACY_DIR_NAME)
}

fn copy_missing_file(src: &Path, dst: &Path) {
    if dst.exists() {
        return;
    }
    let Ok(md) = std::fs::symlink_metadata(src) else {
        return;
    };
    if md.file_type().is_symlink() || !md.is_file() {
        return;
    }
    match std::fs::copy(src, dst) {
        Ok(_) => eprintln!("[迁移] {} → {}", src.display(), dst.display()),
        Err(e) => eprintln!("[迁移] 复制 {} 失败：{e}", src.display()),
    }
}

/// 旧 `~/.local/share/wallpaper-hub` → XDG data 目录（只复制内核会用到的文件）。
pub fn migrate_legacy_data() {
    if std::env::var_os("WPHUB_DATA_DIR").is_some() {
        return;
    }
    let old = home().join(".local/share/wallpaper-hub");
    let new = data_dir();
    if old == new || !old.is_dir() {
        return;
    }
    let marker = new.join(".migrated-kernel-data-v1");
    if marker.exists() {
        return;
    }
    if let Err(e) = std::fs::create_dir_all(&new) {
        eprintln!("[迁移] 建不了 {}：{e}", new.display());
        return;
    }
    for name in ["library_dirs", "prop_overrides.json", "scene_fps.json"] {
        copy_missing_file(&old.join(name), &new.join(name));
    }
    let _ = std::fs::write(&marker, format!("migrated from {}\n", old.display()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_dir_parsing_matches_hub_rules() {
        let home = Path::new("/home/u");
        assert_eq!(
            pictures_dir_in(home, Some(OsStr::new("/pics")), None),
            PathBuf::from("/pics")
        );
        assert_eq!(
            pictures_dir_in(home, None, Some("XDG_PICTURES_DIR=\"$HOME/图片\"")),
            PathBuf::from("/home/u/图片")
        );
        assert_eq!(
            pictures_dir_in(home, None, Some("XDG_PICTURES_DIR=\"relative\"")),
            PathBuf::from("/home/u/Pictures")
        );
        assert_eq!(pictures_dir_in(home, None, None), PathBuf::from("/home/u/Pictures"));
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
}
