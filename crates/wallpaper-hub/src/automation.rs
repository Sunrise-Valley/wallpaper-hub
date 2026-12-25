// SPDX-License-Identifier: LicenseRef-MIT-NC
//!
//! 自动化：播放列表、配置档、情景模式（Smart Scenes）。
//!
//! 数据独立存放在 `$XDG_DATA_HOME/wallpaper-hub/automation.json`。调度由 Hub 常驻
//! 事件循环每秒 tick 一次：切换播放列表当前项、按条件应用配置档/播放列表。内核仍只
//! 负责接收 apply/unassign/set 等控制命令，不感知这些高级概念。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const STATE_VERSION: u32 = 1;
pub const ALL_DAYS_MASK: u8 = 0x7f;
pub const DEFAULT_INTERVAL_SECS: u64 = 300;
pub const MIN_INTERVAL_SECS: u64 = 5;
pub const NUMBER_DAYS: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];

pub fn state_path() -> PathBuf {
    crate::paths::data_dir().join("automation.json")
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

static ID_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub fn new_id(prefix: &str) -> String {
    let ms = now_ms();
    let seq = ID_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{prefix}-{ms}-{seq}")
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlaylistMode {
    /// 顺序播放一遍后停止。
    Sequential,
    /// 循环播放。
    Loop,
    /// 随机（尽量避免连续重复）。
    Shuffle,
}

impl Default for PlaylistMode {
    fn default() -> Self {
        Self::Loop
    }
}

impl PlaylistMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Sequential => "顺序（播完停）",
            Self::Loop => "循环",
            Self::Shuffle => "随机",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Sequential => Self::Loop,
            Self::Loop => Self::Shuffle,
            Self::Shuffle => Self::Sequential,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub items: Vec<String>,
    pub mode: PlaylistMode,
    pub interval_secs: u64,
}

impl Playlist {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: new_id("pl"),
            name: name.into(),
            items: Vec::new(),
            mode: PlaylistMode::default(),
            interval_secs: DEFAULT_INTERVAL_SECS,
        }
    }

    /// 下一项在 items 里的下标；None = 不继续（空列表 / 顺序模式已到末尾）。
    /// `current` = 当前下标（None = 尚未开始）；`rng` 只给随机模式用，测试可注入。
    pub fn next_index(&self, current: Option<usize>, rng: u64) -> Option<usize> {
        let len = self.items.len();
        if len == 0 {
            return None;
        }
        match self.mode {
            PlaylistMode::Sequential => match current {
                None => Some(0),
                Some(i) if i + 1 < len => Some(i + 1),
                _ => None,
            },
            PlaylistMode::Loop => match current {
                None => Some(0),
                Some(i) => Some((i + 1) % len),
            },
            PlaylistMode::Shuffle => {
                if len == 1 {
                    return Some(0);
                }
                match current {
                    None => Some((rng as usize) % len),
                    Some(i) => {
                        // 从其余 len-1 项里选一项，避免连续重复
                        let step = 1 + (rng % (len as u64 - 1)) as usize;
                        Some((i + step) % len)
                    }
                }
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    Wallpaper { id: String },
    /// 值只用于展示/校验。
    Playlist { id: String },
}

impl Source {
    pub fn playlist_id(&self) -> Option<&str> {
        match self {
            Self::Playlist { id } => Some(id),
            Self::Wallpaper { .. } => None,
        }
    }

    pub fn wallpaper_id(&self) -> Option<&str> {
        match self {
            Self::Wallpaper { id } => Some(id),
            Self::Playlist { .. } => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub default_source: Option<Source>,
    pub screens: BTreeMap<String, Source>,
}

impl Profile {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: new_id("pf"),
            name: name.into(),
            default_source: None,
            screens: BTreeMap::new(),
        }
    }

    /// 某块屏幕在该配置档里的源（显式覆盖优先，否则 default）。
    pub fn resolve(&self, screen: &str) -> Option<&Source> {
        self.screens.get(screen).or(self.default_source.as_ref())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PowerCond {
    Any,
    Ac,
    Battery,
}

impl PowerCond {
    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "任意电源",
            Self::Ac => "外接电源",
            Self::Battery => "电池供电",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Any => Self::Ac,
            Self::Ac => Self::Battery,
            Self::Battery => Self::Any,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DaylightCond {
    #[default]
    Any,
    Day,
    Night,
}

impl DaylightCond {
    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "日出日落：任意",
            Self::Day => "日出日落：白天",
            Self::Night => "日出日落：夜晚",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Any => Self::Day,
            Self::Day => Self::Night,
            Self::Night => Self::Any,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemeCond {
    #[default]
    Any,
    Light,
    Dark,
}

impl ThemeCond {
    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "深浅色：任意",
            Self::Light => "深浅色：浅色",
            Self::Dark => "深浅色：深色",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Any => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::Any,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeState {
    Light,
    Dark,
}

/// 本地日出/日落结果（本地分钟数）；极昼/极夜单独表示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SunTimes {
    Normal { sunrise: u16, sunset: u16 },
    PolarDay,
    PolarNight,
}

impl SunTimes {
    /// 当前本地分钟是否处于白天（[sunrise, sunset)）。
    pub fn is_daytime(self, minute: u16) -> bool {
        match self {
            Self::PolarDay => true,
            Self::PolarNight => false,
            Self::Normal { sunrise, sunset } => time_matches(sunrise, sunset, minute),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SmartConditions {
    /// 本地时间分钟数 [0, 1440)；与 end_minute 组成左闭右开区间。
    pub start_minute: u16,
    /// 本地时间分钟数 (0, 1440]，默认 1440 = 24:00。
    pub end_minute: u16,
    /// bit0=周一 … bit6=周日；0x7f = 每天。
    pub days_mask: u8,
    pub power: PowerCond,
    /// None = 任意显示器集合；Some = 必须与该集合（顺序无关）完全一致。
    pub outputs: Option<Vec<String>>,
    /// 日出/日落后的昼夜条件（需要 AutomationState 里配置经纬度；未配置时不会命中）。
    #[serde(default)]
    pub daylight: DaylightCond,
    /// 系统外观深浅色（XDG Desktop Portal color-scheme；读不到时不会命中）。
    #[serde(default)]
    pub theme: ThemeCond,
}

impl Default for SmartConditions {
    fn default() -> Self {
        Self {
            start_minute: 0,
            end_minute: 1440,
            days_mask: ALL_DAYS_MASK,
            power: PowerCond::Any,
            outputs: None,
            daylight: DaylightCond::Any,
            theme: ThemeCond::Any,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SmartAction {
    Profile { id: String },
    Playlist { id: String },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SmartScene {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub conditions: SmartConditions,
    pub action: SmartAction,
}

impl SmartScene {
    pub fn new(name: impl Into<String>, action: SmartAction) -> Self {
        Self {
            id: new_id("sc"),
            name: name.into(),
            enabled: true,
            conditions: SmartConditions::default(),
            action,
        }
    }

    pub fn matches(&self, ctx: &SceneContext) -> bool {
        if !self.enabled {
            return false;
        }
        time_matches(
            self.conditions.start_minute,
            self.conditions.end_minute,
            ctx.minute_of_day,
        ) && day_matches(self.conditions.days_mask, ctx.weekday_mon0)
            && power_matches(self.conditions.power, ctx.power)
            && outputs_match(self.conditions.outputs.as_deref(), &ctx.outputs)
            && daylight_matches(self.conditions.daylight, ctx.sun_times, ctx.minute_of_day)
            && theme_matches(self.conditions.theme, ctx.theme)
    }
}

pub fn time_matches(start_minute: u16, end_minute: u16, minute: u16) -> bool {
    let t = minute % 1440;
    let start = start_minute.min(1439);
    let end = end_minute.min(1440);
    if start == end {
        return t == start;
    }
    if start < end {
        t >= start && t < end
    } else {
        t >= start || t < end
    }
}

pub fn day_matches(days_mask: u8, weekday_mon0: u8) -> bool {
    days_mask & (1u8 << weekday_mon0.min(6)) != 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerState {
    Ac,
    Battery,
}

pub fn power_matches(cond: PowerCond, state: Option<PowerState>) -> bool {
    match cond {
        PowerCond::Any => true,
        PowerCond::Ac => state == Some(PowerState::Ac),
        PowerCond::Battery => state == Some(PowerState::Battery),
    }
}

pub fn daylight_matches(cond: DaylightCond, sun: Option<SunTimes>, minute: u16) -> bool {
    match cond {
        DaylightCond::Any => true,
        DaylightCond::Day => sun.is_some_and(|s| s.is_daytime(minute)),
        DaylightCond::Night => sun.is_some_and(|s| !s.is_daytime(minute)),
    }
}

pub fn theme_matches(cond: ThemeCond, theme: Option<ThemeState>) -> bool {
    match cond {
        ThemeCond::Any => true,
        ThemeCond::Light => theme == Some(ThemeState::Light),
        ThemeCond::Dark => theme == Some(ThemeState::Dark),
    }
}

pub fn outputs_match(req: Option<&[String]>, current: &[String]) -> bool {
    let Some(req) = req else {
        return true;
    };
    let mut a: Vec<String> = req.iter().map(|s| s.trim().to_string()).collect();
    let mut b: Vec<String> = current.iter().map(|s| s.trim().to_string()).collect();
    a.sort();
    b.sort();
    a == b
}

#[derive(Clone, Debug, Default)]
pub struct SceneContext {
    pub minute_of_day: u16,
    pub weekday_mon0: u8,
    pub power: Option<PowerState>,
    pub outputs: Vec<String>,
    /// 今日日出/日落（由配置的经纬度离线计算；未配置 = None）。
    pub sun_times: Option<SunTimes>,
    /// 当前系统深浅色（读不到 = None）。
    pub theme: Option<ThemeState>,
}

/// 返回第一条启用的、条件匹配的规则（列表顺序 = 优先级）。
pub fn matching_scene<'a>(
    scenes: &'a [SmartScene],
    ctx: &SceneContext,
) -> Option<&'a SmartScene> {
    scenes.iter().find(|s| s.matches(ctx))
}

/// 本地时间（分钟、周一=0 的星期）。
pub fn local_now() -> (u16, u8) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as libc::time_t)
        .unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if !ok {
        return (0, 0);
    }
    let minute = ((tm.tm_hour.max(0) as u16) * 60 + tm.tm_min.max(0) as u16).min(1439);
    let weekday = ((tm.tm_wday + 6).rem_euclid(7)) as u8; // tm_wday: 0=Sun → Monday=0
    (minute, weekday)
}

/// 本地日期信息：`(本地分钟, 周一=0 星期, 年内第几天 1..=366, UTC 偏移分钟)`。
fn local_date_info() -> Option<(u16, u8, u16, i32)> {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as libc::time_t)
        .unwrap_or(0);
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&secs, &mut tm).is_null() };
    if !ok {
        return None;
    }
    let minute = ((tm.tm_hour.max(0) as u16) * 60 + tm.tm_min.max(0) as u16).min(1439);
    let weekday = ((tm.tm_wday + 6).rem_euclid(7)) as u8;
    let day_of_year = (tm.tm_yday.max(0) as u16 + 1).min(366);
    let tz_offset_minutes = (tm.tm_gmtoff / 60) as i32;
    Some((minute, weekday, day_of_year, tz_offset_minutes))
}

pub fn valid_coordinates(lat: f64, lon: f64) -> bool {
    lat.is_finite() && lon.is_finite() && (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)
}

/// NOAA 简化太阳位置公式：给定纬度/经度（东经为正）、年内第几天和本地 UTC 偏移，
/// 返回本地时间分钟表示的日出/日落；极昼/极夜返回对应枚举。
pub fn sun_times_for_day(lat: f64, lon: f64, day_of_year: u16, tz_offset_minutes: i32) -> SunTimes {
    let doy = (day_of_year.max(1) as f64) - 1.0;
    let gamma = 2.0 * std::f64::consts::PI / 365.0 * (doy + 0.5);
    let eqtime = 229.18
        * (0.000075 + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let decl = 0.006918
        - 0.399912 * gamma.cos()
        + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();
    let lat_r = lat.clamp(-89.9, 89.9).to_radians();
    let zenith = 90.833_f64.to_radians();
    let cos_ha = zenith.cos() / (lat_r.cos() * decl.cos()) - lat_r.tan() * decl.tan();
    if cos_ha > 1.0 {
        return SunTimes::PolarNight;
    }
    if cos_ha < -1.0 {
        return SunTimes::PolarDay;
    }
    let ha_deg = cos_ha.clamp(-1.0, 1.0).acos().to_degrees();
    let to_local = |utc_min: f64| -> u16 {
        (((utc_min + tz_offset_minutes as f64).round() as i64).rem_euclid(1440)) as u16
    };
    SunTimes::Normal {
        sunrise: to_local(720.0 - 4.0 * (lon + ha_deg) - eqtime),
        sunset: to_local(720.0 - 4.0 * (lon - ha_deg) - eqtime),
    }
}

/// 用当前本地日期计算今天的日出/日落；未配置有效经纬度或取不到本地时间时 None。
pub fn sun_times_today(lat: Option<f64>, lon: Option<f64>) -> Option<SunTimes> {
    let (lat, lon) = (lat?, lon?);
    if !valid_coordinates(lat, lon) {
        return None;
    }
    let (_, _, day_of_year, tz_offset_minutes) = local_date_info()?;
    Some(sun_times_for_day(lat, lon, day_of_year, tz_offset_minutes))
}

/// 读取系统深浅色：XDG Desktop Portal `org.freedesktop.appearance color-scheme`
/// （1=dark，2=light，0=未指定）。阻塞调用设 300ms 超时；没有 portal/D-Bus 时返回 None。
pub fn read_system_theme() -> Option<ThemeState> {
    let conn = zbus::blocking::connection::Builder::session()
        .ok()?
        .method_timeout(Duration::from_millis(300))
        .build()
        .ok()?;
    let reply = conn
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            "Read",
            &("org.freedesktop.appearance", "color-scheme"),
        )
        .ok()?;
    let value: zbus::zvariant::OwnedValue = reply.body().deserialize().ok()?;
    let mut value: zbus::zvariant::Value<'_> = value.into();
    loop {
        match value {
            zbus::zvariant::Value::Value(inner) => value = *inner,
            zbus::zvariant::Value::U32(1) => return Some(ThemeState::Dark),
            zbus::zvariant::Value::U32(2) => return Some(ThemeState::Light),
            _ => return None,
        }
    }
}

/// 读取当前电源状态（sysfs 尽力而为）。无电池/无法判断时返回 None。
pub fn read_power_state() -> Option<PowerState> {
    read_power_state_from(Path::new("/sys/class/power_supply"))
}

fn read_power_state_from(dir: &Path) -> Option<PowerState> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut saw_battery = false;
    let mut discharging = false;
    let mut charging = false;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_uppercase();
        let path = entry.path();
        if name.starts_with("AC") || name.starts_with("ADP") || name.starts_with("MAINS") {
            if let Ok(v) = std::fs::read_to_string(path.join("online")) {
                match v.trim() {
                    "1" => return Some(PowerState::Ac),
                    "0" => {}
                    _ => {}
                }
            }
        } else if name.starts_with("BAT") {
            saw_battery = true;
            if let Ok(v) = std::fs::read_to_string(path.join("status")) {
                match v.trim() {
                    "Discharging" => discharging = true,
                    "Charging" | "Full" => charging = true,
                    _ => {}
                }
            }
        }
    }
    if saw_battery {
        if charging && !discharging {
            Some(PowerState::Ac)
        } else {
            Some(PowerState::Battery)
        }
    } else {
        // 台式机常见只有 AC 或什么都没有；有 AC 且在线时会提前返回。
        None
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlaylistCursor {
    pub playlist_id: String,
    pub index: usize,
    pub next_at_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AutomationState {
    pub version: u32,
    pub playlists: Vec<Playlist>,
    pub profiles: Vec<Profile>,
    pub scenes: Vec<SmartScene>,
    pub smart_enabled: bool,
    /// 当前匹配到的情景规则 id（仅用于检测规则切换，不重复应用）。
    pub active_scene_match: Option<String>,
    pub active_profile: Option<String>,
    pub default_source: Option<Source>,
    pub screen_sources: BTreeMap<String, Source>,
    /// 每块屏幕当前播放列表游标（key = 输出名）。
    pub cursors: BTreeMap<String, PlaylistCursor>,
    /// 应用配置档时已按屏幕应用过的输出名（新接入的屏幕会补应用）。
    pub profile_applied_screens: Vec<String>,
    /// Smart Scenes 日出日落条件使用的纬度/经度（东经为正）；None = 未设置。
    #[serde(default)]
    pub latitude: Option<f64>,
    #[serde(default)]
    pub longitude: Option<f64>,
}

impl Default for AutomationState {
    fn default() -> Self {
        Self {
            version: STATE_VERSION,
            playlists: Vec::new(),
            profiles: Vec::new(),
            scenes: Vec::new(),
            smart_enabled: true,
            active_scene_match: None,
            active_profile: None,
            default_source: None,
            screen_sources: BTreeMap::new(),
            cursors: BTreeMap::new(),
            profile_applied_screens: Vec::new(),
            latitude: None,
            longitude: None,
        }
    }
}

impl AutomationState {
    pub fn load(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(mut s) => {
                s.version = STATE_VERSION;
                s.normalize();
                s
            }
            Err(e) => {
                eprintln!("[自动化] 读取 {} 失败（{e}），使用空配置", path.display());
                Self::default()
            }
        }
    }

    pub fn save(&self, path: &Path) {
        if let Some(dir) = path.parent() {
            if let Err(e) = std::fs::create_dir_all(dir) {
                eprintln!("[自动化] 建不了目录 {}：{e}", dir.display());
                return;
            }
        }
        let tmp = path.with_file_name(format!(
            ".automation.json.tmp.{}",
            std::process::id()
        ));
        let body = match serde_json::to_string_pretty(self) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[自动化] 序列化失败：{e}");
                return;
            }
        };
        let res = (|| -> std::io::Result<()> {
            let mut f = std::fs::File::create(&tmp)?;
            use std::io::Write;
            f.write_all(body.as_bytes())?;
            f.write_all(b"\n")?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&tmp, path)
        })();
        if let Err(e) = res {
            let _ = std::fs::remove_file(&tmp);
            eprintln!("[自动化] 写不了 {}：{e}", path.display());
        }
    }

    pub fn normalize(&mut self) {
        // 清理空/重复 id，丢弃指向不存在列表的游标 / 配置档引用
        let playlist_ids: std::collections::BTreeSet<String> =
            self.playlists.iter().map(|p| p.id.clone()).collect();
        for p in &mut self.playlists {
            p.interval_secs = p.interval_secs.max(MIN_INTERVAL_SECS);
            p.items.retain(|id| !id.trim().is_empty());
            p.items.dedup();
        }
        self.cursors.retain(|_, c| playlist_ids.contains(&c.playlist_id));
        for c in self.cursors.values_mut() {
            if let Some(p) = self.playlists.iter().find(|p| p.id == c.playlist_id) {
                if c.index >= p.items.len() {
                    c.index = p.items.len().saturating_sub(1);
                }
            }
        }
        self.screen_sources
            .retain(|_, s| s.playlist_id().map_or(true, |id| playlist_ids.contains(id)));
        if let Some(Source::Playlist { id }) = &self.default_source {
            if !playlist_ids.contains(id) {
                self.default_source = None;
            }
        }
        for p in &mut self.profiles {
            p.screens
                .retain(|_, s| s.playlist_id().map_or(true, |id| playlist_ids.contains(id)));
            if let Some(Source::Playlist { id }) = &p.default_source {
                if !playlist_ids.contains(id) {
                    p.default_source = None;
                }
            }
        }
        let profile_ids: std::collections::BTreeSet<String> =
            self.profiles.iter().map(|p| p.id.clone()).collect();
        self.scenes.retain(|s| match &s.action {
            SmartAction::Profile { id } => profile_ids.contains(id),
            SmartAction::Playlist { id } => playlist_ids.contains(id),
        });
        if let Some(id) = &self.active_profile {
            if !profile_ids.contains(id) {
                self.active_profile = None;
            }
        }
        self.profile_applied_screens.sort();
        self.profile_applied_screens.dedup();
        if self.latitude.is_some_and(|v| !v.is_finite() || !(-90.0..=90.0).contains(&v)) {
            self.latitude = None;
        }
        if self.longitude.is_some_and(|v| !v.is_finite() || !(-180.0..=180.0).contains(&v)) {
            self.longitude = None;
        }
    }

    pub fn playlist(&self, id: &str) -> Option<&Playlist> {
        self.playlists.iter().find(|p| p.id == id)
    }

    pub fn playlist_mut(&mut self, id: &str) -> Option<&mut Playlist> {
        self.playlists.iter_mut().find(|p| p.id == id)
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn profile_mut(&mut self, id: &str) -> Option<&mut Profile> {
        self.profiles.iter_mut().find(|p| p.id == id)
    }

    pub fn delete_playlist(&mut self, id: &str) {
        self.playlists.retain(|p| p.id != id);
        self.normalize();
    }

    pub fn delete_profile(&mut self, id: &str) {
        self.profiles.retain(|p| p.id != id);
        if self.active_profile.as_deref() == Some(id) {
            self.active_profile = None;
        }
        self.normalize();
    }

    pub fn resolve_source(&self, screen: &str) -> Option<&Source> {
        self.screen_sources
            .get(screen)
            .or(self.default_source.as_ref())
    }

    /// 把播放列表设为所有屏幕的默认源（立即清掉逐屏覆盖和游标）。
    pub fn activate_playlist_all(&mut self, playlist_id: &str) {
        self.active_profile = None;
        self.default_source = Some(Source::Playlist {
            id: playlist_id.to_string(),
        });
        self.screen_sources.clear();
        self.cursors.clear();
        self.profile_applied_screens.clear();
    }

    /// 把播放列表绑定到一块屏幕（其他屏幕不受影响）。
    pub fn activate_playlist_screen(&mut self, playlist_id: &str, screen: &str) {
        self.active_profile = None;
        self.screen_sources.insert(
            screen.to_string(),
            Source::Playlist {
                id: playlist_id.to_string(),
            },
        );
        self.cursors.remove(screen);
        self.profile_applied_screens.retain(|s| s != screen);
    }

    /// 应用到全部屏幕时清除播放列表路线（手动壁纸接管）。
    pub fn clear_playlist_automation(&mut self) {
        self.active_profile = None;
        self.default_source = None;
        self.screen_sources.clear();
        self.cursors.clear();
        self.profile_applied_screens.clear();
    }

    /// 某块屏幕手动换壁纸：只解除该屏的播放列表源；如果默认源是播放列表，
    /// 记录一个静态覆盖防止默认播放列表下一拍又把它换掉。
    pub fn manual_wallpaper_for_screen(&mut self, screen: &str, wallpaper_id: &str) {
        // 只在该屏幕当前确实受播放列表自动控制时才写覆盖，避免无限增长。
        let controlled = self
            .resolve_source(screen)
            .is_some_and(|s| matches!(s, Source::Playlist { .. }));
        if controlled {
            self.screen_sources.insert(
                screen.to_string(),
                Source::Wallpaper {
                    id: wallpaper_id.to_string(),
                },
            );
        }
        self.cursors.remove(screen);
        self.active_profile = None;
        self.profile_applied_screens.retain(|s| s != screen);
    }

    pub fn next_playlist_index(
        &self,
        playlist: &Playlist,
        current: Option<usize>,
        rng: u64,
    ) -> Option<usize> {
        playlist.next_index(current, rng)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/test-tmp")
            .join(format!(
                "automation-{tag}-{}-{}",
                std::process::id(),
                now_ms()
            ));
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn state_roundtrip_and_normalize() {
        let root = tmpdir("roundtrip");
        let path = root.join("automation.json");
        let mut s = AutomationState::default();
        let mut pl = Playlist::new("测试列表");
        pl.items = vec!["100".into(), "200".into()];
        pl.interval_secs = 1; // 会被 clamp 到 MIN
        let pid = pl.id.clone();
        s.playlists.push(pl);
        s.cursors.insert(
            "DP-1".into(),
            PlaylistCursor {
                playlist_id: pid.clone(),
                index: 9,
                next_at_ms: 123,
            },
        );
        s.default_source = Some(Source::Playlist { id: pid.clone() });
        s.screen_sources.insert(
            "HDMI-A-1".into(),
            Source::Playlist { id: "missing".into() },
        );
        s.save(&path);
        let loaded = AutomationState::load(&path);
        assert_eq!(loaded.playlists.len(), 1);
        assert_eq!(loaded.playlists[0].interval_secs, MIN_INTERVAL_SECS);
        assert_eq!(loaded.cursors["DP-1"].index, 1, "越界游标应夹到末尾");
        assert!(!loaded.screen_sources.contains_key("HDMI-A-1"));
        assert_eq!(loaded.default_source, Some(Source::Playlist { id: pid }));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn playlist_next_index_modes() {
        let mut p = Playlist::new("p");
        p.items = vec!["a".into(), "b".into(), "c".into()];
        p.mode = PlaylistMode::Sequential;
        assert_eq!(p.next_index(None, 0), Some(0));
        assert_eq!(p.next_index(Some(0), 0), Some(1));
        assert_eq!(p.next_index(Some(2), 0), None);
        p.mode = PlaylistMode::Loop;
        assert_eq!(p.next_index(Some(2), 0), Some(0));
        p.mode = PlaylistMode::Shuffle;
        for i in 0..20 {
            let n = p.next_index(Some(1), i).unwrap();
            assert!(n != 1 && n < 3, "随机模式不应连续重复: {n}");
        }
        assert_eq!(p.next_index(None, 4), Some(1));
    }

    #[test]
    fn smart_scene_matching_conditions_and_priority() {
        let mut ctx = SceneContext {
            minute_of_day: 9 * 60,
            weekday_mon0: 0, // 周一
            power: Some(PowerState::Ac),
            outputs: vec!["DP-1".into(), "HDMI-A-1".into()],
            sun_times: None,
            theme: None,
        };
        let mut a = SmartScene::new(
            "工作",
            SmartAction::Playlist {
                id: "pl-1".into(),
            },
        );
        a.conditions = SmartConditions {
            start_minute: 8 * 60,
            end_minute: 18 * 60,
            days_mask: 0b0_0000_0001, // 周一
            power: PowerCond::Ac,
            outputs: Some(vec!["HDMI-A-1".into(), "DP-1".into()]),
            daylight: DaylightCond::Any,
            theme: ThemeCond::Any,
        };
        let mut b = SmartScene::new(
            "夜间",
            SmartAction::Playlist {
                id: "pl-2".into(),
            },
        );
        b.conditions = SmartConditions {
            start_minute: 18 * 60,
            end_minute: 8 * 60, // 跨午夜
            days_mask: ALL_DAYS_MASK,
            power: PowerCond::Any,
            outputs: None,
            daylight: DaylightCond::Any,
            theme: ThemeCond::Any,
        };
        assert!(a.matches(&ctx));
        assert!(!b.matches(&ctx));
        assert_eq!(matching_scene(&[a.clone(), b.clone()], &ctx).unwrap().name, "工作");
        // 关掉第一条后仍是第一条匹配；都不匹配时 None
        let mut off = a.clone();
        off.enabled = false;
        assert!(matching_scene(&[off, b.clone()], &ctx).is_none());
        // 跨午夜：23:30 与 02:00 匹配，12:00 不匹配
        ctx.minute_of_day = 23 * 60 + 30;
        assert!(b.matches(&ctx));
        ctx.minute_of_day = 2 * 60;
        assert!(b.matches(&ctx));
        ctx.minute_of_day = 12 * 60;
        assert!(!b.matches(&ctx));
        // 电源/显示器不匹配
        ctx.minute_of_day = 9 * 60;
        ctx.power = Some(PowerState::Battery);
        assert!(!a.matches(&ctx));
        ctx.power = Some(PowerState::Ac);
        ctx.outputs.pop();
        assert!(!a.matches(&ctx));
    }

    #[test]
    fn time_and_day_edge_cases() {
        assert!(time_matches(0, 1440, 0));
        assert!(time_matches(0, 1440, 1439));
        assert!(!time_matches(8 * 60, 18 * 60, 18 * 60), "右端点不包含");
        assert!(time_matches(22 * 60, 6 * 60, 23 * 60));
        assert!(time_matches(22 * 60, 6 * 60, 0));
        assert!(!time_matches(22 * 60, 6 * 60, 12 * 60));
        assert!(time_matches(12 * 60, 12 * 60, 12 * 60));
        assert!(day_matches(ALL_DAYS_MASK, 6));
        assert!(day_matches(1, 0));
        assert!(!day_matches(1, 1));
    }

    #[test]
    fn sun_times_equinox_beijing_and_polar() {
        // 春分赤道（UTC）：日出 ~06:00、日落 ~18:00
        match sun_times_for_day(0.0, 0.0, 80, 0) {
            SunTimes::Normal { sunrise, sunset } => {
                assert!((330..=390).contains(&sunrise), "equinox sunrise={sunrise}");
                assert!((1050..=1110).contains(&sunset), "equinox sunset={sunset}");
                assert!(sunrise < sunset);
            }
            other => panic!("expected normal sun times, got {other:?}"),
        }
        // 北京夏至（UTC+8）：日照约 04:45–19:45
        match sun_times_for_day(39.9, 116.4, 172, 8 * 60) {
            SunTimes::Normal { sunrise, sunset } => {
                assert!((250..=330).contains(&sunrise), "beijing sunrise={sunrise}");
                assert!((1130..=1220).contains(&sunset), "beijing sunset={sunset}");
            }
            other => panic!("expected normal sun times, got {other:?}"),
        }
        assert_eq!(sun_times_for_day(80.0, 0.0, 172, 0), SunTimes::PolarDay);
        assert_eq!(sun_times_for_day(80.0, 0.0, 355, 0), SunTimes::PolarNight);
        assert!(!valid_coordinates(91.0, 0.0));
        assert!(!valid_coordinates(0.0, 181.0));
        assert!(valid_coordinates(-33.9, 151.2));
    }

    #[test]
    fn daylight_and_theme_conditions_match() {
        let sun = SunTimes::Normal {
            sunrise: 6 * 60,
            sunset: 18 * 60,
        };
        assert!(daylight_matches(DaylightCond::Any, None, 0));
        assert!(daylight_matches(DaylightCond::Day, Some(sun), 12 * 60));
        assert!(!daylight_matches(DaylightCond::Day, Some(sun), 20 * 60));
        assert!(daylight_matches(DaylightCond::Night, Some(sun), 20 * 60));
        assert!(!daylight_matches(DaylightCond::Night, Some(sun), 12 * 60));
        assert!(!daylight_matches(DaylightCond::Day, None, 12 * 60));
        assert!(daylight_matches(DaylightCond::Day, Some(SunTimes::PolarDay), 0));
        assert!(!daylight_matches(DaylightCond::Day, Some(SunTimes::PolarNight), 12 * 60));

        assert!(theme_matches(ThemeCond::Any, None));
        assert!(theme_matches(ThemeCond::Dark, Some(ThemeState::Dark)));
        assert!(!theme_matches(ThemeCond::Dark, Some(ThemeState::Light)));
        assert!(!theme_matches(ThemeCond::Light, None));

        let mut scene = SmartScene::new(
            "night-dark",
            SmartAction::Playlist {
                id: "pl".into(),
            },
        );
        scene.conditions.daylight = DaylightCond::Night;
        scene.conditions.theme = ThemeCond::Dark;
        let mut ctx = SceneContext {
            minute_of_day: 21 * 60,
            weekday_mon0: 0,
            power: None,
            outputs: Vec::new(),
            sun_times: Some(sun),
            theme: Some(ThemeState::Dark),
        };
        assert!(scene.matches(&ctx));
        ctx.minute_of_day = 12 * 60;
        assert!(!scene.matches(&ctx), "白天不满足 Night");
        ctx.minute_of_day = 21 * 60;
        ctx.theme = Some(ThemeState::Light);
        assert!(!scene.matches(&ctx), "浅色不满足 Dark");
        ctx.theme = None;
        assert!(!scene.matches(&ctx), "读不到系统外观时 Dark 不命中");
    }

    /// 真桌面会话测试（默认忽略）：验证 XDG Portal color-scheme 能读到 light/dark。
    #[test]
    #[ignore = "reads the session D-Bus portal; depends on the desktop environment"]
    fn manual_portal_theme_e2e() {
        let theme = read_system_theme();
        eprintln!("[e2e] portal color-scheme => {theme:?}");
        assert!(theme.is_some(), "当前会话应能读到 color-scheme（深色或浅色）");
    }

    #[test]
    fn legacy_smart_conditions_default_new_fields() {
        let old = r#"{"start_minute":480,"end_minute":1080,"days_mask":127,"power":"ac","outputs":null}"#;
        let c: SmartConditions = serde_json::from_str(old).expect("旧 automation.json 应能读取");
        assert_eq!(c.daylight, DaylightCond::Any);
        assert_eq!(c.theme, ThemeCond::Any);
        assert_eq!(c.power, PowerCond::Ac);

        // 旧版 AutomationState 没有 latitude/longitude 字段：缺省应为 None。
        let mut v = serde_json::to_value(AutomationState::default()).unwrap();
        let obj = v.as_object_mut().unwrap();
        obj.remove("latitude");
        obj.remove("longitude");
        let state: AutomationState = serde_json::from_value(v).unwrap();
        assert_eq!(state.latitude, None);
        assert_eq!(state.longitude, None);

        // 越界坐标在 normalize 时清空。
        let mut bad = AutomationState::default();
        bad.latitude = Some(120.0);
        bad.longitude = Some(200.0);
        bad.normalize();
        assert_eq!(bad.latitude, None);
        assert_eq!(bad.longitude, None);
    }

    #[test]
    fn delete_and_manual_override_cleanup() {
        let mut s = AutomationState::default();
        let mut pl = Playlist::new("p");
        pl.items = vec!["1".into(), "2".into()];
        let pid = pl.id.clone();
        s.playlists.push(pl);
        s.activate_playlist_all(&pid);
        assert_eq!(
            s.resolve_source("DP-1"),
            Some(&Source::Playlist { id: pid.clone() })
        );
        s.manual_wallpaper_for_screen("DP-1", "99");
        assert_eq!(
            s.resolve_source("DP-1"),
            Some(&Source::Wallpaper { id: "99".into() })
        );
        s.delete_playlist(&pid);
        assert!(s.default_source.is_none());
        assert!(s.cursors.is_empty());
    }

    #[test]
    fn power_sysfs_reading() {
        let root = tmpdir("power");
        let ac = root.join("AC");
        std::fs::create_dir_all(&ac).unwrap();
        std::fs::write(ac.join("online"), "1\n").unwrap();
        assert_eq!(read_power_state_from(&root), Some(PowerState::Ac));
        let bat = root.join("BAT0");
        std::fs::create_dir_all(&bat).unwrap();
        std::fs::write(bat.join("status"), "Discharging\n").unwrap();
        std::fs::write(ac.join("online"), "0\n").unwrap();
        assert_eq!(read_power_state_from(&root), Some(PowerState::Battery));
        std::fs::write(bat.join("status"), "Charging\n").unwrap();
        assert_eq!(read_power_state_from(&root), Some(PowerState::Ac));
        let _ = std::fs::remove_dir_all(root);
    }
}
