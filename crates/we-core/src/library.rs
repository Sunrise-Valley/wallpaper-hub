// SPDX-License-Identifier: LicenseRef-MIT-NC
//
//! Local wallpaper library roots shared by the Hub and the kernel.
//!
//! Wallpapers are plain directories (`project.json` + `scene.pkg`) under one or
//! more roots. Steam is an optional additional scan source only:
//! `…/steamapps/workshop/content/431960`.
//!
//! User roots are resolved in this order:
//! 1. `WPHUB_LIBRARY_DIRS` (colon-separated, supports `~`)
//! 2. legacy `WE_WORKSHOP_DIR` (single root)
//! 3. configured roots (Hub cosmic-config)
//! 4. state file `$XDG_DATA_HOME/wallpaper-hub/library_dirs`
//! 5. defaults: `<Pictures>/Wallpapers` + optional legacy `~/Templates`

use std::path::{Path, PathBuf};

/// Environment variable for custom library roots (colon-separated).
pub const ENV_DIRS: &str = "WPHUB_LIBRARY_DIRS";
/// Wallpaper Engine Steam appid (used for the Workshop content path).
pub const WE_APPID: u32 = crate::steam::WE_APPID;

fn home() -> PathBuf {
    crate::paths::home()
}

/// `~/x` -> `$HOME/x`; other paths are returned unchanged.
pub fn expand(raw: &str) -> PathBuf {
    let s = raw.trim();
    if s == "~" {
        home()
    } else if let Some(rest) = s.strip_prefix("~/") {
        home().join(rest)
    } else {
        PathBuf::from(s)
    }
}

/// Default user roots: `<Pictures>/Wallpapers`; an existing `~/Templates` is kept
/// as a secondary root.
pub fn default_roots() -> Vec<PathBuf> {
    let mut v = vec![crate::paths::default_wallpaper_root()];
    let legacy = crate::paths::legacy_wallpaper_root();
    if legacy.is_dir() && !v.contains(&legacy) {
        v.push(legacy);
    }
    v
}

/// When the old state file starts with `~/Templates` (the legacy default), put
/// the new default in front of it.
fn promote_legacy_state(state: Vec<PathBuf>) -> Vec<PathBuf> {
    let primary = crate::paths::default_wallpaper_root();
    let legacy = crate::paths::legacy_wallpaper_root();
    if state.first() == Some(&legacy) && !state.contains(&primary) {
        let mut v = Vec::with_capacity(state.len() + 1);
        v.push(primary);
        v.extend(state);
        return dedupe(v);
    }
    state
}

pub fn dedupe(v: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::with_capacity(v.len());
    for p in v {
        if !p.as_os_str().is_empty() && !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Existing Steam Workshop content directories for Wallpaper Engine.
pub fn steam_roots() -> Vec<PathBuf> {
    crate::steam::workshop_roots()
}

/// Split a text list into directories (colon/newline/comma separators; `#` comments).
pub fn parse_list(s: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for part in s.split([':', '\n', ',']) {
        let p = part.trim();
        if p.is_empty() || p.starts_with('#') {
            continue;
        }
        out.push(expand(p));
    }
    dedupe(out)
}

/// State file: Hub writes it, kernel reads it to find effective roots.
pub fn state_file() -> PathBuf {
    crate::paths::data_dir().join("library_dirs")
}

pub fn read_state_from(path: &Path) -> Vec<PathBuf> {
    match std::fs::read_to_string(path) {
        Ok(s) => parse_list(&s),
        Err(_) => Vec::new(),
    }
}

pub fn read_state() -> Vec<PathBuf> {
    read_state_from(&state_file())
}

pub fn write_state_to(path: &Path, dirs: &[PathBuf]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut s = String::from(
        "# wallpaper-hub 本地壁纸根目录（一行一个）。由内核控制面维护，界面通过 library API 下发。\n\
         # 环境变量 WPHUB_LIBRARY_DIRS 会整体覆盖本文件。\n",
    );
    for d in dirs {
        s.push_str(&d.to_string_lossy());
        s.push('\n');
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "state".to_string());
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = parent.join(format!(".{name}.tmp.{}.{nanos}", std::process::id()));
    if let Err(e) = std::fs::write(&tmp, s).and_then(|_| std::fs::rename(&tmp, path)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// Write effective roots (including optional Steam roots) to the state file.
pub fn write_state(dirs: &[PathBuf]) -> std::io::Result<()> {
    write_state_to(&state_file(), dirs)
}

/// State-file roots -> actual user roots.
fn state_roots(state: Vec<PathBuf>) -> Vec<PathBuf> {
    if state.is_empty() {
        return default_roots();
    }
    if !state.iter().any(|p| p.is_dir()) {
        let mut v = default_roots();
        v.extend(state);
        return dedupe(v);
    }
    promote_legacy_state(state)
}

/// User roots (excluding optional Steam sources).
pub fn user_roots(configured: &[String]) -> Vec<PathBuf> {
    if let Ok(v) = std::env::var(ENV_DIRS) {
        let dirs = parse_list(&v);
        if !dirs.is_empty() {
            return dirs;
        }
    }
    // Legacy single-root override kept for compatibility.
    if let Ok(p) = std::env::var("WE_WORKSHOP_DIR") {
        if !p.trim().is_empty() {
            return vec![expand(&p)];
        }
    }
    let cfg: Vec<PathBuf> = configured
        .iter()
        .map(|s| expand(s))
        .filter(|p| !p.as_os_str().is_empty())
        .collect();
    if !cfg.is_empty() {
        return dedupe(cfg);
    }
    // Only fall back to the state file when config is empty, so hand-editing
    // library_dirs still works (the Hub writes it back on refresh).
    let state = read_state();
    if !state.is_empty() {
        return state_roots(state);
    }
    default_roots()
}

/// Create the default wallpaper library on a fresh install (unless env/config overrides it).
pub fn ensure_default_root(configured: &[String]) -> Option<PathBuf> {
    if std::env::var(ENV_DIRS)
        .ok()
        .is_some_and(|v| !parse_list(&v).is_empty())
    {
        return None;
    }
    if std::env::var("WE_WORKSHOP_DIR")
        .ok()
        .is_some_and(|v| !v.trim().is_empty())
    {
        return None;
    }
    if !configured.is_empty() {
        return None;
    }
    let root = crate::paths::default_wallpaper_root();
    match std::fs::create_dir_all(&root) {
        Ok(()) => Some(root),
        Err(e) => {
            eprintln!("[library] 建不了默认壁纸库 {}：{e}", root.display());
            None
        }
    }
}

/// All scan roots: user roots first, then optional Steam Workshop roots.
pub fn roots(configured: &[String]) -> Vec<PathBuf> {
    let mut v = user_roots(configured);
    v.extend(steam_roots());
    dedupe(v)
}

/// Find a wallpaper directory by id (directory name) in the given roots.
pub fn resolve_id_in(roots: &[PathBuf], id: &str) -> Option<PathBuf> {
    let id = id.trim().trim_matches('/');
    // The id must be a single path component; never allow traversal.
    if id.is_empty() || id.contains('/') || id == ".." || id == "." {
        return None;
    }
    roots.iter().map(|r| r.join(id)).find(|d| d.is_dir())
}

/// Find a wallpaper directory by id using the default roots.
pub fn resolve_id(id: &str) -> Option<PathBuf> {
    resolve_id_in(&roots(&[]), id)
}

/// Resolve a control-plane path against an explicit root list: existing paths stay
/// unchanged; missing paths are treated as a wallpaper id and looked up in `roots`.
pub fn resolve_source_in(roots: &[PathBuf], raw: &str) -> Option<PathBuf> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let p = PathBuf::from(s);
    if p.exists() {
        return Some(p);
    }
    let id = Path::new(s.trim_end_matches('/'))
        .file_name()?
        .to_string_lossy()
        .to_string();
    resolve_id_in(roots, &id)
}

/// Resolve a control-plane path using the default roots (env/state/default).
pub fn resolve_source(raw: &str) -> Option<PathBuf> {
    resolve_source_in(&roots(&[]), raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Serialize tests that mutate process-wide library env vars.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "we-core-lib-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn default_root_is_pictures_wallpapers_with_legacy_secondary() {
        let d = default_roots();
        assert_eq!(d[0], crate::paths::default_wallpaper_root());
        assert!(d[0].ends_with(crate::paths::WALLPAPERS_DIR_NAME));
        let legacy = crate::paths::legacy_wallpaper_root();
        if legacy.is_dir() {
            assert!(d.contains(&legacy), "旧 ~/Templates 存在时应作为次级根");
        }
    }

    #[test]
    fn legacy_state_promotes_new_primary_in_front() {
        let legacy = crate::paths::legacy_wallpaper_root();
        let primary = crate::paths::default_wallpaper_root();
        let promoted = promote_legacy_state(vec![legacy.clone(), PathBuf::from("/opt/walls")]);
        assert_eq!(promoted[0], primary);
        assert!(promoted.contains(&legacy));
        assert!(promoted.contains(&PathBuf::from("/opt/walls")));
        let custom = vec![PathBuf::from("/data/walls")];
        assert_eq!(promote_legacy_state(custom.clone()), custom);
    }

    #[test]
    fn stale_state_falls_back_to_defaults_but_keeps_old_entry() {
        let stale = PathBuf::from("/definitely/not/a/real/wallpaper/root");
        let roots = state_roots(vec![stale.clone()]);
        assert_eq!(roots[0], crate::paths::default_wallpaper_root());
        assert!(roots.contains(&stale));
    }

    #[test]
    fn expand_handles_tilde_and_absolute() {
        let h = home();
        assert_eq!(expand("~/Templates"), h.join("Templates"));
        assert_eq!(expand("~"), h);
        assert_eq!(expand("/opt/walls"), PathBuf::from("/opt/walls"));
        assert_eq!(expand("  /opt/walls  "), PathBuf::from("/opt/walls"));
        assert_eq!(expand(""), PathBuf::new());
    }

    #[test]
    fn parse_list_splits_and_skips_noise() {
        let v = parse_list("# 注释\n/opt/a:/opt/b\n/opt/c,,\n");
        assert_eq!(
            v,
            vec![
                PathBuf::from("/opt/a"),
                PathBuf::from("/opt/b"),
                PathBuf::from("/opt/c")
            ]
        );
        assert_eq!(parse_list("   "), Vec::<PathBuf>::new());
        assert_eq!(parse_list("/opt/a:/opt/a"), vec![PathBuf::from("/opt/a")]);
    }

    #[test]
    fn state_file_roundtrip() {
        let root = tmpdir("state");
        let f = root.join("library_dirs");
        let dirs = vec![root.join("Templates"), PathBuf::from("/opt/walls")];
        write_state_to(&f, &dirs).unwrap();
        assert_eq!(read_state_from(&f), dirs);
        assert_eq!(read_state_from(&root.join("nope")), Vec::<PathBuf>::new());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn resolve_id_finds_any_root_and_rejects_escapes() {
        let a = tmpdir("resolve-a");
        let b = tmpdir("resolve-b");
        std::fs::create_dir_all(a.join("111")).unwrap();
        std::fs::create_dir_all(b.join("222")).unwrap();
        let roots = vec![a.clone(), b.clone()];
        assert_eq!(resolve_id_in(&roots, "111"), Some(a.join("111")));
        assert_eq!(resolve_id_in(&roots, "222"), Some(b.join("222")));
        assert_eq!(resolve_id_in(&roots, "333"), None);
        assert_eq!(resolve_id_in(&roots, "/111"), Some(a.join("111")));
        assert_eq!(resolve_id_in(&roots, "../etc"), None);
        assert_eq!(resolve_id_in(&roots, ""), None);
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn resolve_source_keeps_existing_paths_and_rescues_stale_ones() {
        let _env_guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = tmpdir("src");
        let d = root.join("3704273480");
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(resolve_source(&d.to_string_lossy()), Some(d.clone()));
        std::env::set_var(ENV_DIRS, root.to_string_lossy().to_string());
        let stale = "/home/user/.local/share/Steam/steamapps/workshop/content/431960/3704273480";
        assert_eq!(resolve_source(stale), Some(d.clone()));
        assert_eq!(resolve_source("3704273480"), Some(d.clone()));
        assert_eq!(resolve_source("9999999999"), None);
        assert_eq!(resolve_source(""), None);
        assert_eq!(resolve_source("   "), None);
        std::env::remove_var(ENV_DIRS);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn steam_roots_only_existing_dirs() {
        for p in steam_roots() {
            assert!(p.is_dir());
        }
    }

    #[test]
    fn parse_list_splits_colon_and_newline() {
        assert_eq!(
            parse_list("~/a:/opt/b\n# c\n/opt/d"),
            vec![home().join("a"), PathBuf::from("/opt/b"), PathBuf::from("/opt/d")]
        );
    }

    #[test]
    fn roots_put_user_dirs_first() {
        let _env_guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = vec!["/opt/walls".to_string()];
        let r = roots(&cfg);
        assert_eq!(r[0], PathBuf::from("/opt/walls"), "用户目录优先");
        assert!(r.len() == 1 || r[1..].iter().all(|p| p.is_dir()));
    }

    /// 本机诊断（默认忽略）：打印当前生效的库根，人工确认升级迁移结果。
    #[test]
    #[ignore = "manual: prints effective library roots on this machine"]
    fn manual_print_effective_roots() {
        let roots = roots(&[]);
        eprintln!("effective roots: {roots:#?}");
        assert!(!roots.is_empty());
    }
}
