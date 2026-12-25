// SPDX-License-Identifier: LicenseRef-MIT-NC
//
//! 旧版 app 存档格式的兼容解析器（只读迁移用）。
//!
//! 内核的运行时属性快照已归内核所有（`runtime_props.rs`，`kernel_scene_props.json`）；
//! 本模块保留旧 `prop_overrides.json` 迁移所需的最小工具：开关、场景 id、
//! 极简 JSON 解析与标量转字符串。旧的逐场景 fps / 决策逻辑已移除（fps 只走控制面 `set`）。

use std::path::{Path, PathBuf};

// ── 开关 ──────────────────────────────────────────────────────────────────────

/// `WE_RESTORE_APP_STATE=0` ⇒ 关。其它值（含未设置、空串）⇒ 开。
///
/// 单独抽一个 `_from` 版本是为了单测：测试不许去改进程环境变量（并发跑的单测会互相踩）。
pub fn restore_enabled_from(v: Option<&str>) -> bool {
    !matches!(v.map(|s| s.trim()), Some("0"))
}

/// 进程环境里的开关状态。
pub fn restore_enabled() -> bool {
    restore_enabled_from(std::env::var("WE_RESTORE_APP_STATE").ok().as_deref())
}

// ── 存档位置 ──────────────────────────────────────────────────────────────────

pub fn props_path_in(dir: &Path) -> PathBuf {
    dir.join("prop_overrides.json")
}

// ── 场景 id ───────────────────────────────────────────────────────────────────

/// 场景 id = **壁纸内容目录名**。
///
/// 内核从控制面只拿到一个路径（`apply` 的 `path`），而界面侧的 id 就是那个目录名：
/// 工坊条目是 `…/workshop/content/431960/<id>`（`wp/native.rs::entry_dir`），
/// 本地壁纸是 `wp/local.rs::entry_from_dir` 的 `dir.file_name`。两边同一条规则 ⇒
/// `scene_fps.json` / `prop_overrides.json` 的键能直接对上。
pub fn scene_id_from_path(path: &str) -> Option<String> {
    let p = path.trim();
    if p.is_empty() {
        return None;
    }
    let name = Path::new(p).file_name()?.to_string_lossy().trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

// ── 极简 JSON（只为这两份存档）────────────────────────────────────────────────
// 内核 crate 刻意**不加 serde_json 依赖**（依赖全在离线缓存里、且本次只许动 `src/**`），
// 而这两份文件的形状非常窄：顶层对象 + 一层（props 是两层）标量。
// 所以这里自带一个小而**严格**的解析器：解析失败 = 文件损坏 ⇒ 跳过（不猜、不半懂半搬）。

/// 解析出来的 JSON 值。数字/true/false/null 保留**原文**（`1.0` 不会被我格式化成 `1`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Jval {
    Str(String),
    /// 数字 / `true` / `false` / `null` 的原文
    Scalar(String),
    Obj(Vec<(String, Jval)>),
    Arr(Vec<Jval>),
}

/// 解析一整份 JSON（**尾部不许有垃圾**；失败 ⇒ `None`）。
pub fn parse_json(src: &str) -> Option<Jval> {
    let b = src.as_bytes();
    let mut i = 0usize;
    let v = parse_value(b, &mut i)?;
    skip_ws(b, &mut i);
    if i != b.len() {
        return None;
    }
    Some(v)
}

fn skip_ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && b[*i].is_ascii_whitespace() {
        *i += 1;
    }
}

fn parse_value(b: &[u8], i: &mut usize) -> Option<Jval> {
    skip_ws(b, i);
    match *b.get(*i)? {
        b'{' => parse_obj(b, i),
        b'[' => parse_arr(b, i),
        b'"' => parse_string(b, i).map(Jval::Str),
        b't' => parse_lit(b, i, "true").map(|()| Jval::Scalar("true".into())),
        b'f' => parse_lit(b, i, "false").map(|()| Jval::Scalar("false".into())),
        b'n' => parse_lit(b, i, "null").map(|()| Jval::Scalar("null".into())),
        _ => parse_number(b, i),
    }
}

fn parse_lit(b: &[u8], i: &mut usize, lit: &str) -> Option<()> {
    if b.len() >= *i + lit.len() && &b[*i..*i + lit.len()] == lit.as_bytes() {
        *i += lit.len();
        Some(())
    } else {
        None
    }
}

fn parse_number(b: &[u8], i: &mut usize) -> Option<Jval> {
    let start = *i;
    let mut j = *i;
    if b.get(j) == Some(&b'-') || b.get(j) == Some(&b'+') {
        j += 1;
    }
    let d0 = j;
    while j < b.len() && b[j].is_ascii_digit() {
        j += 1;
    }
    if j == d0 {
        return None;
    }
    if b.get(j) == Some(&b'.') {
        j += 1;
        let d1 = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j == d1 {
            return None;
        }
    }
    if matches!(b.get(j), Some(b'e') | Some(b'E')) {
        j += 1;
        if matches!(b.get(j), Some(b'+') | Some(b'-')) {
            j += 1;
        }
        let d2 = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j == d2 {
            return None;
        }
    }
    *i = j;
    Some(Jval::Scalar(String::from_utf8_lossy(&b[start..j]).into_owned()))
}

fn parse_string(b: &[u8], i: &mut usize) -> Option<String> {
    if b.get(*i) != Some(&b'"') {
        return None;
    }
    *i += 1;
    let mut out = String::new();
    while *i < b.len() {
        match b[*i] {
            b'"' => {
                *i += 1;
                return Some(out);
            }
            b'\\' => {
                *i += 1;
                let e = *b.get(*i)?;
                match e {
                    b'n' => out.push('\n'),
                    b't' => out.push('\t'),
                    b'r' => out.push('\r'),
                    b'b' => out.push('\u{8}'),
                    b'f' => out.push('\u{c}'),
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'u' => {
                        let hx = std::str::from_utf8(b.get(*i + 1..*i + 5)?).ok()?;
                        let cp = u32::from_str_radix(hx, 16).ok()?;
                        out.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                        *i += 4;
                    }
                    // 非法转义 ⇒ 整份当损坏（不半懂半搬）
                    _ => return None,
                }
                *i += 1;
            }
            _ => {
                let ch = std::str::from_utf8(b.get(*i..)?).ok()?.chars().next()?;
                out.push(ch);
                *i += ch.len_utf8();
            }
        }
    }
    None
}

fn parse_obj(b: &[u8], i: &mut usize) -> Option<Jval> {
    if b.get(*i) != Some(&b'{') {
        return None;
    }
    *i += 1;
    let mut out: Vec<(String, Jval)> = Vec::new();
    skip_ws(b, i);
    if b.get(*i) == Some(&b'}') {
        *i += 1;
        return Some(Jval::Obj(out));
    }
    loop {
        skip_ws(b, i);
        let k = parse_string(b, i)?;
        skip_ws(b, i);
        if b.get(*i) != Some(&b':') {
            return None;
        }
        *i += 1;
        let v = parse_value(b, i)?;
        out.push((k, v));
        skip_ws(b, i);
        match b.get(*i) {
            Some(&b',') => *i += 1,
            Some(&b'}') => {
                *i += 1;
                return Some(Jval::Obj(out));
            }
            _ => return None,
        }
    }
}

fn parse_arr(b: &[u8], i: &mut usize) -> Option<Jval> {
    if b.get(*i) != Some(&b'[') {
        return None;
    }
    *i += 1;
    let mut out: Vec<Jval> = Vec::new();
    skip_ws(b, i);
    if b.get(*i) == Some(&b']') {
        *i += 1;
        return Some(Jval::Arr(out));
    }
    loop {
        let v = parse_value(b, i)?;
        out.push(v);
        skip_ws(b, i);
        match b.get(*i) {
            Some(&b',') => *i += 1,
            Some(&b']') => {
                *i += 1;
                return Some(Jval::Arr(out));
            }
            _ => return None,
        }
    }
}

/// JSON 值 → 字符串，口径与界面侧 `native::value_str`（`serde_json::Value::to_string`）一致：
/// 字符串原样、布尔 `true`/`false`、数字保留原文（`1.0` 就是 `1.0`）、`null` ⇒ 空串。
/// 对象/数组会序列化成紧凑 JSON 文本（WE 属性不可能是这种，但**不丢数据**）。
pub(crate) fn value_str(v: &Jval) -> String {
    match v {
        Jval::Str(s) => s.clone(),
        Jval::Scalar(s) if s == "null" => String::new(),
        Jval::Scalar(s) => s.clone(),
        other => to_json_text(other),
    }
}

fn to_json_text(v: &Jval) -> String {
    match v {
        Jval::Str(s) => {
            let mut out = String::from("\"");
            for ch in s.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\t' => out.push_str("\\t"),
                    '\r' => out.push_str("\\r"),
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        Jval::Scalar(s) => s.clone(),
        Jval::Arr(items) => {
            let body: Vec<String> = items.iter().map(to_json_text).collect();
            format!("[{}]", body.join(","))
        }
        Jval::Obj(items) => {
            let body: Vec<String> = items
                .iter()
                .map(|(k, x)| format!("{}:{}", to_json_text(&Jval::Str(k.clone())), to_json_text(x)))
                .collect();
            format!("{{{}}}", body.join(","))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真实的 app 存档片段（**逐字**取自 `~/.local/share/wallpaper-hub/*.json` 的形状：
    /// serde_json 的 `to_string_pretty` 输出，含缩进、换行、字符串/数字/布尔混排）。
    const PROPS_REAL: &str = r#"{
  "2564205376": {
    "nsfwversion": false,
    "sfwversion": false,
    "xraysize": 0.5,
    "xrayversion": true
  },
  "3704273480": {
    "newproperty1": false,
    "newproperty": 1.0,
    "newproperty2": false,
    "text5": "1 0 1"
  },
  "2887537617": {
    "newproperty": true
  }
}"#;
    const FPS_REAL: &str = r#"{
  "2564205376": 60,
  "3571777169": 30
}"#;

    // ── 极简 JSON 解析器（它坏了整条恢复链就瞎了）────────────────────────────

    #[test]
    fn json_parser_handles_the_two_archive_shapes() {
        let p = parse_json(PROPS_REAL).expect("props 存档要能解析");
        let Jval::Obj(top) = &p else { panic!("顶层必须是对象") };
        assert_eq!(top.len(), 3);
        assert_eq!(top[0].0, "2564205376");
        let Jval::Obj(inner) = &top[0].1 else { panic!("场景值必须是对象") };
        assert_eq!(
            inner.iter().map(|(k, v)| (k.as_str(), value_str(v))).collect::<Vec<_>>(),
            vec![
                ("nsfwversion", "false".to_string()),
                ("sfwversion", "false".to_string()),
                ("xraysize", "0.5".to_string()),
                ("xrayversion", "true".to_string()),
            ]
        );
        // 数字保留原文：`1.0` 不许被格式化成 `1`（与 serde_json 的输出口径一致）
        let Jval::Obj(inner) = &top[1].1 else { panic!() };
        assert_eq!(value_str(&inner[1].1), "1.0");
        assert_eq!(value_str(&inner[3].1), "1 0 1");
        assert!(parse_json(FPS_REAL).is_some());
    }

    #[test]
    fn json_parser_rejects_garbage() {
        for bad in [
            "",
            "{",
            "{not json",
            "{\"a\":}",
            "{\"a\":1,}",
            "{\"a\" 1}",
            "[1,2",
            "{\"a\":\"\\q\"}",
            "{} trailing",
            "{\"a\":+}",
        ] {
            assert!(parse_json(bad).is_none(), "这种必须当损坏：{bad:?}");
        }
        assert!(parse_json("  \n {\"a\": null} \n ").is_some(), "首尾空白合法");
        assert!(parse_json("{}").is_some());
        assert!(parse_json("[]").is_some());
    }

    // ── 场景 id ──────────────────────────────────────────────────────────────

    #[test]
    fn scene_id_is_the_content_dir_name() {
        assert_eq!(
            scene_id_from_path("/home/user/.local/share/Steam/steamapps/workshop/content/431960/2564205376"),
            Some("2564205376".to_string())
        );
        assert_eq!(scene_id_from_path("/x/y/2564205376/"), Some("2564205376".to_string()));
        assert_eq!(scene_id_from_path("/x/y/summer-beach-3704273480"), Some("summer-beach-3704273480".to_string()));
        assert_eq!(scene_id_from_path(""), None);
        assert_eq!(scene_id_from_path("   "), None);
    }
}
