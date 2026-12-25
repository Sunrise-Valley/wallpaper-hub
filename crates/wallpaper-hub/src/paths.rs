// SPDX-License-Identifier: LicenseRef-MIT-NC
//
//! Hub-side path helpers. The shared XDG rules live in `we-core::paths`;
//! this module keeps the Hub's one-time cosmic-config migration.

#[allow(unused_imports)]
pub use we_core::paths::{
    APP_ID, LEGACY_APP_IDS, LEGACY_DIR_NAME, WALLPAPERS_DIR_NAME, data_dir, default_wallpaper_root,
    home, kernel_socket_path, legacy_kernel_socket_path, legacy_wallpaper_root, pictures_dir,
    xdg_config_home, xdg_data_home,
};

#[allow(unused_imports)]
use std::path::{Path, PathBuf};

/// Copy known UI files from legacy `~/.local/share/wallpaper-hub` into the XDG
/// data directory. Never overwrites existing files or touches wallpapers.
pub fn migrate_legacy_data() {
    we_core::paths::migrate_legacy_data_files(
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

/// After the application ID rename, copy the old cosmic-config directory to the
/// new ID. Only copies when the new directory does not exist yet; old data is
/// left untouched. Uses a temporary directory + rename to avoid leaving a
/// partially copied config where cosmic-config would read it.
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
    // cosmic-config may already have created the new directory as empty: only
    // fill in missing files, never overwrite a user's value.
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
            // New directory exists: only fill missing files, don't overwrite
            // values the user changed afterwards.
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
}
