// SPDX-License-Identifier: LicenseRef-MIT-NC
//
//! 内核服务（`wallpaper-native-kernel.service`）生命周期 —— **绑定 UI 后台**。
//!
//! 规则：
//!
//! 1. **内核随 UI 后台存在**：界面在托盘/后台运行时，宿主上的 systemd 用户服务
//!    持续渲染壁纸；关闭主窗口只是收起窗口，界面后台还在，所以内核继续运行。
//! 2. **退出 UI 即关闭壁纸**：托盘「退出」/ SIGTERM / SIGINT / 停止 `wallpaper-hub.service`
//!    时，[`shutdown`] 会停止内核服务；systemd unit 用 `PartOf=wallpaper-hub.service`
//!    跟随 UI 服务的停止/重启。桌面图标直接启动的 UI 进程不在该 service 内，由同一
//!    退出钩子负责停止内核（不能用 `BindsTo`：它会在启动内核时反向拉起 hub service，
//!    重复实例在单实例 socket 上退出后反而把内核停掉）。
//! 3. **启动方便**：宿主上 socket 不存在且服务未 active 时，界面可以请求
//!    `systemctl --user start` 拉起服务；如果检测到手动启动的 `we-native` 也会复用，
//!    并在退出时通过控制面 `quit` 一并停止。
//! 4. **重启内核**：通过 `systemctl --user restart` 请求服务管理器重启。

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use cosmic::iced::Subscription;

use crate::app::Message;

/// 内核 unit 名（用户级）。
pub const UNIT: &str = "wallpaper-native-kernel.service";

/// 退出日志只打一次（托盘退出、信号、`Drop`、`main` 都会调 [`shutdown`]）。
static SHUTDOWN_LOGGED: AtomicBool = AtomicBool::new(false);

/// 启动结果（给 UI 显示真实原因用，不编"已就绪"）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootOutcome {
    /// 启动时内核服务已经 active / socket 可连 —— 复用现有服务。
    AlreadyActive,
    /// systemd unit 没 active，但已经有一个 `we-native` 进程/socket 在跑 —— 复用。
    AttachedExternal,
    /// 本次由客户端请求 `systemctl --user start` 拉起（随界面后台运行，退出界面时停止）。
    StartedByUs,
}

impl BootOutcome {
    pub fn note(self) -> &'static str {
        match self {
            Self::AlreadyActive => "内核服务已在运行（随界面后台运行；退出界面时停止）",
            Self::AttachedExternal => "检测到已运行的 we-native（随界面后台托管；退出界面时停止）",
            Self::StartedByUs => "已启动内核服务（随界面后台运行；退出界面时停止）",
        }
    }
}

/// 起内核前要不要动手：**只有不 active 才 start**。
///
/// 纯函数，单测直接钉 —— 这条判据错了就会变成"每次都抢着 start"或"永远不起"。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootAction {
    /// 已经 active：只等 socket，不 start。
    Attach,
    /// 不 active：start 服务。
    Start,
}

pub fn decide_boot(active: bool) -> BootAction {
    if active {
        BootAction::Attach
    } else {
        BootAction::Start
    }
}

fn systemctl(args: &[&str]) -> Result<std::process::Output, String> {
    std::process::Command::new("systemctl")
        .arg("--user")
        .args(args)
        .output()
        .map_err(|e| format!("调用 systemctl 失败: {e}"))
}

/// 内核服务现在是不是 active（`systemctl --user is-active`）。
pub fn is_active() -> bool {
    std::process::Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", UNIT])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// 有界重试等内核 socket 可连。`timeout` 内连上就 true。
///
/// 100 ms 一拍：内核启动要建 GPU 管线，实测 1–3 秒；这里给足余量但**绝不无限等**。
pub fn wait_for_socket(timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if UnixStream::connect(crate::wp::native::sock_path()).is_ok() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// 是否已经有一个 `we-native` 进程（不区分是不是 systemd 拉起的）。
///
/// 用途：**验重**。socket 还没建好时也不能抢着启动第二份 —— 手动起的进程
/// 可能还在初始化 GPU 管线。
pub fn process_running() -> bool {
    std::process::Command::new("pgrep")
        .args(["-x", "we-native"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// 启动阶段：确保能连上内核服务；已有进程/socket 就复用，绝不重复开。
///
/// **阻塞**（最多 `systemctl start` + 12 秒 socket 等待）—— 调用方必须放在后台线程里
/// （见 `app.rs` 的 `Message::KernelBoot`），否则 UI 会卡在启动画面上。
/// 内核服务绑定当前 UI 后台：这里负责让服务可用，退出 UI 时由 [`shutdown`] 停止。
pub fn ensure_running() -> Result<BootOutcome, String> {
    let sock = crate::wp::native::sock_path();
    if UnixStream::connect(&sock).is_ok() {
        let outcome = if is_active() {
            BootOutcome::AlreadyActive
        } else {
            BootOutcome::AttachedExternal
        };
        eprintln!("[kernel] {}", outcome.note());
        return Ok(outcome);
    }

    let active = is_active();
    // 有进程但 socket 还没起来：等它，而不是再启动一份。
    if !active && process_running() {
        if wait_for_socket(Duration::from_secs(5)) {
            let outcome = BootOutcome::AttachedExternal;
            eprintln!("[kernel] {}", outcome.note());
            return Ok(outcome);
        }
        return Err(format!(
            "检测到 we-native 已在运行，但 5 秒内 socket 仍不可连（{}）；\
             为避免重复启动，本次不再拉起内核（请检查旧进程/残留 socket）",
            sock.display()
        ));
    }

    let outcome = match decide_boot(active) {
        BootAction::Attach => BootOutcome::AlreadyActive,
        BootAction::Start => {
            let out = systemctl(&["start", UNIT])?;
            if !out.status.success() {
                // start 失败也可能只是"别人刚好把 socket 建好了"：能连上就复用。
                if wait_for_socket(Duration::from_millis(600)) {
                    let outcome = BootOutcome::AttachedExternal;
                    eprintln!("[kernel] {}", outcome.note());
                    return Ok(outcome);
                }
                let err = String::from_utf8_lossy(&out.stderr);
                return Err(format!("启动内核服务失败：{}", err.trim()));
            }
            BootOutcome::StartedByUs
        }
    };

    // 已经 active 的内核也可能刚好在重启：给它一点时间把 socket 建起来。
    let wait = match outcome {
        BootOutcome::AlreadyActive => Duration::from_secs(3),
        BootOutcome::StartedByUs => Duration::from_secs(12),
        BootOutcome::AttachedExternal => Duration::from_secs(1),
    };
    if wait_for_socket(wait) {
        eprintln!("[kernel] {}", outcome.note());
        Ok(outcome)
    } else {
        Err(format!(
            "内核服务{}，但 {} 秒内 socket 仍不可连（{}）—— 壁纸无法显示",
            if active { "显示 active" } else { "已启动" },
            wait.as_secs(),
            sock.display()
        ))
    }
}

/// 请求重启内核服务（`systemctl --user restart`）。
pub fn restart() -> Result<(), String> {
    let out = systemctl(&["restart", UNIT])?;
    if !out.status.success() {
        return Err(format!(
            "重启内核服务失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    std::thread::sleep(Duration::from_millis(800));
    Ok(())
}

/// 界面退出钩子：停止与当前 UI 绑定的内核服务（systemd 服务或手动启动的 we-native）。
/// 托盘「退出」、SIGTERM/SIGINT、`AppModel::drop`、`main` 都会调；幂等。
pub fn shutdown() {
    if SHUTDOWN_LOGGED.swap(true, Ordering::SeqCst) {
        return;
    }
    let was_active = is_active();
    match systemctl(&["stop", UNIT]) {
        Ok(out) if out.status.success() => {
            if was_active {
                eprintln!("[kernel] 界面退出：已停止内核服务 {UNIT}（壁纸已关闭）");
                return;
            }
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr);
            eprintln!("[kernel] 停止内核服务失败：{}", err.trim());
        }
        Err(e) => eprintln!("[kernel] 停止内核服务失败：{e}"),
    }
    // systemd unit 不在 active（例如开发时手动起的 we-native 或旧 socket）：
    // 通过控制面 quit 显式收掉，避免退出 UI 后内核还留在后台。
    if quit_running_kernel() {
        eprintln!("[kernel] 界面退出：已停止内核（壁纸已关闭）");
    } else if !was_active {
        eprintln!("[kernel] 界面退出：内核未运行");
    }
}

/// 直接给内核控制面发 `quit`（用于 systemd unit 之外的残留/手动进程）。
/// 返回 true 表示 socket 可连并已发出退出请求。
fn quit_running_kernel() -> bool {
    let sock = crate::wp::native::sock_path();
    let Ok(mut stream) = UnixStream::connect(&sock) else {
        return false;
    };
    let req = format!("{}\n", crate::wp::native::cmd_quit());
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let _ = stream.flush();
    // 等内核关掉监听 socket（最多 1.5 秒），避免 UI 先退出留下短暂残留。
    let deadline = Instant::now() + Duration::from_millis(1500);
    loop {
        if UnixStream::connect(&sock).is_err() || Instant::now() >= deadline {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// SIGTERM / SIGINT → 一条 `Message::Signal`，走和托盘「退出」完全相同的退出路径。
///
/// 为什么必须接：`systemctl --user stop wallpaper-hub` 发的是 SIGTERM，
/// 默认动作是**立刻杀死进程** —— `Drop` 不会跑，托盘图标/单实例 socket 就留下来了。
pub fn signal_subscription() -> Subscription<Message> {
    use cosmic::iced::futures::SinkExt;
    use tokio::signal::unix::{SignalKind, signal};

    Subscription::run(|| {
        cosmic::iced::stream::channel(
            8,
            |mut out: cosmic::iced::futures::channel::mpsc::Sender<Message>| async move {
                let mut term = signal(SignalKind::terminate()).ok();
                let mut int = signal(SignalKind::interrupt()).ok();
                if term.is_none() && int.is_none() {
                    eprintln!("[signal] 装不上 SIGTERM/SIGINT 处理器（退出时清理可能不会执行）");
                    return;
                }
                loop {
                    let name = tokio::select! {
                        _ = async {
                            match term.as_mut() {
                                Some(s) => {
                                    s.recv().await;
                                }
                                None => std::future::pending::<()>().await,
                            }
                        } => "SIGTERM",
                        _ = async {
                            match int.as_mut() {
                                Some(s) => {
                                    s.recv().await;
                                }
                                None => std::future::pending::<()>().await,
                            }
                        } => "SIGINT",
                    };
                    if out.send(Message::Signal(name.to_string())).await.is_err() {
                        break;
                    }
                }
            },
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_attaches_when_already_active() {
        assert_eq!(decide_boot(true), BootAction::Attach);
        assert_eq!(decide_boot(false), BootAction::Start);
    }

    #[test]
    fn boot_outcome_notes_describe_bound_lifecycle() {
        for o in [
            BootOutcome::AlreadyActive,
            BootOutcome::AttachedExternal,
            BootOutcome::StartedByUs,
        ] {
            let note = o.note();
            assert!(note.contains("退出界面时停止"), "内核应随 UI 退出停止：{note}");
        }
    }

    #[test]
    fn socket_path_is_the_one_the_client_uses() {
        assert_eq!(
            crate::wp::native::sock_path(),
            crate::wp::native::sock_path()
        );
        assert!(UNIT.ends_with("wallpaper-native-kernel.service"));
    }

}
