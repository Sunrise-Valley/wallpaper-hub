// SPDX-License-Identifier: LicenseRef-MIT-NC
//
//! **跨工坊依赖扫描**：只找出「本包里真的没有」的引用。
//!
//! WE 的场景包通常会把引用到的其它工坊作品素材复制进本包，只保留
//! `workshop/<id>/...` 这种虚拟路径（本机 25 条 scene 全部如此）。所以不能看到
//! 字符串就认为缺依赖：必须先确认包内（或解包目录里）有没有对应文件。
//! 只有确实缺失的引用才值得把被引用的作品一起下载。
//!
//! 本模块只读 `scene.pkg` / `scene.json`，不渲染、不执行任何内容。

use std::collections::HashSet;
use std::path::Path;

/// 一次扫描最多返回多少个依赖：防止损坏/恶意的包把界面塞满。
pub const MAX_DEPS: usize = 8;
/// 单条文本条目的扫描上限（scene.json / effect.json 正常远小于此）。
const TEXT_ENTRY_MAX: u32 = 16 * 1024 * 1024;
/// 所有文本条目加起来的上限，避免一个包塞满超大 JSON 拖死下载线程。
const TEXT_TOTAL_MAX: usize = 64 * 1024 * 1024;
/// 单条引用路径的长度上限（防脏数据把扫描拖慢）。
const REF_MAX: usize = 1024;

/// 一个跨工坊引用：`[prefix/]workshop/<id>/<sub>`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ref<'a> {
    /// `effects/` / `particles/` / `models/` / `materials/` / `shaders/`，或 None（裸贴图名）。
    prefix: Option<&'a str>,
    id: &'a str,
    sub: &'a str,
}

/// 扫描一个**已经下载并导入**的壁纸目录，返回确实缺文件的跨工坊作品 id
/// （去重、按出现顺序，最多 [`MAX_DEPS`] 个）。
///
/// 返回空表是常态：绝大多数工坊场景是自包含的。
pub fn missing_workshop_deps(dir: &Path, self_id: &str) -> Vec<String> {
    let Some((names, texts)) = read_scene_texts(dir) else {
        if dir.join("scene.pkg").is_file() {
            eprintln!(
                "[依赖] {} 的 scene.pkg 读不了或超过扫描上限，跳过依赖检查",
                dir.display()
            );
        }
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    let self_num = self_id.parse::<u64>().ok();
    let mut seen: HashSet<u64> = HashSet::new();
    for text in &texts {
        for r in scan_refs(text) {
            let Ok(num) = r.id.parse::<u64>() else {
                continue;
            };
            if Some(num) == self_num || !seen.insert(num) {
                continue;
            }
            if ref_embedded(dir, &names, &r) {
                continue;
            }
            out.push(r.id.to_string());
            if out.len() >= MAX_DEPS {
                return out;
            }
        }
    }
    out
}

fn valid_workshop_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 20
        && id.bytes().all(|b| b.is_ascii_digit())
        // 后续要按 u64 请求 Steam；超出范围的 id 不必尝试下载。
        && id.parse::<u64>().is_ok()
}

/// 引用的子路径必须是安全的相对路径（渲染器/下载器都按这个规则收口）。
fn safe_ref_sub(sub: &str) -> bool {
    if sub.is_empty() || sub.len() > REF_MAX || sub.starts_with('/') || sub.contains('\\') {
        return false;
    }
    sub.split('/')
        .all(|c| !c.is_empty() && c != "." && c != ".." && !c.contains('\0'))
}

/// 在文本里找 `[prefix/]workshop/<id>/<sub>`。
///
/// WE 把这些引用写在 JSON 字符串里，所以子路径读到下一个 `"` / 反斜杠 / 换行为止
/// （文件名可以含空格，不能按空白截断）。
fn scan_refs(text: &str) -> Vec<Ref<'_>> {
    const PREFIXES: [&str; 5] = ["effects/", "particles/", "models/", "materials/", "shaders/"];
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(rel) = text[from..].find("workshop/") {
        let at = from + rel;
        let before = &text[..at];
        let prefix = PREFIXES.into_iter().find(|p| before.ends_with(p));
        let rest = &text[at + "workshop/".len()..];
        let Some(slash) = rest.find('/') else {
            from = at + 9;
            continue;
        };
        let id = &rest[..slash];
        if !valid_workshop_id(id) {
            from = at + 9;
            continue;
        }
        let after = &rest[slash + 1..];
        let end = after
            .find(|c: char| c == '"' || c == '\\' || c == '\n' || c == '\r')
            .unwrap_or(after.len());
        let sub = after[..end].trim();
        if safe_ref_sub(sub) {
            out.push(Ref { prefix, id, sub });
        }
        from = at + 9;
    }
    out
}

/// 读 scene.pkg 的条目名和文本条目；没有包就退回解包目录的 `scene.json`。
///
/// **流式**：只读条目表，再按需 seek 读 `.json` / `.txt` 条目，不把整个包读进内存
/// （`scene.pkg` 可以很大，而依赖扫描只需要文本）。
fn read_scene_texts(dir: &Path) -> Option<(HashSet<String>, Vec<String>)> {
    let pkg_path = dir.join("scene.pkg");
    let md = std::fs::symlink_metadata(&pkg_path).ok();
    if md
        .as_ref()
        .is_some_and(|m| m.file_type().is_file())
    {
        let mut r = std::io::BufReader::new(std::fs::File::open(&pkg_path).ok()?);
        let pkg = we_scene::pkg::Pkg::parse_stream(&mut r).ok()?;
        let names: HashSet<String> = pkg
            .entries
            .iter()
            .map(|e| e.name.to_ascii_lowercase())
            .collect();
        let mut texts = Vec::new();
        let mut total = 0usize;
        for e in &pkg.entries {
            if !is_text_name(&e.name) || e.size > TEXT_ENTRY_MAX {
                continue;
            }
            if total + e.size as usize > TEXT_TOTAL_MAX {
                break;
            }
            let Ok(b) = pkg.read_entry_from(&mut r, e, TEXT_ENTRY_MAX as u64) else {
                continue;
            };
            total += b.len();
            texts.push(String::from_utf8_lossy(&b).into_owned());
        }
        return Some((names, texts));
    }
    // 解包目录：条目名无从谈起，`ref_embedded` 会直接查文件系统。
    let scene = dir.join("scene.json");
    let text = crate::io_limits::read_string_limited(&scene, TEXT_TOTAL_MAX as u64)?;
    Some((HashSet::new(), vec![text]))
}

fn is_text_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".json") || lower.ends_with(".txt")
}

/// 这个引用对应的文件在包内/目录里存在吗？
fn ref_embedded(dir: &Path, names: &HashSet<String>, r: &Ref<'_>) -> bool {
    let base = format!("workshop/{}/{}", r.id, r.sub);
    let mut candidates: Vec<String> = Vec::new();
    match r.prefix {
        // 显式类型路径：`effects/workshop/<id>/<sub>` 等，虚拟路径原样保留在包里。
        Some(p) => candidates.push(format!("{p}{base}")),
        // 裸名通常是贴图；但也可能是材质/模型/粒子/着色器，按渲染器的查找顺序都试一遍。
        None => {
            for p in ["materials/", "shaders/", "models/", "particles/", "effects/"] {
                candidates.push(format!("{p}{base}"));
                candidates.push(format!("{p}{base}.json"));
                candidates.push(format!("{p}{base}.tex"));
                candidates.push(format!("{p}{base}.vert"));
                candidates.push(format!("{p}{base}.frag"));
            }
            candidates.push(base);
        }
    }
    candidates.iter().any(|rel| {
        let lower = rel.to_ascii_lowercase();
        // 有 scene.pkg 时只认包内条目：包旁的散文件不在渲染器的解析路径里。
        names.contains(&lower) || (names.is_empty() && dir.join(rel).is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn tmpdir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "wphub-deps-{tag}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn build_pkg(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let magic = b"PKGV0002";
        let mut out = Vec::new();
        out.extend_from_slice(&(magic.len() as u32).to_le_bytes());
        out.extend_from_slice(magic);
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        let mut off = 0u32;
        for (name, data) in entries {
            out.extend_from_slice(&(name.len() as u32).to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&off.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            off += data.len() as u32;
        }
        for (_, data) in entries {
            out.extend_from_slice(data);
        }
        out
    }

    fn write_pkg(dir: &Path, entries: &[(&str, &[u8])]) {
        std::fs::write(dir.join("scene.pkg"), build_pkg(entries)).unwrap();
    }

    #[test]
    fn scan_refs_reads_json_paths_with_spaces() {
        let refs = scan_refs(
            r#"{"a":"workshop/123/particle/bird sprite sheet","b":"effects/workshop/456/fx/effect.json","c":"workshop/abc/x","d":"workshop/789/../x"}"#,
        );
        assert_eq!(
            refs,
            vec![
                Ref {
                    prefix: None,
                    id: "123",
                    sub: "particle/bird sprite sheet"
                },
                Ref {
                    prefix: Some("effects/"),
                    id: "456",
                    sub: "fx/effect.json"
                }
            ]
        );
    }

    #[test]
    fn embedded_assets_are_not_dependencies() {
        let d = tmpdir("embedded");
        write_pkg(
            &d,
            &[
                (
                    "scene.json",
                    br#"{"image":"models/workshop/111/cloud.json","particle":"particles/workshop/222/bird.json","effects":[{"file":"effects/workshop/333/fx/effect.json"}],"textures":["workshop/444/tex"]}"#,
                ),
                ("models/workshop/111/cloud.json", b"{}"),
                ("particles/workshop/222/bird.json", b"{}"),
                ("effects/workshop/333/fx/effect.json", b"{}"),
                ("materials/workshop/444/tex.tex", b"TEXV"),
            ],
        );
        assert!(missing_workshop_deps(&d, "999").is_empty());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn only_missing_refs_are_returned_deduped_and_capped() {
        let d = tmpdir("missing");
        let mut scene = String::from(r#"{"x":["workshop/111/a","workshop/111/a","workshop/222/b","workshop/333/c"]}"#);
        // 再塞 20 个不同的缺失引用，确认上限生效。
        for i in 0..20 {
            scene.push_str(&format!(r#","workshop/{i}/x""#));
        }
        write_pkg(
            &d,
            &[
                ("scene.json", scene.as_bytes()),
                ("materials/workshop/111/a.tex", b"TEXV"),
            ],
        );
        let got = missing_workshop_deps(&d, "999");
        assert_eq!(got.len(), MAX_DEPS);
        assert!(!got.contains(&"111".to_string()), "包内已有的贴图不算依赖");
        assert_eq!(got.first().map(String::as_str), Some("222"));
        assert_eq!(got[1], "333");
        // 自己去重
        let uniq: HashSet<_> = got.iter().collect();
        assert_eq!(uniq.len(), got.len());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn self_and_invalid_refs_are_ignored() {
        let d = tmpdir("self");
        write_pkg(
            &d,
            &[(
                "scene.json",
                br#"{"x":["workshop/999/a","workshop/0999/b","workshop/../x","workshop/abc/y","workshop/123//z","other/123/q"]}"#,
            )],
        );
        assert!(missing_workshop_deps(&d, "999").is_empty());
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn loose_scene_json_is_scanned_and_lookup_uses_filesystem() {
        let d = tmpdir("loose");
        std::fs::create_dir_all(d.join("materials/workshop/111")).unwrap();
        std::fs::write(d.join("materials/workshop/111/a.tex"), b"TEXV").unwrap();
        std::fs::write(
            d.join("scene.json"),
            br#"{"x":["workshop/111/a","workshop/222/b"]}"#,
        )
        .unwrap();
        assert_eq!(missing_workshop_deps(&d, "999"), vec!["222".to_string()]);
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn missing_or_corrupt_package_returns_empty() {
        let d = tmpdir("corrupt");
        assert!(missing_workshop_deps(&d, "1").is_empty());
        std::fs::write(d.join("scene.pkg"), b"not a pkg").unwrap();
        assert!(missing_workshop_deps(&d, "1").is_empty());
        std::fs::remove_dir_all(d).ok();
    }

    /// 本机库审计（默认忽略）：确认扫描器不会把“包内已携带的跨工坊素材”误报成依赖。
    /// 运行：`WPHUB_DEPS_AUDIT_DIR=~/Templates cargo test -p wallpaper-hub -- --ignored manual_audit_local_library`
    #[test]
    #[ignore = "manual audit against a real wallpaper library"]
    fn manual_audit_local_library_reports_no_missing_deps() {
        let Some(root) = std::env::var_os("WPHUB_DEPS_AUDIT_DIR") else {
            return;
        };
        let mut checked = 0usize;
        for entry in std::fs::read_dir(&root).unwrap() {
            let dir = entry.unwrap().path();
            if !dir.join("scene.pkg").is_file() {
                continue;
            }
            let id = dir.file_name().unwrap().to_string_lossy().to_string();
            let missing = missing_workshop_deps(&dir, &id);
            assert!(
                missing.is_empty(),
                "{id} 被误报依赖：{missing:?}（应为空：包内已携带这些素材）"
            );
            checked += 1;
        }
        eprintln!("审计了 {checked} 条 scene：没有缺失依赖");
        assert!(checked > 0, "目录里没有 scene.pkg");
    }
}
