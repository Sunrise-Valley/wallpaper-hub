// SPDX-License-Identifier: LicenseRef-MIT-NC
//!
//! Steam installation discovery and `libraryfolders.vdf` parsing.
//!
//! Used to locate the user's own Steam Workshop content directories for local
//! wallpaper browsing. Wallpaper Hub does not look up or read Wallpaper Engine
//! built-in assets from Steam: the renderer uses only resources inside
//! `scene.pkg` and its bundled compatibility assets.

use std::path::{Path, PathBuf};

/// Wallpaper Engine's Steam appid — used to build the Workshop content path.
pub const WE_APPID: u32 = 431960;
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

    #[test]
    fn parses_legacy_and_escaped_vdf_paths() {
        let text = "\"libraryfolders\"\n{\n\t\"1\"\t\t\"/games/My Library\"\n\t\"path\"\t\t\"/mnt/escape\\\\dir\"\n}\n";
        let got = parse_library_folders(text);
        assert_eq!(
            got,
            vec![PathBuf::from("/games/My Library"), PathBuf::from("/mnt/escape\\dir")]
        );
    }
}
