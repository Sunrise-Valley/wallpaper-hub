// SPDX-License-Identifier: MIT
//!
//! Wallpaper Engine 内置资产（shaders / models / effects / materials ...）的查找。
//!
//! **本仓库与安装包不包含任何 Wallpaper Engine 官方资产**。引用引擎内置资产的场景
//! 需要用户本机已通过 Steam 安装 Wallpaper Engine（app 431960）：这里只负责自动定位
//! 用户自己的 Steam 目录并返回其 `steamapps/common/wallpaper_engine/assets`。
//!
//! 查找顺序：
//! 1. `WE_ASSETS_DIR`（如果存在且是目录；开发/特殊安装的手动覆盖）；
//! 2. Steam 安装目录（原生、Flatpak、Snap 的常见位置）下的
//!    `steamapps/common/wallpaper_engine/assets`；
//! 3. 各 Steam 根的 `steamapps/libraryfolders.vdf` / `config/libraryfolders.vdf`
//!    里列出的额外库目录（支持新版 `"path"` 与旧版 `"1" "/path"` 两种键值格式）。

use std::path::{Path, PathBuf};

/// 找不到任何可用资产目录时的占位路径（保持旧调用方的路径形状，错误信息可读）。
pub const MISSING_ASSETS_PATH: &str = "/nonexistent/wallpaper-hub-assets";
const WE_COMMON_DIR: &str = "wallpaper_engine";

/// 返回可用的 Wallpaper Engine assets 目录。
/// 显式覆盖存在就优先；否则扫描本机 Steam 安装；都没有时返回占位路径。
pub fn resolve_external_assets(
    explicit: Option<&Path>,
    home: Option<&Path>,
    xdg_data_home: Option<&Path>,
) -> PathBuf {
    if let Some(p) = explicit {
        if p.is_dir() {
            return p.to_path_buf();
        }
    }
    if let Some(home) = home {
        if let Some(found) = find_steam_wallpaper_engine_assets(home, xdg_data_home) {
            return found;
        }
    }
    explicit
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(MISSING_ASSETS_PATH))
}

/// 扫描用户 HOME 下的 Steam 目录（含 Flatpak/Snap）以及 libraryfolders.vdf 里的额外库。
pub fn find_steam_wallpaper_engine_assets(
    home: &Path,
    xdg_data_home: Option<&Path>,
) -> Option<PathBuf> {
    for root in steam_roots(home, xdg_data_home) {
        if !root.is_dir() {
            continue;
        }
        if let Some(p) = assets_in_library(&root) {
            return Some(p);
        }
        // Steam 新版本把 libraryfolders.vdf 放在 config/，旧版本放在 steamapps/。
        for vdf in [
            root.join("steamapps/libraryfolders.vdf"),
            root.join("config/libraryfolders.vdf"),
        ] {
            let Ok(text) = std::fs::read_to_string(&vdf) else {
                continue;
            };
            for lib in parse_library_folders(&text) {
                if let Some(p) = assets_in_library(&lib) {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn steam_roots(home: &Path, xdg_data_home: Option<&Path>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut add = |p: PathBuf| {
        if !roots.contains(&p) {
            roots.push(p);
        }
    };
    if let Some(xdg) = xdg_data_home {
        add(xdg.join("Steam"));
    }
    // 标准 Linux Steam 安装及其符号链接
    add(home.join(".local/share/Steam"));
    add(home.join(".steam/steam"));
    add(home.join(".steam/root"));
    add(home.join("Steam"));
    // Flatpak Steam（两个历史/当前数据位置）
    add(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
    add(home.join(".var/app/com.valvesoftware.Steam/data/Steam"));
    // Snap Steam
    add(home.join("snap/steam/common/.local/share/Steam"));
    roots
}

/// 某个 Steam 库根目录下的 Wallpaper Engine 资产目录。
fn assets_in_library(lib: &Path) -> Option<PathBuf> {
    for rel in [
        "steamapps/common/wallpaper_engine/assets",
        "common/wallpaper_engine/assets",
    ] {
        let p = lib.join(rel);
        if is_we_assets_dir(&p) {
            return Some(p);
        }
    }
    // 少数安装目录名大小写不同；逐项扫描 common/（通常只有几十个目录）。
    let common = lib.join("steamapps/common");
    if let Ok(entries) = std::fs::read_dir(&common) {
        for entry in entries.flatten() {
            if entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(WE_COMMON_DIR)
            {
                let p = entry.path().join("assets");
                if is_we_assets_dir(&p) {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn is_we_assets_dir(p: &Path) -> bool {
    p.is_dir() && p.join("shaders").is_dir()
}

/// 从 Valve KeyValues 格式的 libraryfolders.vdf 中提取库路径。
/// 兼容：
/// - 新版：`"path"    "/home/user/SteamLibrary"`
/// - 旧版：`"1"       "/home/user/SteamLibrary"`
pub fn parse_library_folders(text: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        let Some(rest) = line.strip_prefix('"') else {
            continue;
        };
        let Some((key, after_key)) = take_vdf_quoted(rest) else {
            continue;
        };
        let is_path_key = key.eq_ignore_ascii_case("path");
        let is_legacy_numeric = !key.is_empty() && key.chars().all(|c| c.is_ascii_digit());
        if !is_path_key && !is_legacy_numeric {
            continue;
        }
        let after_key = after_key.trim_start();
        let Some(rest) = after_key.strip_prefix('"') else {
            continue;
        };
        let Some((val, _)) = take_vdf_quoted(rest) else {
            continue;
        };
        if val.is_empty() {
            continue;
        }
        let p = PathBuf::from(val);
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// 读取一个 VDF 引号字符串（输入从开引号之后开始），返回内容与剩余文本。
fn take_vdf_quoted(s: &str) -> Option<(String, String)> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some((out, chars.as_str().to_string())),
            '\\' => match chars.next() {
                Some('\\') => out.push('\\'),
                Some('"') => out.push('"'),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => break,
            },
            other => out.push(other),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/test-tmp")
            .join(format!(
                "assets-resolve-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn make_assets(dir: &Path) -> PathBuf {
        let assets = dir.join("assets");
        std::fs::create_dir_all(assets.join("shaders")).unwrap();
        std::fs::write(assets.join("shaders/genericimage2.vert"), "// mock").unwrap();
        assets
    }

    fn make_steam_we(root: &Path, folder: &str) -> PathBuf {
        let dir = root.join("steamapps/common").join(folder);
        make_assets(&dir)
    }

    #[test]
    fn explicit_dir_wins_over_steam() {
        let root = tmp("explicit");
        let home = root.join("home");
        let steam = home.join(".local/share/Steam");
        let _ = make_steam_we(&steam, "wallpaper_engine");
        let explicit = root.join("override");
        std::fs::create_dir_all(&explicit).unwrap();
        let got = resolve_external_assets(Some(&explicit), Some(&home), None);
        assert_eq!(got, explicit);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn stale_explicit_falls_back_to_steam_install() {
        let root = tmp("stale");
        let home = root.join("home");
        let steam = home.join(".local/share/Steam");
        let want = make_steam_we(&steam, "wallpaper_engine");
        let got = resolve_external_assets(
            Some(&root.join("does-not-exist")),
            Some(&home),
            None,
        );
        assert_eq!(got, want);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn detects_extra_steam_library_from_vdf() {
        let root = tmp("vdf");
        let home = root.join("home");
        let steam = home.join(".local/share/Steam");
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        let extra = root.join("Games/SteamLibrary");
        let want = make_steam_we(&extra, "wallpaper_engine");
        let vdf = format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
            steam.display()
        );
        std::fs::write(steam.join("steamapps/libraryfolders.vdf"), &vdf).unwrap();
        let vdf2 = format!(
            "\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
            extra.display()
        );
        std::fs::create_dir_all(steam.join("config")).unwrap();
        std::fs::write(steam.join("config/libraryfolders.vdf"), &vdf2).unwrap();
        assert_eq!(find_steam_wallpaper_engine_assets(&home, None), Some(want));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn detects_flatpak_and_snap_steam() {
        let root = tmp("flatpak");
        let home = root.join("home");
        let flatpak = home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
        let want = make_steam_we(&flatpak, "wallpaper_engine");
        assert_eq!(find_steam_wallpaper_engine_assets(&home, None), Some(want));
        let _ = std::fs::remove_dir_all(root);

        let root = tmp("snap");
        let home = root.join("home");
        let snap = home.join("snap/steam/common/.local/share/Steam");
        let want = make_steam_we(&snap, "wallpaper_engine");
        assert_eq!(find_steam_wallpaper_engine_assets(&home, None), Some(want));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn parses_legacy_and_escaped_vdf_paths() {
        let text = "\"libraryfolders\"\n{\n\t\"1\"\t\t\"/games/My Library\"\n\t\"path\"\t\t\"/mnt/escape\\\\dir\"\n}\n";
        let got = parse_library_folders(text);
        assert_eq!(
            got,
            vec![PathBuf::from("/games/My Library"), PathBuf::from("/mnt/escape\\dir")]
        );
    }

    #[test]
    fn missing_everything_returns_sentinel() {
        let root = tmp("missing");
        let home = root.join("home");
        std::fs::create_dir_all(&home).unwrap();
        let got = resolve_external_assets(None, Some(&home), None);
        assert_eq!(got, PathBuf::from(MISSING_ASSETS_PATH));
        let _ = std::fs::remove_dir_all(root);
    }
}
