// SPDX-License-Identifier: MIT
//
//! XDG 路径与一次性迁移。
//!
//! * 应用数据：`$XDG_DATA_HOME/wallpaper-hub`（默认 `~/.local/share/wallpaper-hub`）
//! * 用户配置：`$XDG_CONFIG_HOME`（默认 `~/.config`；cosmic-config 自己会用）
//! * 壁纸库默认目录：`${XDG_PICTURES_DIR:-$HOME/Pictures}/Wallpapers`
//! * 旧壁纸目录：`$HOME/Templates`（保留为次级根，不搬家）
//!
//! 旧版本把数据写在 `~/.local/share/wallpaper-hub`；如果用户设置了
//! `XDG_DATA_HOME`，这里会把已知状态文件复制到新位置（不覆盖新文件，不动壁纸）。
//! 旧的 cosmic 配置目录在应用 ID 改名后也做一次复制。

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// 本地库默认子目录名（放在系统“图片”目录下）。
pub const WALLPAPERS_DIR_NAME: &str = "Wallpapers";
/// 旧版本的默认库目录名（保留为 legacy 次级根）。
pub const LEGACY_DIR_NAME: &str = "Templates";

/// 旧应用 ID（配置迁移用，按新→旧排列）。
pub const LEGACY_APP_IDS: &[&str] = &[
    "io.github.sunrise_valley.WallpaperHub",
    "io.github.wallpaperhub.WallpaperHub",
];
/// 当前应用 ID。
///
/// Flathub 对 `io.github.*` 的映射规则：把 `_` 换成 `-` 后得到仓库 URL
/// `https://github.com/sunrise-valley/wallpaper-hub`（大小写不敏感）。
pub const APP_ID: &str = "io.github.sunrise_valley.wallpaper_hub";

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

/// 应用数据目录。`WPHUB_DATA_DIR` 只给脚本化验收/测试用，会整体覆盖。
pub fn data_dir() -> PathBuf {
    if let Some(d) = nonempty_absolute(std::env::var_os("WPHUB_DATA_DIR").as_deref()) {
        return d;
    }
    xdg_data_home().join("wallpaper-hub")
}

/// 系统“图片”目录：`XDG_PICTURES_DIR` 环境变量 → `user-dirs.dirs` → `~/Pictures`。
pub fn pictures_dir() -> PathBuf {
    let home = home();
    let env = std::env::var_os("XDG_PICTURES_DIR");
    let user_dirs = std::fs::read_to_string(xdg_config_home().join("user-dirs.dirs")).ok();
    pictures_dir_in(&home, env.as_deref(), user_dirs.as_deref())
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

/// 新默认壁纸库根：`<图片目录>/Wallpapers`。
pub fn default_wallpaper_root() -> PathBuf {
    pictures_dir().join(WALLPAPERS_DIR_NAME)
}

/// 旧默认壁纸库根：`~/Templates`（只作为 legacy 次级根）。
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

/// 把旧目录里的**已知文件**复制到新目录；不覆盖新文件、不移动目录。
/// `marker` 存在时整体跳过（每个迁移批次用自己的 marker）。
fn migrate_known_files(old: &Path, new: &Path, files: &[&str], marker_name: &str) {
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

/// 把旧 `~/.local/share/wallpaper-hub` 里的已知状态文件复制到 XDG data 目录。
/// 不覆盖新文件、不移动目录、不动壁纸；`WPHUB_DATA_DIR` 覆盖时不迁移。
pub fn migrate_legacy_data() {
    if std::env::var_os("WPHUB_DATA_DIR").is_some() {
        return;
    }
    let old = home().join(".local/share/wallpaper-hub");
    let new = data_dir();
    migrate_known_files(
        &old,
        &new,
        &[
            "library_dirs",
            "prop_overrides.json",
            "scene_fps.json",
            "presets.json",
            "steam_token.json",
        ],
        ".migrated-ui-data-v1",
    );
}

fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let md = std::fs::symlink_metadata(&from)?;
        if md.file_type().is_symlink() {
            continue;
        }
        if md.is_dir() {
            copy_dir(&from, &to)?;
        } else if md.is_file() {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// 应用 ID 改名后，把旧 cosmic 配置目录复制到新 ID 下。
///
/// 只在**新目录不存在**时复制；旧目录原样保留。用临时目录再 rename，避免把
/// 半份配置留在 cosmic 会读取的位置。
pub fn migrate_cosmic_config(old_id: &str, new_id: &str) {
    if old_id == new_id {
        return;
    }
    migrate_cosmic_config_in(&xdg_config_home().join("cosmic"), old_id, new_id);
}

fn copy_dir_missing(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let md = std::fs::symlink_metadata(&from)?;
        if md.file_type().is_symlink() {
            continue;
        }
        if md.is_dir() {
            copy_dir_missing(&from, &to)?;
        } else if md.is_file() && !to.exists() {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn migrate_cosmic_config_in(base: &Path, old_id: &str, new_id: &str) {
    let old = base.join(old_id);
    let new = base.join(new_id);
    if !old.is_dir() {
        return;
    }
    // 新目录可能已经被 cosmic-config 先创建成空目录：只补缺失文件，绝不覆盖用户值。
    if new.exists() {
        if let Err(e) = copy_dir_missing(&old, &new) {
            eprintln!("[迁移] cosmic 配置补全失败：{e}");
        }
        return;
    }
    let tmp = base.join(format!(".{new_id}.migrating-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    match copy_dir(&old, &tmp) {
        Ok(()) => {
            if let Err(e) = std::fs::rename(&tmp, &new) {
                eprintln!("[迁移] cosmic 配置 rename 失败：{e}");
                let _ = std::fs::remove_dir_all(&tmp);
            } else {
                eprintln!(
                    "[迁移] cosmic 配置 {} → {}",
                    old.display(),
                    new.display()
                );
            }
        }
        Err(e) => {
            eprintln!("[迁移] cosmic 配置复制失败：{e}");
            let _ = std::fs::remove_dir_all(&tmp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn tmpdir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "wphub-paths-{tag}-{}-{}",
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
            "相对路径按 XDG 规范忽略"
        );
        assert_eq!(
            xdg_data_home_in(None, home),
            PathBuf::from("/home/u/.local/share")
        );
        assert_eq!(
            xdg_config_home_in(Some(OsStr::new("/cfg")), home),
            PathBuf::from("/cfg")
        );
    }

    #[test]
    fn pictures_prefers_env_then_user_dirs_then_fallback() {
        let home = Path::new("/home/u");
        assert_eq!(
            pictures_dir_in(home, Some(OsStr::new("/pics")), Some("XDG_PICTURES_DIR=\"$HOME/Pictures\"")),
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
            PathBuf::from("/home/u/Pictures"),
            "相对路径不可用，退回 ~/Pictures"
        );
        assert_eq!(
            pictures_dir_in(home, None, None),
            PathBuf::from("/home/u/Pictures")
        );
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

        migrate_known_files(
            &old,
            &new,
            &["library_dirs", "steam_token.json"],
            ".marker",
        );
        assert_eq!(std::fs::read_to_string(new.join("library_dirs")).unwrap(), "/walls\n");
        assert!(!new.join("videos").exists(), "不在清单里的文件不能复制");
        assert!(new.join(".marker").exists());

        // 不覆盖新文件；marker 存在时整批跳过。
        std::fs::write(new.join("library_dirs"), "/new\n").unwrap();
        migrate_known_files(
            &old,
            &new,
            &["library_dirs", "steam_token.json"],
            ".marker",
        );
        assert_eq!(std::fs::read_to_string(new.join("library_dirs")).unwrap(), "/new\n");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn cosmic_config_copy_skips_symlinks_and_existing_target() {
        let root = tmpdir("config");
        let old = root.join("old");
        let new = root.join("new");
        std::fs::create_dir_all(old.join("v1")).unwrap();
        std::fs::write(old.join("v1/default_fps"), "30").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/passwd", old.join("leak")).unwrap();
        copy_dir(&old, &new).unwrap();
        assert_eq!(std::fs::read_to_string(new.join("v1/default_fps")).unwrap(), "30");
        assert!(!new.join("leak").exists(), "符号链接不能复制");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn app_id_migration_copies_each_old_config_once() {
        for legacy in LEGACY_APP_IDS {
            let root = tmpdir("appid");
            let base = root.join("cosmic");
            std::fs::create_dir_all(base.join(legacy).join("v1")).unwrap();
            std::fs::write(base.join(legacy).join("v1/default_fps"), "27").unwrap();
            std::fs::write(base.join(legacy).join("v1/extra"), "keep").unwrap();
            migrate_cosmic_config_in(&base, legacy, APP_ID);
            assert_eq!(
                std::fs::read_to_string(base.join(APP_ID).join("v1/default_fps")).unwrap(),
                "27"
            );
            assert_eq!(
                std::fs::read_to_string(base.join(APP_ID).join("v1/extra")).unwrap(),
                "keep"
            );
            // 新目录已存在 ⇒ 只补缺失文件，不覆盖用户后来改过的值
            std::fs::write(base.join(APP_ID).join("v1/default_fps"), "40").unwrap();
            std::fs::remove_file(base.join(APP_ID).join("v1/extra")).unwrap();
            migrate_cosmic_config_in(&base, legacy, APP_ID);
            assert_eq!(
                std::fs::read_to_string(base.join(APP_ID).join("v1/default_fps")).unwrap(),
                "40"
            );
            assert_eq!(
                std::fs::read_to_string(base.join(APP_ID).join("v1/extra")).unwrap(),
                "keep",
                "新目录已有内容时补全缺失文件"
            );
            let _ = std::fs::remove_dir_all(root);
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
