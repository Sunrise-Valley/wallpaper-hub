// SPDX-License-Identifier: MIT
//!
//! Steam installation discovery, `libraryfolders.vdf` parsing and optional
//! Wallpaper Engine built-in assets lookup.
//!
//! **No Wallpaper Engine official assets are bundled in this repository.** This
//! module locates an optional user-installed `steamapps/common/wallpaper_engine/assets`
//! directory; the renderer falls back to its own clean-room assets when none is found.
//!
//! Lookup order for assets:
//! 1. explicit `WE_ASSETS_DIR` (if it exists and is a directory);
//! 2. native / Flatpak / Snap Steam roots;
//! 3. extra library paths listed in `libraryfolders.vdf` (`steamapps/` or `config/`).

use std::path::{Path, PathBuf};

/// Wallpaper Engine's Steam appid — used to build the Workshop content path.
pub const WE_APPID: u32 = 431960;
/// Sentinel path returned when no usable assets directory exists.
pub const MISSING_ASSETS_PATH: &str = "/nonexistent/wallpaper-hub-assets";
const WE_COMMON_DIR: &str = "wallpaper_engine";

/// Candidate Steam root directories under a user's home (native, Flatpak, Snap).
pub fn steam_roots(home: &Path, xdg_data_home: Option<&Path>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut add = |p: PathBuf| {
        if !roots.contains(&p) {
            roots.push(p);
        }
    };
    if let Some(xdg) = xdg_data_home {
        add(xdg.join("Steam"));
    }
    // Standard Linux Steam and symlinks.
    add(home.join(".local/share/Steam"));
    add(home.join(".steam/steam"));
    add(home.join(".steam/root"));
    add(home.join("Steam"));
    // Flatpak Steam (historical and current data locations).
    add(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
    add(home.join(".var/app/com.valvesoftware.Steam/data/Steam"));
    // Snap Steam.
    add(home.join("snap/steam/common/.local/share/Steam"));
    roots
}

fn workshop_subdir() -> PathBuf {
    Path::new("steamapps/workshop/content").join(WE_APPID.to_string())
}

fn push_unique(out: &mut Vec<PathBuf>, p: PathBuf) {
    if !p.as_os_str().is_empty() && !out.contains(&p) {
        out.push(p);
    }
}

/// Existing Steam Workshop content directories for Wallpaper Engine (app 431960),
/// including extra library folders listed in `libraryfolders.vdf`.
pub fn workshop_roots() -> Vec<PathBuf> {
    let home = crate::paths::home();
    let xdg = crate::paths::xdg_data_home();
    let sub = workshop_subdir();
    let mut out = Vec::new();
    for root in steam_roots(&home, Some(&xdg)) {
        for vdf in [
            root.join("steamapps/libraryfolders.vdf"),
            root.join("config/libraryfolders.vdf"),
        ] {
            if let Ok(text) = std::fs::read_to_string(&vdf) {
                for lib in parse_library_folders(&text) {
                    push_unique(&mut out, lib.join(&sub));
                }
            }
        }
        push_unique(&mut out, root.join(&sub));
    }
    out.retain(|p| p.is_dir());
    out
}

/// Return a usable Wallpaper Engine assets directory.
/// Explicit override wins if it exists; otherwise scan Steam; otherwise sentinel.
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

/// Scan Steam roots (native/Flatpak/Snap) and `libraryfolders.vdf` extra libraries
/// for Wallpaper Engine's `assets` directory.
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
        // Steam stores libraryfolders.vdf under config/ in newer versions and
        // steamapps/ in older ones.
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

/// Wallpaper Engine assets directory inside one Steam library root.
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
    // A few installs differ in case; scan common/ (usually only dozens of dirs).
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

/// Extract Steam library paths from a Valve KeyValues `libraryfolders.vdf`.
/// Supports the modern `"path" "/path"` form and the legacy numeric-key form,
/// including quoted-string escapes.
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
        push_unique(&mut out, p);
    }
    out
}

/// Read one VDF quoted string (input starts after the opening quote); returns the
/// decoded value and the remaining text.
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
        let p = std::env::temp_dir().join(format!(
            "we-core-steam-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&p);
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
        let got = resolve_external_assets(Some(&root.join("does-not-exist")), Some(&home), None);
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
