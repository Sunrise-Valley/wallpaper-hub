// SPDX-License-Identifier: LicenseRef-MIT-NC
//
//! Kernel-owned runtime scene property snapshot.
//!
//! Runtime `set-prop` overrides used to be restored by reading the Hub's
//! `prop_overrides.json` archive directly. That coupled the kernel to a UI file
//! format and meant the UI was effectively writing kernel state. The kernel now
//! owns `kernel_scene_props.json`:
//!
//! * every successful `set-prop` on a scene records the resulting full override
//!   table for that scene id (values normalized to strings);
//! * a scene apply / kernel start restores only from the kernel file;
//! * the legacy UI `prop_overrides.json` is read **once** to migrate when the
//!   kernel file does not exist yet; after migration it is never read again.
//!
//! Updates are serialized across per-output workers with an advisory `flock`
//! and committed with temp-file + rename so concurrent screens cannot corrupt
//! the snapshot.

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use crate::app_state::{self, Jval};

/// Kernel-owned runtime properties file (inside the wallpaper-hub data dir).
pub const FILE_NAME: &str = "kernel_scene_props.json";
const MAX_ARCHIVE_BYTES: u64 = 4 * 1024 * 1024;

type SceneMap = BTreeMap<String, BTreeMap<String, String>>;

pub fn data_dir() -> PathBuf {
    crate::paths::data_dir()
}

pub fn path_in(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

fn legacy_path_in(dir: &Path) -> PathBuf {
    app_state::props_path_in(dir)
}

struct StateLock {
    file: std::fs::File,
}

impl StateLock {
    fn acquire(dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("建不了 {}：{e}", dir.display()))?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .open(dir.join(format!(".{FILE_NAME}.lock")))
            .map_err(|e| format!("打不开属性状态锁：{e}"))?;
        let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) };
        if rc != 0 {
            return Err(format!(
                "锁定属性状态失败：{}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(Self { file })
    }
}

impl Drop for StateLock {
    fn drop(&mut self) {
        unsafe {
            libc::flock(self.file.as_raw_fd(), libc::LOCK_UN);
        }
    }
}

enum FileState {
    Missing,
    Broken(String),
    Ok(SceneMap),
}

fn read_map_file(path: &Path) -> FileState {
    let md = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return FileState::Missing,
        Err(e) => return FileState::Broken(format!("读不了：{e}")),
    };
    if !md.is_file() {
        return FileState::Broken("不是普通文件".into());
    }
    if md.len() > MAX_ARCHIVE_BYTES {
        return FileState::Broken(format!("超过 {} 字节上限", MAX_ARCHIVE_BYTES));
    }
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return FileState::Broken(format!("读不了：{e}")),
    };
    match parse_scene_map(&text) {
        Some(m) => FileState::Ok(m),
        None => FileState::Broken("JSON 格式不符合场景→属性表".into()),
    }
}

fn parse_scene_map(text: &str) -> Option<SceneMap> {
    let root = app_state::parse_json(text)?;
    let Jval::Obj(scenes) = root else {
        return None;
    };
    let mut out = SceneMap::new();
    for (scene, val) in scenes {
        let Jval::Obj(props) = val else {
            // Legacy semantics: a non-object scene entry means "no overrides".
            out.insert(scene, BTreeMap::new());
            continue;
        };
        let mut m = BTreeMap::new();
        for (k, v) in props {
            m.insert(k, app_state::value_str(&v));
        }
        out.insert(scene, m);
    }
    Some(out)
}

fn scene_props(map: &SceneMap, scene: &str) -> Vec<(String, String)> {
    map.get(scene)
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

/// Full JSON string escaping for the on-disk snapshot (control chars included).
fn json_escape_full(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn serialize_map(map: &SceneMap) -> String {
    let mut out = String::from("{\n");
    for (si, (scene, props)) in map.iter().enumerate() {
        if si > 0 {
            out.push_str(",\n");
        }
        out.push_str("  \"");
        out.push_str(&json_escape_full(scene));
        out.push_str("\": {");
        for (pi, (k, v)) in props.iter().enumerate() {
            if pi > 0 {
                out.push_str(", ");
            }
            out.push('"');
            out.push_str(&json_escape_full(k));
            out.push_str("\": \"");
            out.push_str(&json_escape_full(v));
            out.push('"');
        }
        out.push('}');
    }
    out.push_str("\n}\n");
    out
}

fn write_map_atomic(dir: &Path, map: &SceneMap) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("建不了 {}：{e}", dir.display()))?;
    let target = path_in(dir);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = dir.join(format!(".{FILE_NAME}.tmp.{}.{nanos}", std::process::id()));
    let body = serialize_map(map);
    let res = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        use std::io::Write;
        f.write_all(body.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, &target)
    })();
    if let Err(e) = res {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("写不了 {}：{e}", target.display()));
    }
    Ok(())
}

/// Load the kernel-owned property overrides for one scene.
///
/// * `Ok(props)` — archive usable; `props` is empty when the scene has no overrides;
/// * `Err(reason)` — archive missing or corrupt (caller leaves the live table alone).
///
/// If the kernel-owned file is missing, the legacy UI `prop_overrides.json` is
/// migrated into `kernel_scene_props.json` once under the file lock.
pub fn load_scene_props(dir: &Path, scene: &str) -> Result<Vec<(String, String)>, String> {
    if scene.trim().is_empty() {
        return Err("场景 id 为空".into());
    }
    let kernel_exists = path_in(dir).exists();
    if kernel_exists {
        return match read_map_file(&path_in(dir)) {
            FileState::Ok(m) => Ok(scene_props(&m, scene)),
            FileState::Missing => Ok(Vec::new()),
            FileState::Broken(why) => Err(format!("{FILE_NAME} 损坏（{why}）")),
        };
    }
    // Fast path: neither file exists — avoid creating the lock/data dir.
    if !legacy_path_in(dir).exists() {
        return Err(
            "无存档（kernel_scene_props.json 不存在，旧 prop_overrides.json 也不存在）".into(),
        );
    }
    let _lock = StateLock::acquire(dir)?;
    // Another worker may have migrated while we waited for the lock.
    match read_map_file(&path_in(dir)) {
        FileState::Ok(m) => return Ok(scene_props(&m, scene)),
        FileState::Broken(why) => return Err(format!("{FILE_NAME} 损坏（{why}）")),
        FileState::Missing => {}
    }
    let migrated = match read_map_file(&legacy_path_in(dir)) {
        FileState::Ok(m) => m,
        FileState::Missing => {
            return Err(
                "无存档（kernel_scene_props.json 不存在，旧 prop_overrides.json 也不存在）"
                    .into(),
            )
        }
        FileState::Broken(why) => return Err(format!("旧 prop_overrides.json 损坏（{why}）")),
    };
    let result = scene_props(&migrated, scene);
    if let Err(e) = write_map_atomic(dir, &migrated) {
        eprintln!("[状态] 旧 prop_overrides.json 迁移为 {FILE_NAME} 失败：{e}");
    } else {
        println!(
            "[状态] 已把旧 prop_overrides.json 迁移为内核状态 {FILE_NAME}（{} 个场景）",
            migrated.len()
        );
    }
    Ok(result)
}

/// Read the snapshot for API consumers: a missing archive yields an empty map
/// (not an error), while a corrupt file is still reported.
pub fn read_scene_props(dir: &Path, scene: &str) -> Result<Vec<(String, String)>, String> {
    if scene.trim().is_empty() {
        return Err("场景 id 为空".into());
    }
    if path_in(dir).exists() || legacy_path_in(dir).exists() {
        load_scene_props(dir, scene)
    } else {
        Ok(Vec::new())
    }
}

/// Render a `{ "name": "value" }` JSON object for control-plane replies.
pub fn props_object_json(props: &[(String, String)]) -> String {
    let entries: Vec<String> = props
        .iter()
        .map(|(k, v)| format!("\"{}\":\"{}\"", json_escape_full(k), json_escape_full(v)))
        .collect();
    format!("{{{}}}", entries.join(","))
}

/// Record the full override table of one scene into the kernel-owned snapshot.
/// Empty `props` records "this scene has no overrides" (used after `clear=true`).
pub fn record_scene_props(dir: &Path, scene: &str, props: &[(String, String)]) -> Result<(), String> {
    if scene.trim().is_empty() {
        return Err("场景 id 为空".into());
    }
    let _lock = StateLock::acquire(dir)?;
    let mut map = match read_map_file(&path_in(dir)) {
        FileState::Ok(m) => m,
        FileState::Broken(why) => {
            return Err(format!("{FILE_NAME} 损坏（{why}），拒绝覆盖"));
        }
        FileState::Missing => match read_map_file(&legacy_path_in(dir)) {
            FileState::Ok(m) => m,
            FileState::Missing => SceneMap::new(),
            FileState::Broken(why) => {
                return Err(format!("旧 prop_overrides.json 损坏（{why}），拒绝覆盖"));
            }
        },
    };
    let mut entry = BTreeMap::new();
    for (k, v) in props {
        entry.insert(k.clone(), v.clone());
    }
    map.insert(scene.to_string(), entry);
    write_map_atomic(dir, &map)
}

/// Convenience wrapper: derive the scene id from its directory path and record.
pub fn record_scene_props_for_path(
    dir: &Path,
    scene_path: &str,
    props: &[(String, String)],
) -> Result<(), String> {
    let id = app_state::scene_id_from_path(scene_path)
        .ok_or_else(|| format!("场景 id 推不出来（path={scene_path}）"))?;
    record_scene_props(dir, &id, props)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-tmp/runtime-props");
        let d = base.join(format!(
            "{tag}-{}-{}",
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
    fn legacy_typed_overrides_migrate_to_kernel_string_snapshot() {
        let d = tmpdir("migrate");
        std::fs::write(
            legacy_path_in(&d),
            r#"{
  "111": {"b": false, "n": 1.0, "s": "1 0 1"},
  "222": {"other": true}
}"#,
        )
        .unwrap();
        let got = load_scene_props(&d, "111").unwrap();
        assert_eq!(
            got,
            vec![
                ("b".to_string(), "false".to_string()),
                ("n".to_string(), "1.0".to_string()),
                ("s".to_string(), "1 0 1".to_string())
            ]
        );
        assert!(path_in(&d).exists(), "迁移后必须写入内核自有状态文件");
        // Missing scene in an existing archive means empty overrides, not an error.
        assert_eq!(load_scene_props(&d, "333").unwrap(), Vec::new());
        // Legacy file is no longer consulted once the kernel file exists.
        std::fs::write(legacy_path_in(&d), r#"{"111":{"changed":true}}"#).unwrap();
        assert_eq!(load_scene_props(&d, "111").unwrap(), got);
        assert_eq!(load_scene_props(&d, "222").unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn record_updates_one_scene_and_preserves_others() {
        let d = tmpdir("record");
        record_scene_props(
            &d,
            "111",
            &[("a".into(), "1".into()), ("b".into(), "x \"y\"".into())],
        )
        .unwrap();
        record_scene_props(&d, "222", &[("z".into(), "true".into())]).unwrap();
        assert_eq!(
            load_scene_props(&d, "111").unwrap(),
            vec![
                ("a".to_string(), "1".to_string()),
                ("b".to_string(), "x \"y\"".to_string())
            ]
        );
        record_scene_props(&d, "111", &[]).unwrap();
        assert_eq!(load_scene_props(&d, "111").unwrap(), Vec::new());
        assert_eq!(load_scene_props(&d, "222").unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn corrupt_kernel_snapshot_is_reported_and_never_overwritten() {
        let d = tmpdir("corrupt");
        std::fs::write(path_in(&d), "{ broken").unwrap();
        assert!(load_scene_props(&d, "111").is_err());
        assert!(record_scene_props(&d, "111", &[("a".into(), "1".into())]).is_err());
        assert_eq!(std::fs::read_to_string(path_in(&d)).unwrap(), "{ broken");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn missing_archives_report_unavailable_without_creating_files() {
        let d = tmpdir("missing");
        assert!(load_scene_props(&d, "111").is_err());
        assert!(!path_in(&d).exists());
        assert!(!legacy_path_in(&d).exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn control_characters_and_quotes_roundtrip_as_valid_json() {
        let d = tmpdir("escapes");
        let val = "line1\nline2\t\"q\"\\end\u{1}";
        record_scene_props(&d, "111", &[("text".into(), val.into())]).unwrap();
        let raw = std::fs::read_to_string(path_in(&d)).unwrap();
        assert!(raw.contains("\\n") && raw.contains("\\u0001"));
        assert_eq!(
            load_scene_props(&d, "111").unwrap(),
            vec![("text".to_string(), val.to_string())]
        );
        let obj = props_object_json(&[("a".into(), "1".into()), ("b".into(), "x\"y\n".into())]);
        assert_eq!(obj, r#"{"a":"1","b":"x\"y\n"}"#);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn record_for_path_uses_directory_name_as_scene_id() {
        let d = tmpdir("path");
        let scene_dir = d.join("7704273480");
        std::fs::create_dir_all(&scene_dir).unwrap();
        record_scene_props_for_path(
            &d,
            &scene_dir.to_string_lossy(),
            &[("k".into(), "v".into())],
        )
        .unwrap();
        assert_eq!(
            load_scene_props(&d, "7704273480").unwrap(),
            vec![("k".to_string(), "v".to_string())]
        );
        let _ = std::fs::remove_dir_all(d);
    }
}
