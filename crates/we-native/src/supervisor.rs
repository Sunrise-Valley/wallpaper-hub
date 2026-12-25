// SPDX-License-Identifier: LicenseRef-MIT-NC
//!
//! 多屏 supervisor。
//!
//! 设计：每块输出一个单输出引擎 worker 子进程（`we-native --serve <私有 socket>
//! --surface-output <连接器名>`），worker 完全复用单屏的 Wayland/渲染/视频/音频/配速
//! 代码；本进程只负责：
//! * 发现输出（通过任一 worker 的 `status.output_list`，无 worker 时用 `--list-outputs` 探测）；
//! * 输出热插拔：新输出拉起 worker，移除的输出保留其绑定（重连自动恢复）；
//! * 持久化逐屏分配 `$XDG_DATA_HOME/wallpaper-hub/screen_assignments.json`
//!   （`default` + `screens` 覆盖表；旧 `last-applied` 自动迁移为 default）；
//! * 代理控制面：`apply` 支持 `"output"` / `"outputs"` 目标，省略 = 所有屏幕（复制）；
//!   `status` 返回主屏字段（向后兼容）+ `screens` 数组（每屏状态 + 分配来源）。
//!
//! 壁纸音轨默认只由主屏 worker 播放；用户可指定某块输出负责出声（仍保持单路，
//! 其它 worker 用 `WE_OUTPUT_AUDIO=0` 关闭），指定输出断开时回退主屏。
//! 所有 worker 通过 PR_SET_PDEATHSIG 随 supervisor 退出，systemd 停服务时不会留孤儿。

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use crate::serve::{self, Cmd, Target};

const REFRESH_EVERY: Duration = Duration::from_millis(500);
const SPAWN_RETRY_GAP: Duration = Duration::from_millis(800);
const STATUS_TIMEOUT: Duration = Duration::from_secs(2);
const APPLY_TIMEOUT: Duration = Duration::from_secs(20);
/// 一路采集 → 多屏广播的节拍（≈30 Hz；分析器每 ~21 ms 出一窗，低于此频率的更新会合并）。
const AUDIO_BROADCAST_INTERVAL: Duration = Duration::from_millis(33);
const AUDIO_FEED_TIMEOUT: Duration = Duration::from_millis(100);
const AUDIO_EXPORT_TIMEOUT: Duration = Duration::from_millis(120);
/// Push-event cadence for `subscribe` clients (status snapshots).
const EVENT_INTERVAL: Duration = Duration::from_millis(1000);

/// One `subscribe` client: events are handed to a writer thread so a slow or
/// stuck client can never block the supervisor loop.
struct Subscriber {
    tx: std::sync::mpsc::SyncSender<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Assignment {
    kind: String,
    path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Assignments {
    default: Option<Assignment>,
    screens: BTreeMap<String, Assignment>,
    /// 跨屏拼接的输出列表（span）；span_all=true 时自动包含所有已连接输出。
    span: Vec<String>,
    span_all: bool,
}

impl Assignments {
    fn resolve(&self, name: &str) -> Option<Assignment> {
        self.screens
            .get(name)
            .cloned()
            .or_else(|| self.default.clone())
    }
}

fn assignments_path() -> PathBuf {
    crate::paths::data_dir().join("screen_assignments.json")
}

// ── 极简 JSON 读写（只服务本模块的固定 schema，不引入 serde）──────────────────

fn skip_ws(s: &str, mut i: usize) -> usize {
    let b = s.as_bytes();
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn parse_json_string(s: &str, i: usize) -> Option<(String, usize)> {
    let b = s.as_bytes();
    let mut i = skip_ws(s, i);
    if b.get(i) != Some(&b'"') {
        return None;
    }
    i += 1;
    let mut out = String::new();
    while i < b.len() {
        let ch = s[i..].chars().next()?;
        i += ch.len_utf8();
        match ch {
            '"' => return Some((out, i)),
            '\\' => {
                let esc = s[i..].chars().next()?;
                i += esc.len_utf8();
                match esc {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'u' => {
                        if i + 4 > b.len() {
                            return None;
                        }
                        let code = u32::from_str_radix(&s[i..i + 4], 16).ok()?;
                        i += 4;
                        out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    }
                    other => out.push(other),
                }
            }
            _ => out.push(ch),
        }
    }
    None
}

fn skip_json_value(s: &str, i: usize) -> Option<usize> {
    let b = s.as_bytes();
    let i = skip_ws(s, i);
    match b.get(i)? {
        b'"' => parse_json_string(s, i).map(|(_, end)| end),
        b'{' | b'[' => {
            let mut depth = 0i32;
            let mut j = i;
            while j < b.len() {
                match b[j] {
                    b'"' => {
                        j = parse_json_string(s, j)?.1;
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            None
        }
        _ => {
            let mut j = i;
            while j < b.len() && !matches!(b[j], b',' | b'}' | b']') && !b[j].is_ascii_whitespace() {
                j += 1;
            }
            Some(j)
        }
    }
}

fn parse_assignment_obj(s: &str, i: usize) -> Option<(Assignment, usize)> {
    let b = s.as_bytes();
    let mut i = skip_ws(s, i);
    if b.get(i) != Some(&b'{') {
        return None;
    }
    i += 1;
    let mut kind = None;
    let mut path = None;
    loop {
        i = skip_ws(s, i);
        match b.get(i)? {
            b'}' => return Some((Assignment { kind: kind?, path: path? }, i + 1)),
            b',' => {
                i += 1;
                continue;
            }
            b'"' => {
                let (k, ni) = parse_json_string(s, i)?;
                i = skip_ws(s, ni);
                if b.get(i) != Some(&b':') {
                    return None;
                }
                i = skip_ws(s, i + 1);
                if b.get(i) == Some(&b'"') {
                    let (v, ni) = parse_json_string(s, i)?;
                    match k.as_str() {
                        "kind" => kind = Some(v),
                        "path" => path = Some(v),
                        _ => {}
                    }
                    i = ni;
                } else {
                    i = skip_json_value(s, i)?;
                }
            }
            _ => return None,
        }
    }
}

fn parse_assignments(text: &str) -> Option<Assignments> {
    let b = text.as_bytes();
    let mut i = skip_ws(text, 0);
    if b.get(i) != Some(&b'{') {
        return None;
    }
    i += 1;
    let mut out = Assignments::default();
    loop {
        i = skip_ws(text, i);
        match b.get(i)? {
            b'}' => return Some(out),
            b',' => {
                i += 1;
                continue;
            }
            b'"' => {
                let (k, ni) = parse_json_string(text, i)?;
                i = skip_ws(text, ni);
                if b.get(i) != Some(&b':') {
                    return None;
                }
                i = skip_ws(text, i + 1);
                match k.as_str() {
                    "default" => {
                        if b.get(i) == Some(&b'{') {
                            let (a, ni) = parse_assignment_obj(text, i)?;
                            out.default = Some(a);
                            i = ni;
                        } else {
                            i = skip_json_value(text, i)?;
                        }
                    }
                    "screens" => {
                        if b.get(i) != Some(&b'{') {
                            i = skip_json_value(text, i)?;
                            continue;
                        }
                        i += 1;
                        loop {
                            i = skip_ws(text, i);
                            match b.get(i)? {
                                b'}' => {
                                    i += 1;
                                    break;
                                }
                                b',' => {
                                    i += 1;
                                    continue;
                                }
                                b'"' => {
                                    let (name, ni) = parse_json_string(text, i)?;
                                    i = skip_ws(text, ni);
                                    if b.get(i) != Some(&b':') {
                                        return None;
                                    }
                                    i = skip_ws(text, i + 1);
                                    if b.get(i) == Some(&b'{') {
                                        let (a, ni) = parse_assignment_obj(text, i)?;
                                        out.screens.insert(name, a);
                                        i = ni;
                                    } else {
                                        i = skip_json_value(text, i)?;
                                    }
                                }
                                _ => return None,
                            }
                        }
                    }
                    "span" => {
                        let b = text.as_bytes();
                        i = skip_ws(text, i);
                        if b.get(i) == Some(&b'[') {
                            i += 1;
                            loop {
                                i = skip_ws(text, i);
                                match b.get(i)? {
                                    b']' => {
                                        i += 1;
                                        break;
                                    }
                                    b',' => i += 1,
                                    b'"' => {
                                        let (v, ni) = parse_json_string(text, i)?;
                                        if !out.span.contains(&v) {
                                            out.span.push(v);
                                        }
                                        i = ni;
                                    }
                                    _ => return None,
                                }
                            }
                        } else {
                            i = skip_json_value(text, i)?;
                        }
                    }
                    "span_all" => {
                        let rest = text[skip_ws(text, i)..].trim_start();
                        if rest.starts_with("true") {
                            out.span_all = true;
                            i = skip_ws(text, i) + 4;
                        } else if rest.starts_with("false") {
                            out.span_all = false;
                            i = skip_ws(text, i) + 5;
                        } else {
                            i = skip_json_value(text, i)?;
                        }
                    }
                    _ => i = skip_json_value(text, i)?,
                }
            }
            _ => return None,
        }
    }
}

fn parse_array_field(json: &str, key: &str) -> Option<Vec<String>> {
    let pat = format!("\"{key}\":");
    let pos = json.find(&pat)? + pat.len();
    let b = json.as_bytes();
    let mut i = skip_ws(json, pos);
    if b.get(i) != Some(&b'[') {
        return None;
    }
    i += 1;
    let mut out = Vec::new();
    loop {
        i = skip_ws(json, i);
        match b.get(i)? {
            b']' => return Some(out),
            b',' => {
                i += 1;
                continue;
            }
            b'"' => {
                let (v, ni) = parse_json_string(json, i)?;
                out.push(v);
                i = ni;
            }
            _ => return None,
        }
    }
}

fn assignments_to_json(a: &Assignments) -> String {
    let mut s = String::from("{\n  \"version\": 1");
    if let Some(d) = &a.default {
        s.push_str(&format!(
            ",\n  \"default\": {{\"kind\": \"{}\", \"path\": \"{}\"}}",
            serve::jesc(&d.kind),
            serve::jesc(&d.path)
        ));
    }
    s.push_str(",\n  \"screens\": {");
    for (i, (name, a)) in a.screens.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "\n    \"{}\": {{\"kind\": \"{}\", \"path\": \"{}\"}}",
            serve::jesc(name),
            serve::jesc(&a.kind),
            serve::jesc(&a.path)
        ));
    }
    if !a.screens.is_empty() {
        s.push_str("\n  ");
    }
    s.push_str("},\n  \"span_all\": ");
    s.push_str(if a.span_all { "true" } else { "false" });
    s.push_str(",\n  \"span\": [");
    for (i, n) in a.span.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(&format!("\"{}\"", serve::jesc(n)));
    }
    s.push_str("]\n}\n");
    s
}

fn save_assignments(a: &Assignments, path: &Path) {
    if let Some(dir) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(dir) {
            eprintln!("[多屏] 建不了配置目录 {}：{e}", dir.display());
            return;
        }
    }
    let tmp = path.with_file_name(format!(
        ".screen_assignments.json.tmp.{}",
        std::process::id()
    ));
    let body = assignments_to_json(a);
    let res = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(body.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if let Err(e) = res {
        let _ = std::fs::remove_file(&tmp);
        eprintln!("[多屏] 写不了 {}：{e}", path.display());
    }
}

// ── worker 进程封装 ────────────────────────────────────────────────────────

struct Worker {
    sock: PathBuf,
    child: Child,
}

fn worker_query(sock: &Path, line: &str, timeout: Duration) -> Result<String, String> {
    let mut stream =
        UnixStream::connect(sock).map_err(|e| format!("连不上 worker {}：{e}", sock.display()))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    stream
        .write_all(line.as_bytes())
        .and_then(|_| stream.write_all(b"\n"))
        .and_then(|_| stream.flush())
        .map_err(|e| format!("写 worker 失败：{e}"))?;
    let mut buf = String::new();
    BufReader::new(&stream)
        .read_line(&mut buf)
        .map_err(|e| format!("读 worker 回复失败：{e}"))?;
    let reply = buf.trim().to_string();
    if reply.is_empty() {
        Err("worker 无回复".into())
    } else {
        Ok(reply)
    }
}

impl Worker {
    fn query(&self, line: &str, timeout: Duration) -> Result<String, String> {
        worker_query(&self.sock, line, timeout)
    }

    /// 只发不等回执（高频频谱广播用）：worker 的应答写回已关闭的连接会被忽略，
    /// 这样某个 worker 卡一帧也不会拖慢 supervisor 的广播节拍。
    fn notify(&self, line: &str, timeout: Duration) -> Result<(), String> {
        let mut stream =
            UnixStream::connect(&self.sock).map_err(|e| format!("连不上 worker：{e}"))?;
        let _ = stream.set_write_timeout(Some(timeout));
        stream
            .write_all(line.as_bytes())
            .and_then(|_| stream.write_all(b"\n"))
            .and_then(|_| stream.flush())
            .map_err(|e| format!("写 worker 失败：{e}"))
    }

    fn stop(&mut self) {
        let _ = self.query(r#"{"cmd":"quit"}"#, Duration::from_secs(1));
        let started = Instant::now();
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if started.elapsed() < Duration::from_millis(600) => {
                    std::thread::sleep(Duration::from_millis(15));
                }
                _ => {
                    let _ = self.child.kill();
                    let _ = self.child.wait();
                    break;
                }
            }
        }
        let _ = std::fs::remove_file(&self.sock);
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        let _ = std::fs::remove_file(&self.sock);
    }
}

/// 查询当前会话是否已锁屏（logind LockedHint，拿不到时保守返回 false）。
fn session_locked() -> bool {
    let sid = std::env::var("XDG_SESSION_ID").unwrap_or_else(|_| "self".to_string());
    let out = match Command::new("loginctl")
        .args(["show-session", &sid, "-p", "LockedHint", "--value"])
        .env("LC_ALL", "C")
        .output()
    {
        Ok(o) => o,
        Err(_) => return false,
    };
    let text = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
    matches!(text.trim(), "yes" | "true" | "1")
}

fn parse_num_field(json: &str, key: &str) -> Option<i64> {
    let pat = format!("\"{key}\":");
    let pos = json.find(&pat)? + pat.len();
    let rest = json[pos..].trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '-'))
        .unwrap_or(rest.len());
    if end == 0 {
        return None;
    }
    rest[..end].parse().ok()
}

fn status_geom(json: &str) -> Option<(i32, i32, i32, i32)> {
    Some((
        parse_num_field(json, "output_x")? as i32,
        parse_num_field(json, "output_y")? as i32,
        parse_num_field(json, "output_w")? as i32,
        parse_num_field(json, "output_h")? as i32,
    ))
}

// ── supervisor ────────────────────────────────────────────────────────────

struct Supervisor {
    assignments: Assignments,
    path: PathBuf,
    workers: BTreeMap<String, Worker>,
    order: Vec<String>,
    primary: Option<String>,
    runtime_dir: PathBuf,
    seq: u64,
    last_spawn: HashMap<String, Instant>,
    last_probe: Instant,
    last_refresh: Instant,
    policy_line: Option<String>,
    locked: bool,
    last_lock_check: Instant,
    /// 上次发给每个 worker 的 span 指令（避免每轮重复下发）
    last_span: HashMap<String, String>,
    /// 用户指定的壁纸声音归属（None = 跟随主屏）。
    sound_owner: Option<String>,
    /// 当前实际负责出声的输出（指定屏断开时回退主屏）。
    audio_owner: Option<String>,
    /// 上次下发给每个 worker 的 output_audio 开关，避免重复发送。
    last_audio: HashMap<String, bool>,
    /// 音频分析跟哪一路 sink（supervisor 统一采集，worker 只同步显示标签）。
    audio_sink: crate::audio_sinks::SinkSel,
    audio_sink_note: Option<String>,
    /// 最近一次控制面 audio 命令原文：新 worker 拉起时重放，保持开关/来源/静态一致。
    audio_line: Option<String>,
    /// 最近一次控制面 library 命令原文（规范形式）：新 worker 拉起时、apply 之前重放。
    library_line: Option<String>,
    /// 状态事件订阅者与事件序号/上次推送时刻。
    subscribers: Vec<Subscriber>,
    event_seq: u64,
    last_event: Instant,
    /// 上一次广播给 worker 的 spectrum generation（u64::MAX = 下次必须发）。
    last_audio_gen: u64,
    /// 上一次检查/广播频谱的时刻（用于 30 Hz 节拍）。
    last_audio_broadcast: Instant,
}

/// 主屏切换时需要重建哪些正在运行的 worker。
/// 只有旧主屏与新主屏的音频/全局指针归属发生变化；其余副屏 worker 已是
/// `WE_OUTPUT_AUDIO=0` / `WE_POINTER_GLOBAL=0`，无需重启（保持壁纸不中断）。
fn primary_switch_respawn(
    old_primary: Option<&str>,
    new_primary: Option<&str>,
    running: &[String],
) -> Vec<String> {
    let Some(old_primary) = old_primary else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for name in [Some(old_primary), new_primary].into_iter().flatten() {
        if running.iter().any(|r| r == name) && !out.iter().any(|x| x == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// 解析当前实际负责壁纸音轨的输出：指定屏在线就用它；否则回退主屏；再不行用第一块
/// 已连接的输出。`configured` 为空或 `"primary"` = 跟随主屏。
fn resolve_audio_owner(
    configured: &str,
    primary: Option<&str>,
    connected: &[String],
) -> Option<String> {
    let c = configured.trim();
    if !c.is_empty() && !c.eq_ignore_ascii_case("primary") && connected.iter().any(|n| n == c) {
        return Some(c.to_string());
    }
    if let Some(p) = primary.filter(|p| connected.iter().any(|n| n == *p)) {
        return Some(p.to_string());
    }
    connected.first().cloned()
}

fn runtime_dir() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let uid = unsafe { libc::getuid() };
            PathBuf::from(format!("/run/user/{uid}"))
        });
    base.join("wallpaper-hub-workers")
}

impl Supervisor {
    fn new() -> Self {
        let path = assignments_path();
        let rdir = runtime_dir();
        let mut sup = Self::new_at(path, rdir);
        if sup.assignments.default.is_none() && !sup.path.exists() {
            // 旧单屏 last-applied 迁移成 default
            if let Some((kind, path_s)) = crate::read_last_applied() {
                sup.assignments.default = Some(Assignment {
                    kind,
                    path: path_s,
                });
                save_assignments(&sup.assignments, &sup.path);
            }
        }
        sup
    }

    fn new_at(path: PathBuf, rdir: PathBuf) -> Self {
        let assignments = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| parse_assignments(&s))
            .unwrap_or_default();
        let _ = std::fs::create_dir_all(&rdir);
        Supervisor {
            assignments,
            path,
            workers: BTreeMap::new(),
            order: Vec::new(),
            primary: None,
            runtime_dir: rdir,
            seq: 0,
            last_spawn: HashMap::new(),
            last_probe: Instant::now() - Duration::from_secs(10),
            last_refresh: Instant::now() - Duration::from_secs(10),
            policy_line: None,
            locked: false,
            last_lock_check: Instant::now() - Duration::from_secs(10),
            last_span: HashMap::new(),
            sound_owner: None,
            audio_owner: None,
            last_audio: HashMap::new(),
            library_line: None,
            subscribers: Vec::new(),
            event_seq: 0,
            last_event: Instant::now(),
            audio_sink: {
                let dev = std::env::var("WE_AUDIO_DEVICE").unwrap_or_default();
                let dev = dev.trim().to_string();
                if dev.is_empty() {
                    crate::audio_sinks::SinkSel::Default
                } else {
                    crate::audio_sinks::SinkSel::Named(
                        dev.strip_suffix(".monitor").unwrap_or(&dev).to_string(),
                    )
                }
            },
            audio_sink_note: None,
            audio_line: None,
            last_audio_gen: u64::MAX,
            last_audio_broadcast: Instant::now() - AUDIO_BROADCAST_INTERVAL,
        }
    }

    fn connected_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .order
            .iter()
            .filter(|n| self.workers.contains_key(*n))
            .cloned()
            .collect();
        for n in self.workers.keys() {
            if !names.contains(n) {
                names.push(n.clone());
            }
        }
        names
    }

    fn probe_outputs(&mut self) -> Option<Vec<String>> {
        let now = Instant::now();
        if now.duration_since(self.last_probe) < Duration::from_millis(1200) {
            return None;
        }
        self.last_probe = now;
        let exe = std::env::current_exe().ok()?;
        let out = Command::new(exe).arg("--list-outputs").output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let mut names = Vec::new();
        let mut in_list = false;
        for line in text.lines() {
            if line.trim() == "显示器：" || line.starts_with("显示器") {
                in_list = true;
                continue;
            }
            if !in_list {
                continue;
            }
            let name = line.split_whitespace().next().unwrap_or("");
            if name.is_empty() || name.starts_with('（') {
                continue;
            }
            if !names.contains(&name.to_string()) {
                names.push(name.to_string());
            }
        }
        if names.is_empty() { None } else { Some(names) }
    }

    fn query_output_list(&mut self) -> Option<Vec<String>> {
        let probes: Vec<(String, PathBuf)> = self
            .workers
            .iter()
            .map(|(n, w)| (n.clone(), w.sock.clone()))
            .collect();
        for (_, sock) in probes {
            if let Ok(reply) = worker_query(&sock, r#"{"cmd":"status"}"#, STATUS_TIMEOUT) {
                if let Some(list) = parse_array_field(&reply, "output_list") {
                    let mut names = Vec::new();
                    for n in list {
                        if !n.is_empty() && !names.contains(&n) {
                            names.push(n);
                        }
                    }
                    if !names.is_empty() {
                        return Some(names);
                    }
                }
            }
        }
        self.probe_outputs()
    }

    fn broadcast_simple(&self, line: &str, what: &str) {
        for (name, w) in &self.workers {
            if let Err(e) = w.query(line, STATUS_TIMEOUT) {
                eprintln!("[多屏] {name} {what} 失败：{e}");
            }
        }
    }

    fn kill_worker(&mut self, name: &str, why: &str) {
        if let Some(mut w) = self.workers.remove(name) {
            eprintln!("[多屏] 停止 {name} 的 worker（{why}，pid={}）", w.child.id());
            self.last_span.remove(name);
            self.last_audio.remove(name);
            w.stop();
        }
    }

    fn spawn_worker(&mut self, name: &str) {
        if let Some(t) = self.last_spawn.get(name) {
            if t.elapsed() < SPAWN_RETRY_GAP {
                return;
            }
        }
        self.last_spawn.insert(name.to_string(), Instant::now());
        let is_primary = self.primary.as_deref() == Some(name);
        let mut connected_for_audio = self.connected_names();
        if !connected_for_audio.iter().any(|n| n == name) {
            connected_for_audio.push(name.to_string());
        }
        let audio_on = resolve_audio_owner(
            self.sound_owner.as_deref().unwrap_or("primary"),
            self.primary.as_deref(),
            &connected_for_audio,
        )
        .as_deref()
            == Some(name);
        let sock = self
            .runtime_dir
            .join(format!("w-{}-{}.sock", std::process::id(), self.seq));
        self.seq += 1;
        let _ = std::fs::remove_file(&sock);
        let exe = match std::env::current_exe() {
            Ok(e) => e,
            Err(e) => {
                eprintln!("[多屏] 找不到自身可执行文件：{e}");
                return;
            }
        };
        let mut cmd = Command::new(exe);
        cmd.arg("--serve")
            .arg(&sock)
            .arg("--surface-output")
            .arg(name)
            .env("WPHUB_WORKER", "1")
            .env("WE_OUTPUT_AUDIO", if audio_on { "1" } else { "0" })
            // 频谱统一由 supervisor 采集后广播；worker 不再各自 spawn parec。
            .env("WE_AUDIO_REMOTE", "1");
        if !is_primary {
            cmd.env("WE_POINTER_GLOBAL", "0");
        }
        unsafe {
            cmd.pre_exec(|| {
                // supervisor 退出（含 SIGTERM/崩溃）⇒ worker 收到 SIGTERM
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[多屏] 启动 {name} worker 失败：{e}");
                return;
            }
        };
        // 等控制面就绪 + 确认 worker 的 Wayland 连接已经看到这块输出
        let mut ready = false;
        for _ in 0..150 {
            match child.try_wait() {
                Ok(Some(st)) => {
                    eprintln!("[多屏] {name} worker 启动即退出：{st}");
                    let _ = std::fs::remove_file(&sock);
                    return;
                }
                _ => {}
            }
            if let Ok(reply) =
                worker_query(&sock, r#"{"cmd":"status"}"#, Duration::from_millis(400))
            {
                if serve::bool_field(&reply, "ok") {
                    let list = parse_array_field(&reply, "output_list").unwrap_or_default();
                    if list.iter().any(|n| n == name) {
                        ready = true;
                        break;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !ready {
            eprintln!("[多屏] {name} worker 未就绪（socket={}）⇒ 稍后重试", sock.display());
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&sock);
            return;
        }
        let pid = child.id();
        self.workers.insert(
            name.to_string(),
            Worker { sock, child },
        );
        println!(
            "[多屏] 输出 {name} → worker pid={pid}（{}）",
            if is_primary { "主屏" } else { "副屏" }
        );
        // 下发当前省电策略与锁屏状态（新 worker 需要立刻知道矩阵）
        if let Some(line) = self.policy_line.clone() {
            if let Some(w) = self.workers.get(name) {
                let _ = w.query(&line, STATUS_TIMEOUT);
            }
        }
        if let Some(w) = self.workers.get(name) {
            let _ = w.query(
                &format!("{{\"cmd\":\"lock\",\"locked\":{}}}", self.locked),
                STATUS_TIMEOUT,
            );
        }
        // 新 worker 先拿到内核当前的库根目录，再 apply（按 id 解析路径要用它）。
        if let Some(line) = self.library_line.clone() {
            if let Some(w) = self.workers.get(name) {
                let _ = w.query(&line, STATUS_TIMEOUT);
            }
        }
        // 恢复该输出的分配（显式绑定优先，否则跟随 default）
        if let Some(a) = self.assignments.resolve(name) {
            let line = format!(
                "{{\"cmd\":\"apply\",\"kind\":\"{}\",\"path\":\"{}\"}}",
                serve::jesc(&a.kind),
                serve::jesc(&a.path)
            );
            match self.workers.get(name).map(|w| w.query(&line, APPLY_TIMEOUT)) {
                Some(Ok(resp)) if serve::bool_field(&resp, "ok") => {
                    println!("[多屏] 已恢复 {name} ⇒ {} {}", a.kind, a.path);
                }
                Some(Ok(resp)) => {
                    let err = serve::field(&resp, "error").unwrap_or_default();
                    eprintln!("[多屏] 恢复 {name} 失败：{err}");
                }
                Some(Err(e)) => eprintln!("[多屏] 恢复 {name} 查询失败：{e}"),
                None => {}
            }
        }
        // 重放当前音频控制状态（开关/来源/静态频谱/sink 标签）。
        // worker 是远程广播模式：这里只写它的全局状态，不会起本地采集。
        if let Some(line) = self.audio_line.clone() {
            if let Some(w) = self.workers.get(name) {
                let _ = w.query(&line, STATUS_TIMEOUT);
            }
        }
        // 新 worker 需要立刻拿到当前频谱（即使 generation 没变也要补发一次）。
        self.last_audio_gen = u64::MAX;
        self.last_audio_broadcast = Instant::now() - AUDIO_BROADCAST_INTERVAL;
    }

    fn tick(&mut self) {
        // 0) 每 2 秒查一次 logind 锁屏状态；变化时广播给所有 worker。
        if self.last_lock_check.elapsed() >= Duration::from_secs(2) {
            self.last_lock_check = Instant::now();
            let locked = session_locked();
            if locked != self.locked {
                self.locked = locked;
                println!("[多屏] 锁屏状态 → {locked}");
                self.broadcast_simple(
                    &format!("{{\"cmd\":\"lock\",\"locked\":{locked}}}"),
                    "lock",
                );
            }
        }
        // 1) 清掉已退出的 worker（分配保留，下一轮按输出列表拉起）
        let dead: Vec<String> = self
            .workers
            .iter_mut()
            .filter_map(|(name, w)| match w.child.try_wait() {
                Ok(Some(st)) => Some((name.clone(), st)),
                _ => None,
            })
            .map(|(name, st)| {
                eprintln!("[多屏] {name} 的 worker 退出（{st:?}），稍后自动拉起");
                name
            })
            .collect();
        for name in dead {
            if let Some(mut w) = self.workers.remove(&name) {
                let _ = std::fs::remove_file(&w.sock);
                let _ = w.child.wait();
            }
        }
        // 2) 发现/核对输出
        let Some(names) = self.query_output_list() else {
            return;
        };
        let new_primary = match &self.primary {
            Some(p) if names.contains(p) => Some(p.clone()),
            _ => names.first().cloned(),
        };
        if self.primary != new_primary {
            if self.primary.is_some() {
                let running: Vec<String> = self.workers.keys().cloned().collect();
                let affected = primary_switch_respawn(
                    self.primary.as_deref(),
                    new_primary.as_deref(),
                    &running,
                );
                println!(
                    "[多屏] 主屏切换：{:?} → {:?}（只重建旧/新主屏 worker {:?} 以切换音频/指针归属；其余 worker 保持运行）",
                    self.primary, new_primary, affected
                );
                for n in affected {
                    self.kill_worker(&n, "主屏切换");
                    self.last_spawn.remove(&n);
                }
            }
            self.primary = new_primary;
        }
        // 3) 拔掉的输出：停 worker，保留 screen 绑定
        let gone: Vec<String> = self
            .workers
            .keys()
            .filter(|n| !names.contains(*n))
            .cloned()
            .collect();
        for n in gone {
            self.kill_worker(&n, "输出已断开");
        }
        self.order = names.clone();
        // 4) 新输出/缺失 worker：拉起
        for name in &names {
            if !self.workers.contains_key(name) {
                self.spawn_worker(name);
            }
        }
        // 5) 壁纸声音归属：主屏/输出/用户指定变化时同步；不重启 worker
        self.sync_audio_owner();
        // 6) 跨屏拼接几何：拓扑/分辨率变化时同步切片
        self.sync_span();
    }

    /// 根据当前主屏/已连接输出/用户指定，把壁纸音轨归属同步给所有 worker
    /// （运行时 `output_audio` 命令切换，不重启 worker、不打断画面）。
    fn sync_audio_owner(&mut self) {
        let connected = self.connected_names();
        let configured = self.sound_owner.as_deref().unwrap_or("primary");
        let target = resolve_audio_owner(configured, self.primary.as_deref(), &connected);
        if self.audio_owner != target {
            let c = configured.trim();
            if !c.is_empty()
                && !c.eq_ignore_ascii_case("primary")
                && target.as_deref() != Some(c)
            {
                match target.as_deref() {
                    Some(eff) => println!("[多屏] 壁纸声音归属：指定的 {c} 未连接，回退 {eff}"),
                    None => println!("[多屏] 壁纸声音归属：指定的 {c} 未连接，且没有可出声的屏幕"),
                }
            } else {
                match target.as_deref() {
                    Some(eff) => println!("[多屏] 壁纸声音归属 → {eff}"),
                    None => println!("[多屏] 壁纸声音归属：无可用屏幕"),
                }
            }
            self.audio_owner = target.clone();
        }
        for name in connected {
            let on = target.as_deref() == Some(name.as_str());
            if self.last_audio.get(&name) == Some(&on) {
                continue;
            }
            let line = format!("{{\"cmd\":\"output_audio\",\"on\":{on}}}");
            let Some(w) = self.workers.get(&name) else { continue };
            match w.query(&line, STATUS_TIMEOUT) {
                Ok(_) => {
                    self.last_audio.insert(name, on);
                }
                Err(e) => eprintln!("[多屏] {name} 切换声音归属失败：{e}"),
            }
        }
    }

    /// 根据各 worker 报告的输出逻辑几何，计算 span 虚拟画布并下发切片。
    fn sync_span(&mut self) {
        if self.workers.is_empty() {
            return;
        }
        let connected = self.connected_names();
        let targets: Vec<String> = if self.assignments.span_all {
            connected.clone()
        } else {
            self.assignments
                .span
                .iter()
                .filter(|n| self.workers.contains_key(*n))
                .cloned()
                .collect()
        };
        if self.assignments.span_all && targets != self.assignments.span {
            self.assignments.span = targets.clone();
            save_assignments(&self.assignments, &self.path);
        }
        let mut geoms: Vec<(String, (i32, i32, i32, i32))> = Vec::new();
        if targets.len() >= 2 {
            for n in &targets {
                if let Some(w) = self.workers.get(n) {
                    if let Ok(r) = w.query(r#"{"cmd":"status"}"#, STATUS_TIMEOUT) {
                        if let Some(g) = status_geom(&r) {
                            geoms.push((n.clone(), g));
                        }
                    }
                }
            }
        }
        let mut wanted: HashMap<String, String> = HashMap::new();
        if geoms.len() >= 2 {
            let min_x = geoms.iter().map(|(_, g)| g.0).min().unwrap();
            let min_y = geoms.iter().map(|(_, g)| g.1).min().unwrap();
            let max_x = geoms.iter().map(|(_, g)| g.0 + g.2).max().unwrap();
            let max_y = geoms.iter().map(|(_, g)| g.1 + g.3).max().unwrap();
            let canvas_w = (max_x - min_x).max(1);
            let canvas_h = (max_y - min_y).max(1);
            for (n, (x, y, w, h)) in &geoms {
                let line = format!(
                    "{{\"cmd\":\"span\",\"canvas_w\":{canvas_w},\"canvas_h\":{canvas_h},\"out_x\":{},\"out_y\":{},\"out_w\":{w},\"out_h\":{h}}}",
                    x - min_x,
                    y - min_y
                );
                wanted.insert(n.clone(), line);
            }
        }
        let all: Vec<String> = self.workers.keys().cloned().collect();
        for name in all {
            let line = wanted
                .get(&name)
                .cloned()
                .unwrap_or_else(|| r#"{"cmd":"span","clear":true}"#.to_string());
            if self.last_span.get(&name).map(|s| s == &line).unwrap_or(false) {
                continue;
            }
            if let Some(w) = self.workers.get(&name) {
                let _ = w.query(&line, STATUS_TIMEOUT);
            }
            self.last_span.insert(name, line);
        }
    }

    /// Push one `status` event to every subscriber when due. Slow subscribers
    /// whose bounded queue is full are dropped rather than blocking the loop.
    fn publish_events(&mut self) {
        if self.subscribers.is_empty() || self.last_event.elapsed() < EVENT_INTERVAL {
            return;
        }
        self.last_event = Instant::now();
        let data = self.status_json();
        self.event_seq += 1;
        let line = we_protocol::event_line("status", self.event_seq, &data);
        self.subscribers.retain(|s| s.tx.try_send(line.clone()).is_ok());
    }

    fn status_json(&mut self) -> String {
        let names = self.connected_names();
        let mut screens: Vec<String> = Vec::new();
        let mut primary_obj: Option<String> = None;
        let mut content_obj: Option<String> = None;
        let primary_name = self.primary.clone();
        for name in &names {
            let resp = match self.workers.get(name) {
                Some(w) => w.query(r#"{"cmd":"status"}"#, STATUS_TIMEOUT),
                None => Err("worker 不存在".into()),
            };
            let obj = match resp {
                Ok(r) if serve::bool_field(&r, "ok") => r,
                Ok(r) => r,
                Err(e) => format!("{{\"ok\":false,\"error\":\"{}\"}}", serve::jesc(&e)),
            };
            let assignment = if self.assignments.screens.contains_key(name) {
                "explicit"
            } else {
                "default"
            };
            let injected = inject_fields(
                obj,
                &[
                    ("name", format!("\"{}\"", serve::jesc(name))),
                    ("assignment", format!("\"{assignment}\"")),
                ],
            );
            if primary_obj.is_none() || primary_name.as_deref() == Some(name.as_str()) {
                if primary_name.as_deref() == Some(name.as_str()) || primary_obj.is_none() {
                    primary_obj = Some(injected.clone());
                }
            }
            if serve::bool_field(&injected, "ok") {
                let kind = serve::field(&injected, "kind").unwrap_or_else(|| "none".into());
                let path = serve::field(&injected, "path").unwrap_or_default();
                if kind != "none" && !path.is_empty() && content_obj.is_none() {
                    content_obj = Some(injected.clone());
                }
            }
            screens.push(injected);
        }
        let mut top = content_obj
            .or(primary_obj)
            .unwrap_or_else(|| {
                "{\"ok\":true,\"kind\":\"none\",\"path\":\"\",\"playing\":false,\"suppressed\":false,\"user_paused\":false,\"outputs\":0,\"screens\":[]}".to_string()
            });
        let sound_owner_json = format!(
            "\"{}\"",
            serve::jesc(self.sound_owner.as_deref().unwrap_or("primary"))
        );
        let audio_owner_json = format!(
            "\"{}\"",
            serve::jesc(self.audio_owner.as_deref().unwrap_or(""))
        );
        let audio_json = format!("\"{}\"", serve::jesc(&self.audio_status_string()));
        let audio_sink_json = format!("\"{}\"", serve::jesc(&self.audio_sink.label()));
        // 顶层字段作主屏/有内容屏的兼容摘要；outputs 报实际屏幕数
        if top.contains("\"screens\":") {
            // 极小占位串已经带 screens，直接替换
            return inject_fields(
                top,
                &[
                    ("sound_owner", sound_owner_json),
                    ("audio_owner", audio_owner_json),
                    ("audio", audio_json),
                    ("audio_sink", audio_sink_json),
                ],
            );
        }
        top = replace_num_field(&top, "outputs", self.workers.len());
        // 顶层 audio / audio_sink 报**supervisor 这一路集中采集**的真实状态与 sink，
        // 而不是某个 worker 的远程接收状态。
        top = replace_string_field(&top, "audio", &self.audio_status_string());
        top = replace_string_field(&top, "audio_sink", &self.audio_sink.label());
        let span_json = format!(
            "[{}]",
            self.assignments
                .span
                .iter()
                .map(|n| format!("\"{}\"", serve::jesc(n)))
                .collect::<Vec<_>>()
                .join(",")
        );
        inject_fields(
            top,
            &[
                ("screens", format!("[{}]", screens.join(","))),
                ("span", span_json),
                (
                    "span_all",
                    if self.assignments.span_all { "true" } else { "false" }.to_string(),
                ),
                ("sound_owner", sound_owner_json),
                ("audio_owner", audio_owner_json),
            ],
        )
    }

    /// `status.audio` 的一行：supervisor 集中采集/分析状态 + 当前 sink。
    fn audio_status_string(&self) -> String {
        format!(
            "{} {}",
            we_scene_render::audio::capture_status(),
            crate::audio_sinks::status_line(&self.audio_sink, self.audio_sink_note.as_deref())
        )
    }

    /// `{"cmd":"audio","sinks":true}`：列出系统可用 sink（由 supervisor 直接枚举）。
    fn audio_sinks_reply(&self) -> String {
        match crate::audio_sinks::enumerate() {
            Ok(list) => {
                let default = crate::audio_sinks::default_sink().unwrap_or_default();
                let items: Vec<String> = list
                    .iter()
                    .map(|s| {
                        format!(
                            "{{\"id\":{},\"name\":\"{}\",\"desc\":\"{}\",\"monitor\":\"{}\",\"default\":{}}}",
                            s.id,
                            serve::jesc(&s.name),
                            serve::jesc(&s.desc),
                            serve::jesc(&s.monitor),
                            s.is_default
                        )
                    })
                    .collect();
                println!(
                    "[多屏] audio sinks ⇒ {} 个可用（默认 {}；当前跟 {}）",
                    list.len(),
                    if default.is_empty() { "(未知)" } else { &default },
                    self.audio_sink.label()
                );
                format!(
                    "{{\"ok\":true,\"sinks\":[{}],\"default\":\"{}\",\"selected\":\"{}\",\"note\":\"{}\"}}",
                    items.join(","),
                    serve::jesc(&default),
                    serve::jesc(&self.audio_sink.label()),
                    serve::jesc(self.audio_sink_note.as_deref().unwrap_or(""))
                )
            }
            Err(e) => {
                println!("[多屏] audio sinks ⇒ 无法枚举：{e}");
                format!("{{\"ok\":false,\"error\":\"{}\"}}", serve::jesc(&e))
            }
        }
    }

    /// 切换 supervisor 集中采集的输出源；语义与单屏内核一致（写 `WE_AUDIO_DEVICE`，
    /// 采集正在跑时停掉旧 `parec` 再起新的）。
    fn switch_audio_sink(&mut self, spec: &str) -> Result<String, String> {
        let (list, enum_err) = match crate::audio_sinks::enumerate() {
            Ok(l) => (l, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let sel = crate::audio_sinks::plan_sink(spec, &list, enum_err.as_deref())?;
        let changed = sel != self.audio_sink;
        self.audio_sink = sel.clone();
        self.audio_sink_note = enum_err;
        std::env::set_var("WE_AUDIO_DEVICE", sel.device_env());
        let live = we_scene_render::audio::enabled()
            && !we_scene_render::audio::is_static()
            && we_scene_render::audio::selected_source() == we_scene_render::audio::Source::Monitor;
        if changed && live {
            we_scene_render::audio::stop_capture();
            std::thread::sleep(Duration::from_millis(400));
            we_scene_render::audio::start_capture(we_scene_render::audio::Source::Monitor)?;
            println!(
                "[多屏] 采集源已切到 {}（{}）",
                sel.label(),
                if sel.device_env().is_empty() {
                    "系统默认".to_string()
                } else {
                    sel.device_env()
                }
            );
        }
        Ok(sel.label())
    }

    /// 当前是否需要周期性向 worker 广播频谱。
    fn audio_broadcast_active(&self) -> bool {
        if self.workers.is_empty()
            || !we_scene_render::audio::enabled()
            || we_scene_render::audio::is_static()
        {
            return false;
        }
        match we_scene_render::audio::selected_source() {
            we_scene_render::audio::Source::Monitor => true,
            we_scene_render::audio::Source::Own => {
                // own 模式：只有音频归属 worker 在本机分析壁纸自己 PCM；
                // 多屏时由 supervisor 轮询它的 spectrum 再转发给其它屏幕。
                self.workers.len() > 1
                    && self
                        .audio_owner
                        .as_ref()
                        .map(|n| self.workers.contains_key(n))
                        .unwrap_or(false)
            }
            we_scene_render::audio::Source::Off => false,
        }
    }

    /// 距离下一次频谱广播还要等多久（None = 当前没有在进行中的广播）。
    fn audio_wake_in(&self) -> Option<Duration> {
        if !self.audio_broadcast_active() {
            return None;
        }
        Some(AUDIO_BROADCAST_INTERVAL.saturating_sub(self.last_audio_broadcast.elapsed()))
    }

    /// 一路采集 → 多路广播：monitor 模式读 supervisor 自己的分析结果直接发；
    /// own 模式向音频归属 worker 要它对本机 PCM 的分析结果再转发。
    fn audio_broadcast_tick(&mut self) {
        if !self.audio_broadcast_active() {
            return;
        }
        if self.last_audio_broadcast.elapsed() < AUDIO_BROADCAST_INTERVAL {
            return;
        }
        self.last_audio_broadcast = Instant::now();
        match we_scene_render::audio::selected_source() {
            we_scene_render::audio::Source::Monitor => {
                let s = we_scene_render::audio::spectrum();
                if s.generation == self.last_audio_gen {
                    return;
                }
                let (left, right) = we_scene_render::audio::channels();
                let line = audio_feed_line(&s.bands, &left, &right, s.generation);
                self.last_audio_gen = s.generation;
                for w in self.workers.values() {
                    let _ = w.notify(&line, AUDIO_FEED_TIMEOUT);
                }
            }
            we_scene_render::audio::Source::Own => {
                let Some(owner) = self.audio_owner.clone() else {
                    return;
                };
                if self.workers.len() <= 1 {
                    return;
                }
                let Some(w) = self.workers.get(&owner) else {
                    return;
                };
                let reply = match w.query(r#"{"cmd":"audio_export"}"#, AUDIO_EXPORT_TIMEOUT) {
                    Ok(r) => r,
                    Err(_) => return,
                };
                if !serve::bool_field(&reply, "ok")
                    || !serve::bool_field(&reply, "enabled")
                    || serve::bool_field(&reply, "static")
                {
                    return;
                }
                let gen = serve::num_field(&reply, "gen").unwrap_or(0);
                if gen == self.last_audio_gen {
                    return;
                }
                let Some(bands) = serve::parse_bands_raw(&reply, "bands") else {
                    return;
                };
                let left = serve::parse_bands_raw(&reply, "left").unwrap_or(bands);
                let right = serve::parse_bands_raw(&reply, "right").unwrap_or(bands);
                let line = audio_feed_line(&bands, &left, &right, gen);
                self.last_audio_gen = gen;
                for (name, w) in &self.workers {
                    if name == &owner {
                        continue;
                    }
                    let _ = w.notify(&line, AUDIO_FEED_TIMEOUT);
                }
            }
            we_scene_render::audio::Source::Off => {}
        }
    }

    fn handle_cmd(&mut self, cmd: Cmd, raw: &str, mut conn: UnixStream) -> bool {
        let raw_line = if raw.trim().is_empty() {
            match &cmd {
                Cmd::Pause => r#"{"cmd":"pause"}"#.to_string(),
                Cmd::Resume => r#"{"cmd":"resume"}"#.to_string(),
                Cmd::Quit => r#"{"cmd":"quit"}"#.to_string(),
                Cmd::Status => r#"{"cmd":"status"}"#.to_string(),
                _ => String::new(),
            }
        } else {
            raw.trim().to_string()
        };
        let (reply, quit) = match cmd {
            Cmd::Status => (self.status_json(), false),
            Cmd::Hello => (
                we_protocol::hello_reply(env!("CARGO_PKG_VERSION"), we_protocol::KERNEL_CAPABILITIES),
                false,
            ),
            Cmd::Props { scene } => {
                match crate::runtime_props::read_scene_props(
                    &crate::runtime_props::data_dir(),
                    &scene,
                ) {
                    Ok(props) => (
                        format!(
                            "{{\"ok\":true,\"scene\":\"{}\",\"props\":{}}}",
                            serve::jesc(&scene),
                            crate::runtime_props::props_object_json(&props)
                        ),
                        false,
                    ),
                    Err(e) => (
                        format!("{{\"ok\":false,\"error\":\"{}\"}}", serve::jesc(&e)),
                        false,
                    ),
                }
            }
            Cmd::Subscribe { events } => {
                if let Some(bad) = events.iter().find(|e| e.as_str() != "status") {
                    let msg = format!("不支持的事件 {bad}");
                    (
                        format!("{{\"ok\":false,\"error\":\"{}\"}}", serve::jesc(&msg)),
                        false,
                    )
                } else {
                    let ack = format!(
                        "{{\"ok\":true,\"protocol\":{},\"events\":[\"status\"],\"interval_ms\":{}}}",
                        we_protocol::PROTOCOL_VERSION,
                        EVENT_INTERVAL.as_millis()
                    );
                    if writeln!(conn, "{ack}").is_ok() && conn.flush().is_ok() {
                        let data = self.status_json();
                        self.event_seq += 1;
                        let line = we_protocol::event_line("status", self.event_seq, &data);
                        if writeln!(conn, "{line}").is_ok() && conn.flush().is_ok() {
                            let (tx, rx) = std::sync::mpsc::sync_channel::<String>(8);
                            let spawned = std::thread::Builder::new()
                                .name("event-writer".into())
                                .spawn(move || {
                                    let mut conn = conn;
                                    while let Ok(line) = rx.recv() {
                                        if writeln!(conn, "{line}")
                                            .and_then(|_| conn.flush())
                                            .is_err()
                                        {
                                            break;
                                        }
                                    }
                                });
                            if spawned.is_ok() {
                                // The initial event was just written synchronously;
                                // schedule the next periodic push one interval later.
                                self.last_event = Instant::now();
                                self.subscribers.push(Subscriber { tx });
                            }
                        }
                    }
                    return false;
                }
            }
            Cmd::Apply { kind, path } => {
                let target = serve::parse_target(&raw_line);
                let connected = self.connected_names();
                let names: Vec<String> = match &target {
                    Target::All => connected.clone(),
                    Target::Only(v) => {
                        if let Some(bad) = v.iter().find(|n| !self.workers.contains_key(*n)) {
                            let msg = format!("没有名为 {bad} 的屏幕（当前：{}）", connected.join(", "));
                            let _ = writeln!(
                                conn,
                                "{{\"ok\":false,\"error\":\"{}\"}}",
                                serve::jesc(&msg)
                            );
                            let _ = conn.flush();
                            return false;
                        }
                        v.clone()
                    }
                };
                let mut ok_names = Vec::new();
                let mut errs = Vec::new();
                for name in &names {
                    let line = format!(
                        "{{\"cmd\":\"apply\",\"kind\":\"{}\",\"path\":\"{}\"}}",
                        serve::jesc(&kind),
                        serve::jesc(&path)
                    );
                    let r = self
                        .workers
                        .get(name)
                        .map(|w| w.query(&line, APPLY_TIMEOUT));
                    match r {
                        Some(Ok(resp)) if serve::bool_field(&resp, "ok") => ok_names.push(name.clone()),
                        Some(Ok(resp)) => {
                            let e = serve::field(&resp, "error").unwrap_or_else(|| resp.clone());
                            errs.push(format!("{name}: {e}"));
                        }
                        Some(Err(e)) => errs.push(format!("{name}: {e}")),
                        None => errs.push(format!("{name}: worker 不存在")),
                    }
                }
                if !errs.is_empty() {
                    let msg = format!("应用失败：{}", errs.join("；"));
                    (
                        format!("{{\"ok\":false,\"error\":\"{}\"}}", serve::jesc(&msg)),
                        false,
                    )
                } else {
                    match target {
                        Target::All => {
                            self.assignments.default = Some(Assignment {
                                kind: kind.clone(),
                                path: path.clone(),
                            });
                            self.assignments.screens.clear();
                        }
                        Target::Only(_) => {
                            for n in &names {
                                self.assignments.screens.insert(
                                    n.clone(),
                                    Assignment {
                                        kind: kind.clone(),
                                        path: path.clone(),
                                    },
                                );
                            }
                        }
                    }
                    save_assignments(&self.assignments, &self.path);
                    let outs: Vec<String> = ok_names
                        .iter()
                        .map(|n| format!("\"{}\"", serve::jesc(n)))
                        .collect();
                    (
                        format!(
                            "{{\"ok\":true,\"applied\":\"{}\",\"kind\":\"{}\",\"outputs\":[{}]}}",
                            serve::jesc(&path),
                            serve::jesc(&kind),
                            outs.join(",")
                        ),
                        false,
                    )
                }
            }
            Cmd::Pause => {
                self.broadcast_simple(
                    "{\"cmd\":\"pause\"}",
                    "pause",
                );
                (r#"{"ok":true,"user_paused":true}"#.to_string(), false)
            }
            Cmd::Resume => {
                self.broadcast_simple(
                    "{\"cmd\":\"resume\"}",
                    "resume",
                );
                (r#"{"ok":true,"user_paused":false}"#.to_string(), false)
            }
            Cmd::Quit => {
                let names: Vec<String> = self.workers.keys().cloned().collect();
                for n in names {
                    self.kill_worker(&n, "supervisor quit");
                }
                (r#"{"ok":true,"bye":true}"#.to_string(), true)
            }
            Cmd::Set { .. } | Cmd::SetProp { .. } | Cmd::Mouse { .. } => {
                let target = serve::parse_target(&raw_line);
                let names = match &target {
                    Target::All => self.connected_names(),
                    Target::Only(v) => {
                        if let Some(bad) = v.iter().find(|n| !self.workers.contains_key(*n)) {
                            let msg = format!("没有名为 {bad} 的屏幕");
                            let _ = writeln!(
                                conn,
                                "{{\"ok\":false,\"error\":\"{}\"}}",
                                serve::jesc(&msg)
                            );
                            let _ = conn.flush();
                            return false;
                        }
                        v.clone()
                    }
                };
                let mut first: Option<String> = None;
                let mut errs = Vec::new();
                for name in &names {
                    let Some(w) = self.workers.get(name) else { continue };
                    match w.query(&raw_line, APPLY_TIMEOUT) {
                        Ok(resp) => {
                            if first.is_none() || serve::bool_field(&resp, "ok") {
                                if first.is_none() {
                                    first = Some(resp.clone());
                                } else if !serve::bool_field(first.as_deref().unwrap(), "ok")
                                    && serve::bool_field(&resp, "ok")
                                {
                                    first = Some(resp);
                                }
                            }
                        }
                        Err(e) => errs.push(format!("{name}: {e}")),
                    }
                }
                match first {
                    Some(r) => (r, false),
                    None if !errs.is_empty() => (
                        format!(
                            "{{\"ok\":false,\"error\":\"{}\"}}",
                            serve::jesc(&format!("{}", errs.join("；")))
                        ),
                        false,
                    ),
                    None => (r#"{"ok":true}"#.to_string(), false),
                }
            }
            Cmd::Audio { sinks: true, .. } => (self.audio_sinks_reply(), false),
            Cmd::Audio {
                on,
                source,
                bands,
                sink,
                sinks: _,
            } => {
                // ① sink 切换先由 supervisor 校验并切换**这一路**集中采集；
                //    校验失败直接拒绝，不下发给 worker、不改状态。
                if let Some(spec) = sink.as_deref() {
                    match self.switch_audio_sink(spec) {
                        Ok(label) => println!("[多屏] audio sink={spec} ⇒ 切到 {label}"),
                        Err(e) => {
                            println!("[多屏] audio sink={spec} ⇒ 拒绝：{e}");
                            let reply = format!(
                                "{{\"ok\":false,\"error\":\"{}\",\"audio\":\"{}\"}}",
                                serve::jesc(&e),
                                serve::jesc(&self.audio_status_string())
                            );
                            let _ = writeln!(conn, "{reply}");
                            let _ = conn.flush();
                            return false;
                        }
                    }
                }
                // ② 开关 / 来源 / 静态频谱在 supervisor（唯一采集/分析者）上生效。
                let status =
                    we_scene_render::audio::set_from_control(on, source.as_deref(), bands);
                println!(
                    "[多屏] audio on={:?} source={:?} sink={:?} bands={} ⇒ {}",
                    on,
                    source,
                    sink,
                    if bands.is_some() { "静态" } else { "不改" },
                    status
                );
                // ③ 把控制状态镜像给所有 worker（远程模式下只改全局状态，不起本地采集）。
                for (name, w) in &self.workers {
                    if let Err(e) = w.query(&raw_line, APPLY_TIMEOUT) {
                        eprintln!("[多屏] {name} audio 同步失败：{e}");
                    }
                }
                self.audio_line = Some(raw_line.clone());
                // 下一次节拍立刻广播当前频谱（即使 generation 未变，也覆盖模式切换）。
                self.last_audio_gen = u64::MAX;
                self.last_audio_broadcast = Instant::now() - AUDIO_BROADCAST_INTERVAL;
                (
                    format!(
                        "{{\"ok\":true,\"audio\":\"{}\",\"enabled\":{},\"static\":{},\"sink\":\"{}\"}}",
                        serve::jesc(&self.audio_status_string()),
                        we_scene_render::audio::enabled(),
                        we_scene_render::audio::is_static(),
                        serve::jesc(&self.audio_sink.label())
                    ),
                    false,
                )
            }
            Cmd::AudioFeed { .. } | Cmd::AudioExport => (
                r#"{"ok":false,"error":"audio_feed/audio_export 是 supervisor 与 worker 之间的内部命令"}"#.to_string(),
                false,
            ),
            Cmd::Dump { .. } => {
                let target = self
                    .primary
                    .clone()
                    .filter(|n| self.workers.contains_key(n))
                    .or_else(|| self.connected_names().into_iter().next());
                match target.and_then(|n| self.workers.get(&n).map(|w| (n, w))) {
                    Some((_, w)) => match w.query(&raw_line, APPLY_TIMEOUT) {
                        Ok(r) => (r, false),
                        Err(e) => (
                            format!(
                                "{{\"ok\":false,\"error\":\"{}\"}}",
                                serve::jesc(&e)
                            ),
                            false,
                        ),
                    },
                    None => (
                        r#"{"ok":false,"error":"没有已连接的屏幕"}"#.to_string(),
                        false,
                    ),
                }
            }
            Cmd::SetPolicy(policy) => {
                self.policy_line = Some(raw_line.clone());
                self.broadcast_simple(&raw_line, "sleep_policy");
                (
                    format!("{{\"ok\":true,\"policy\":{}}}", policy.as_json()),
                    false,
                )
            }
            Cmd::Lock { locked } => {
                self.locked = locked;
                self.broadcast_simple(&raw_line, "lock");
                (format!("{{\"ok\":true,\"locked\":{locked}}}"), false)
            }
            Cmd::Library { roots } => {
                let paths = crate::library::normalize_roots(&roots);
                match crate::library::write_state_to(&crate::library::state_file(), &paths) {
                    Ok(()) => {
                        crate::library::set_runtime_roots(paths.clone());
                        let line = crate::library::command_line(&paths);
                        self.library_line = Some(line.clone());
                        self.broadcast_simple(&line, "library");
                        println!("[库目录] 控制面下发 {} 个根目录：{:?}", paths.len(), paths);
                        (
                            format!(
                                "{{\"ok\":true,\"roots\":{}}}",
                                crate::library::roots_json(&paths)
                            ),
                            false,
                        )
                    }
                    Err(e) => {
                        let msg = format!(
                            "写不进 {}（{e}）",
                            crate::library::state_file().display()
                        );
                        eprintln!("[库目录] {msg}");
                        (
                            format!("{{\"ok\":false,\"error\":\"{}\"}}", serve::jesc(&msg)),
                            false,
                        )
                    }
                }
            }
            Cmd::Span { clear, target, geometry: _ } => {
                if clear {
                    self.assignments.span.clear();
                    self.assignments.span_all = false;
                } else {
                    let connected = self.connected_names();
                    match target {
                        Target::All => {
                            self.assignments.span_all = true;
                            self.assignments.span = connected.clone();
                        }
                        Target::Only(v) => {
                            if let Some(bad) = v.iter().find(|n| !self.workers.contains_key(*n)) {
                                let msg = format!("没有名为 {bad} 的屏幕");
                                let _ = writeln!(
                                    conn,
                                    "{{\"ok\":false,\"error\":\"{}\"}}",
                                    serve::jesc(&msg)
                                );
                                let _ = conn.flush();
                                return false;
                            }
                            self.assignments.span_all = false;
                            self.assignments.span = v;
                        }
                    }
                }
                save_assignments(&self.assignments, &self.path);
                self.sync_span();
                let span_out: Vec<String> = self
                    .assignments
                    .span
                    .iter()
                    .map(|n| format!("\"{}\"", serve::jesc(n)))
                    .collect();
                (
                    format!(
                        "{{\"ok\":true,\"span\":[{}],\"span_all\":{}}}",
                        span_out.join(","),
                        self.assignments.span_all
                    ),
                    false,
                )
            }
            Cmd::SoundOwner { owner } => {
                let trimmed = owner.trim();
                self.sound_owner = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("primary") {
                    None
                } else {
                    Some(trimmed.to_string())
                };
                self.sync_audio_owner();
                let cfg = self.sound_owner.clone().unwrap_or_else(|| "primary".into());
                let eff = self.audio_owner.clone().unwrap_or_default();
                (
                    format!(
                        "{{\"ok\":true,\"sound_owner\":\"{}\",\"audio_owner\":\"{}\"}}",
                        serve::jesc(&cfg),
                        serve::jesc(&eff)
                    ),
                    false,
                )
            }
            Cmd::OutputAudio { .. } => (
                r#"{"ok":false,"error":"output_audio 是 supervisor 下发给 worker 的内部命令"}"#.to_string(),
                false,
            ),
            Cmd::Unknown(c) if c == "unassign" => {
                let target = serve::parse_target(&raw_line);
                let connected = self.connected_names();
                let names: Vec<String> = match &target {
                    Target::All => connected.clone(),
                    Target::Only(v) => v.clone(),
                };
                match target {
                    Target::All => self.assignments.screens.clear(),
                    Target::Only(v) => {
                        for n in &v {
                            self.assignments.screens.remove(n);
                        }
                    }
                }
                save_assignments(&self.assignments, &self.path);
                for name in &names {
                    if !self.workers.contains_key(name) {
                        continue;
                    }
                    match self.assignments.resolve(name) {
                        Some(a) => {
                            let line = format!(
                                "{{\"cmd\":\"apply\",\"kind\":\"{}\",\"path\":\"{}\"}}",
                                serve::jesc(&a.kind),
                                serve::jesc(&a.path)
                            );
                            if let Some(w) = self.workers.get(name) {
                                let _ = w.query(&line, APPLY_TIMEOUT);
                            }
                        }
                        None => {
                            // 没有 default 可回退 ⇒ 重启一个空闲 worker（不占表面）
                            self.kill_worker(name, "unassign → 空闲");
                            self.last_spawn.remove(name);
                            self.spawn_worker(name);
                        }
                    }
                }
                let outs: Vec<String> = names
                    .iter()
                    .map(|n| format!("\"{}\"", serve::jesc(n)))
                    .collect();
                (
                    format!("{{\"ok\":true,\"unassigned\":[{}]}}", outs.join(",")),
                    false,
                )
            }
            Cmd::Unknown(c) => (
                format!("{{\"ok\":false,\"error\":\"未知命令 {}\"}}", serve::jesc(&c)),
                false,
            ),
        };
        let _ = writeln!(conn, "{reply}");
        let _ = conn.flush();
        quit
    }
}

/// 组装 supervisor → worker 的频谱广播行。
fn audio_feed_line(
    bands: &[f32; 16],
    left: &[f32; 16],
    right: &[f32; 16],
    generation: u64,
) -> String {
    format!(
        "{{\"cmd\":\"audio_feed\",\"gen\":{generation},\"bands\":{},\"left\":{},\"right\":{}}}",
        serve::f32_array_json(bands),
        serve::f32_array_json(left),
        serve::f32_array_json(right)
    )
}

/// 替换 JSON 对象里已有的字符串字段（找不到就按注入追加）；值自动做 JSON 转义。
fn replace_string_field(json: &str, key: &str, value: &str) -> String {
    let pat = format!("\"{key}\":");
    if let Some(i) = json.find(&pat) {
        let start = i + pat.len();
        let bytes = json.as_bytes();
        let mut j = start;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if bytes.get(j) == Some(&b'"') {
            let qstart = j;
            j += 1;
            let mut esc = false;
            while j < bytes.len() {
                let b = bytes[j];
                if esc {
                    esc = false;
                } else if b == b'\\' {
                    esc = true;
                } else if b == b'"' {
                    let end = j + 1;
                    let mut out = String::with_capacity(json.len() + value.len() + 2);
                    out.push_str(&json[..qstart]);
                    out.push('"');
                    out.push_str(&serve::jesc(value));
                    out.push('"');
                    out.push_str(&json[end..]);
                    return out;
                }
                j += 1;
            }
        }
    }
    inject_fields(
        json.to_string(),
        &[(key, format!("\"{}\"", serve::jesc(value)))],
    )
}

fn inject_fields(obj: String, fields: &[(&str, String)]) -> String {
    let trimmed = obj.trim_end();
    let mut s = trimmed
        .strip_suffix('}')
        .map(|x| x.to_string())
        .unwrap_or_else(|| trimmed.to_string());
    for (k, v) in fields {
        s.push_str(&format!(",\"{}\":{}", serve::jesc(k), v));
    }
    s.push('}');
    s
}

fn replace_num_field(json: &str, key: &str, val: usize) -> String {
    let pat = format!("\"{key}\":");
    if let Some(i) = json.find(&pat) {
        let start = i + pat.len();
        let b = json.as_bytes();
        let mut end = start;
        while end < b.len() && (b[end].is_ascii_digit() || b[end] == b'-') {
            end += 1;
        }
        let mut s = String::with_capacity(json.len() + 4);
        s.push_str(&json[..start]);
        s.push_str(&val.to_string());
        s.push_str(&json[end..]);
        s
    } else {
        inject_fields(json.to_string(), &[(key, val.to_string())])
    }
}

pub fn run(socket_path: &str) -> i32 {
    let mut sup = Supervisor::new();
    if let Some(parent) = Path::new(socket_path).parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                eprintln!("[控制面] 建不了 socket 目录 {}：{e}", parent.display());
                return 1;
            }
        }
        // Only tighten permissions on our own runtime directory (never on an
        // arbitrary path passed in tests/dev); keep the control socket private.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let expected = crate::paths::kernel_socket_path();
            if !parent.as_os_str().is_empty() && Some(parent) == expected.parent() {
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
    }
    let mut server = match serve::Server::start(socket_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[控制面] 起不来：{e}");
            return 1;
        }
    };
    println!("[控制面] 监听 {socket_path}");
    println!(
        "[控制面] 多屏 supervisor：apply / status / pause / resume / set / set-prop / quit（每块输出一个 worker）"
    );
    // 频谱只有这一路采集：环境变量显式打开（WE_AUDIO_SPECTRUM=1 / WE_AUDIO_BANDS=…）
    // 时由 supervisor 起 parec，再广播给所有 worker；worker 以 WE_AUDIO_REMOTE=1 禁止自采。
    we_scene_render::audio::autostart();
    sup.last_refresh = Instant::now() - REFRESH_EVERY;
    sup.tick();
    loop {
        let fd = server.fd();
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let timeout_ms = sup
            .audio_wake_in()
            .map(|d| d.as_millis().clamp(1, 500) as libc::c_int)
            .unwrap_or(500);
        let n = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if n > 0 && pfd.revents & libc::POLLIN != 0 {
            let cmds = server.drain();
            for (c, raw, conn) in cmds {
                if sup.handle_cmd(c, &raw, conn) {
                    println!("[控制面] 收到 quit，退出");
                    let _ = std::fs::remove_file(socket_path);
                    return 0;
                }
            }
        }
        if sup.last_refresh.elapsed() >= REFRESH_EVERY {
            sup.last_refresh = Instant::now();
            sup.tick();
        }
        sup.audio_broadcast_tick();
        sup.publish_events();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join(format!(
                "supervisor-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn assignments_roundtrip_json() {
        let mut a = Assignments::default();
        a.default = Some(Assignment {
            kind: "scene".into(),
            path: "/home/u/Pictures/Wallpapers/2269193950".into(),
        });
        a.screens.insert(
            "DP-1".into(),
            Assignment {
                kind: "video".into(),
                path: "/w/a \"b\".mp4".into(),
            },
        );
        let text = assignments_to_json(&a);
        let parsed = parse_assignments(&text).expect("应能解析");
        assert_eq!(parsed, a);
        assert_eq!(parsed.resolve("DP-1").unwrap().kind, "video");
        assert_eq!(parsed.resolve("HDMI-A-1").unwrap().kind, "scene");
    }

    #[test]
    fn span_assignments_roundtrip() {
        let mut a = Assignments::default();
        a.span_all = true;
        a.span = vec!["DP-1".into(), "HDMI-A-1".into()];
        let text = assignments_to_json(&a);
        let parsed = parse_assignments(&text).expect("span 应能解析");
        assert!(parsed.span_all);
        assert_eq!(parsed.span, a.span);
    }

    #[test]
    fn assignments_file_roundtrip_and_missing() {
        let root = tmpdir("file");
        let p = root.join("screen_assignments.json");
        let mut a = Assignments::default();
        a.default = Some(Assignment {
            kind: "scene".into(),
            path: "/walls/1".into(),
        });
        save_assignments(&a, &p);
        let loaded = parse_assignments(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(loaded, a);
        assert!(parse_assignments("not json").is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn targets_parse_string_and_array() {
        assert_eq!(
            serve::parse_target(r#"{"cmd":"apply","kind":"scene","path":"/x"}"#),
            Target::All
        );
        assert_eq!(
            serve::parse_target(r#"{"cmd":"apply","output":"DP-1"}"#),
            Target::Only(vec!["DP-1".into()])
        );
        assert_eq!(
            serve::parse_target(r#"{"cmd":"apply","outputs":["DP-1","HDMI-A-1"]}"#),
            Target::Only(vec!["DP-1".into(), "HDMI-A-1".into()])
        );
        assert_eq!(
            serve::parse_target(r#"{"cmd":"apply","outputs":"all"}"#),
            Target::All
        );
    }

    #[test]
    fn primary_switch_only_respawns_old_and_new_primary() {
        let run = |names: &[&str]| names.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            primary_switch_respawn(
                Some("HDMI-A-1"),
                Some("DP-1"),
                &run(&["HDMI-A-1", "DP-1", "VGA-1"])
            ),
            vec!["HDMI-A-1".to_string(), "DP-1".to_string()]
        );
        // 旧主屏已拔掉（不在运行列表）⇒ 只重启新主屏
        assert_eq!(
            primary_switch_respawn(Some("HDMI-A-1"), Some("DP-1"), &run(&["DP-1", "VGA-1"])),
            vec!["DP-1".to_string()]
        );
        // 新主屏尚未拉起、旧主屏还在 ⇒ 只重启旧主屏（新主屏随后在 step 4 拉起）
        assert_eq!(
            primary_switch_respawn(Some("HDMI-A-1"), Some("DP-1"), &run(&["HDMI-A-1"])),
            vec!["HDMI-A-1".to_string()]
        );
        // 首次选定主屏（之前 None）不是切换 ⇒ 不动已存在的 worker
        assert!(primary_switch_respawn(None, Some("HDMI-A-1"), &run(&["HDMI-A-1"]))
            .is_empty());
        // 相同只返回一次
        assert_eq!(
            primary_switch_respawn(Some("HDMI-A-1"), Some("HDMI-A-1"), &run(&["HDMI-A-1"])),
            vec!["HDMI-A-1".to_string()]
        );
    }

    #[test]
    fn audio_owner_resolves_specified_screen_and_falls_back_to_primary() {
        let outs: Vec<String> = ["HDMI-A-1", "DP-1", "VGA-1"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // 默认/primary → 主屏
        assert_eq!(
            resolve_audio_owner("primary", Some("HDMI-A-1"), &outs).as_deref(),
            Some("HDMI-A-1")
        );
        assert_eq!(
            resolve_audio_owner("", Some("HDMI-A-1"), &outs).as_deref(),
            Some("HDMI-A-1")
        );
        // 指定的副屏在线 → 副屏；主屏保持静音
        assert_eq!(
            resolve_audio_owner("DP-1", Some("HDMI-A-1"), &outs).as_deref(),
            Some("DP-1")
        );
        // 指定的屏幕断开 → 回退主屏
        assert_eq!(
            resolve_audio_owner("DP-2", Some("HDMI-A-1"), &outs).as_deref(),
            Some("HDMI-A-1")
        );
        // 主屏也没了 → 第一块已连接输出
        assert_eq!(
            resolve_audio_owner("DP-2", Some("HDMI-A-9"), &outs).as_deref(),
            Some("HDMI-A-1")
        );
        assert_eq!(resolve_audio_owner("DP-1", None, &[]), None);
    }

    #[test]
    fn audio_feed_line_roundtrips_through_worker_protocol() {
        let mut bands = [0.0f32; 16];
        let mut left = [0.0f32; 16];
        let mut right = [0.0f32; 16];
        for i in 0..16 {
            bands[i] = (i as f32 + 1.0) / 32.0;
            left[i] = 0.1 * i as f32;
            right[i] = 1.5 - 0.05 * i as f32;
        }
        let line = audio_feed_line(&bands, &left, &right, 77);
        match serve::parse(&line) {
            Cmd::AudioFeed {
                bands: b,
                left: l,
                right: r,
                generation,
            } => {
                assert_eq!(generation, 77);
                for i in 0..16 {
                    assert!((b[i] - bands[i]).abs() < 1e-4);
                    assert!((l[i] - left[i]).abs() < 1e-4);
                    assert!((r[i] - right[i]).abs() < 1e-4);
                }
            }
            other => panic!("广播行不能被 worker 解析：{other:?} ({line})"),
        }
    }

    #[test]
    fn replace_string_field_handles_existing_escaped_and_missing() {
        let obj = r#"{"ok":true,"audio":"old \"quoted\"","audio_sink":"default","screens":[]}"#;
        let s = replace_string_field(obj, "audio", "monitor:x.monitor(live) analyzed=3");
        assert!(s.contains(r#""audio":"monitor:x.monitor(live) analyzed=3""#));
        assert!(s.contains(r#""screens":[]"#));
        assert!(!s.contains("old"));
        let s = replace_string_field(&s, "audio_sink", "a\"b");
        assert!(s.contains(r#""audio_sink":"a\"b""#), "{s}");
        let s = replace_string_field(r#"{"ok":true}"#, "audio", "x");
        assert!(s.contains(r#""audio":"x""#), "{s}");
    }

    #[test]
    fn status_helpers_inject_and_replace() {
        let obj = r#"{"ok":true,"kind":"scene","path":"/x","outputs":1}"#;
        let s = replace_num_field(obj, "outputs", 2);
        assert!(s.contains(r#""outputs":2"#));
        let injected = inject_fields(
            s,
            &[("screens", "[{\"name\":\"DP-1\"}]".to_string())],
        );
        assert!(serve::bool_field(&injected, "ok"));
        assert!(injected.contains("\"screens\":[{\"name\":\"DP-1\"}]"));
    }
    #[test]
    fn subscribe_replies_ack_then_pushes_status_events() {
        let d = tmpdir("subscribe");
        let mut sup = Supervisor::new_at(d.join("assignments.json"), d.join("workers"));
        let (server, client) = UnixStream::pair().unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let quit = sup.handle_cmd(
            Cmd::Subscribe {
                events: vec!["status".into()],
            },
            r#"{"cmd":"subscribe","events":["status"]}"#,
            server,
        );
        assert!(!quit, "subscribe 不应触发退出");
        let mut reader = BufReader::new(client.try_clone().unwrap());
        let mut ack = String::new();
        reader.read_line(&mut ack).unwrap();
        assert!(serve::bool_field(&ack, "ok"), "首行应是 ok ack：{ack}");
        assert!(ack.contains("\"interval_ms\":1000"), "{ack}");
        let mut ev = String::new();
        reader.read_line(&mut ev).unwrap();
        let (event, seq) = we_protocol::parse_event_header(&ev).expect("第二行应是事件信封");
        assert_eq!(event, "status");
        assert_eq!(seq, 1);
        let data = we_protocol::event_data(&ev).expect("事件应带 data");
        assert!(serve::bool_field(&data, "ok"), "data 应是 status JSON：{data}");
        assert_eq!(sup.subscribers.len(), 1);

        sup.last_event = Instant::now() - EVENT_INTERVAL;
        sup.publish_events();
        let mut ev2 = String::new();
        reader.read_line(&mut ev2).unwrap();
        let (event2, seq2) = we_protocol::parse_event_header(&ev2).expect("周期事件");
        assert_eq!(event2, "status");
        assert_eq!(seq2, 2);

        // 不支持的事件要如实拒绝
        let (s2, c2) = UnixStream::pair().unwrap();
        sup.handle_cmd(
            Cmd::Subscribe {
                events: vec!["bogus".into()],
            },
            "",
            s2,
        );
        let mut bad = String::new();
        BufReader::new(c2).read_line(&mut bad).unwrap();
        assert!(!serve::bool_field(&bad, "ok"), "未知事件应拒绝：{bad}");
        let _ = std::fs::remove_dir_all(d);
    }
}
