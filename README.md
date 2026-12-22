<p align="center">
  <img src="docs/assets/logo.svg" width="120" alt="Wallpaper Hub logo">
</p>

<h1 align="center">Wallpaper Hub</h1>

<p align="center"><strong><a href="README.md">中文</a> | <a href="README.en.md">English</a></strong></p>

<p align="center">
  <a href="https://sunrise-valley.github.io/wallpaper-hub/"><img alt="Official website" src="https://img.shields.io/badge/website-wallpaper--hub-0f766e"></a>
  <a href="https://github.com/Sunrise-Valley/wallpaper-hub/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Sunrise-Valley/wallpaper-hub/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/Sunrise-Valley/wallpaper-hub/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Sunrise-Valley/wallpaper-hub"></a>
  <img alt="License: MIT" src="https://img.shields.io/github/license/Sunrise-Valley/wallpaper-hub">
  <img alt="Platform: Linux / Wayland" src="https://img.shields.io/badge/platform-Linux%20%2F%20Wayland-informational">
</p>

**Linux 原生的 Wallpaper Engine「场景」壁纸引擎：在 Wayland 的 `wlr-layer-shell`
背景层上渲染 `scene.pkg`，不用 Wine、Electron 或 WebView。**

- 自研 Rust 解析器 + GL/EGL 渲染器：scene / video / image 壁纸都能放。
- libcosmic 前端：本地库浏览、工坊搜索/筛选、属性编辑、逐壁纸帧率/音量。
- 下载页：最多 4 个并发任务、逐任务取消、完成/失败/取消历史。
- 可选工坊下载：Steam 手机 App 扫码，隔离区结构校验通过后才入库。

> [!IMPORTANT]
> **本仓库与安装包不包含 Wallpaper Engine 官方内置资产。**
> 程序内置了一套自研的 MIT 许可兼容渲染资产（基础 shader、公共 shader 辅助函数、粒子/材质兼容层），
> 未安装 Wallpaper Engine 时也能直接显示场景壁纸；如果本机已通过 Steam 安装 Wallpaper Engine，
> 渲染器会自动扫描原生 Steam、Flatpak Steam、Snap Steam 以及 `libraryfolders.vdf` 中列出的
> 额外库，查找 `steamapps/common/wallpaper_engine/assets`（也可用 `WE_ASSETS_DIR` 手动指定），
> 此时优先使用官方资产以获得更高还原度。

<p align="center">
  <img src="docs/assets/hub-ui.png" width="1200" alt="Wallpaper Hub 主界面：已安装壁纸、右侧详情与属性面板">
</p>

**版本：** 1.1.14 ·
[官网](https://sunrise-valley.github.io/wallpaper-hub/) ·
[Releases](https://github.com/Sunrise-Valley/wallpaper-hub/releases) ·
[CHANGELOG](CHANGELOG.md) ·
[文档](docs/README.md)

## 文档

| 文档 | 内容 |
|---|---|
| [官网](https://sunrise-valley.github.io/wallpaper-hub/) | 功能介绍、安装包、兼容性矩阵与常见问题 |
| [架构](docs/ARCHITECTURE.md) | 解析器、渲染器、内核、控制面和磁盘数据 |
| [构建](docs/BUILDING.md) | 依赖、逐 crate 构建、运行、测试 |
| [打包](docs/PACKAGING.md) | 通用 deb/RPM 包、验证与发布流程 |
| [兼容性](docs/COMPATIBILITY.md) | 桌面/合成器支持、GNOME/Ubuntu 说明 |
| [安全](docs/SECURITY.md) | 威胁模型、输入限制、漏洞报告方式 |
| [第三方许可](THIRD_PARTY_NOTICES.md) | vendored 代码、Rust 依赖和 artwork 的许可证清单 |
| [参与贡献](CONTRIBUTING.md) | 规则、测试、代码约定 |

## 桌面兼容性

壁纸层依赖 `zwlr_layer_shell_v1`。Wayland 本身不够：合成器必须实现这个扩展协议。

| 桌面 / 合成器 | 壁纸层 | Hub 界面 |
|---|---|---|
| KDE Plasma 6 / 5.27（Wayland） | ✅ | ✅ |
| Sway / Hyprland / Wayfire / Niri 等 wlroots | ✅ | ✅ |
| COSMIC | ✅ | ✅（原生目标） |
| GNOME（Mutter），含 Ubuntu 24.04 / 26.04 | ❌ | ⚠️ 仅界面 |
| X11 | ❌ | ❌ |

GNOME 不实现 `wlr-layer-shell`；Ubuntu 26.04 还是 Wayland-only，已经没有 Xorg
会话可以回退。Ubuntu 用户请使用 Kubuntu / Plasma 会话，详见
[兼容性](docs/COMPATIBILITY.md)。

## 安装

现在只需要 **deb + rpm 两个包**（均内置私有 FFmpeg，glibc ≥ 2.39），从
[Releases](https://github.com/Sunrise-Valley/wallpaper-hub/releases) 下载：

| 系统 | 包 | 说明 |
|---|---|---|
| Debian 13 / Ubuntu 24.04–26.x / Debian forky+ | `wallpaper-hub_1.1.14_amd64.deb` | apt 系通用包；不依赖系统 ffmpeg/libav |
| Fedora 40+ / RHEL 10+ / openSUSE | `wallpaper-hub-1.1.14-1.x86_64.rpm` | dnf/zypper 系通用包；同样内置 FFmpeg |

```sh
sudo apt install ./wallpaper-hub_1.1.14_amd64.deb
# 或者：sudo dnf install ./wallpaper-hub-1.1.14-1.x86_64.rpm
systemctl --user daemon-reload
systemctl --user enable --now wallpaper-native-kernel.service wallpaper-hub.service
```

`enable` 会同时为 `graphical-session.target`（COSMIC / wlroots 会话）和
`plasma-workspace.target`（KDE Plasma 5.27 / 6）创建自启动链接。内核服务是独立后台
服务，界面只是控制面客户端：退出界面（或只启用 `wallpaper-native-kernel.service`）
时壁纸继续显示；停止壁纸用 `systemctl --user stop wallpaper-native-kernel.service`。

其它发行版（如 Arch/Nix）或需要改代码：按 [构建](docs/BUILDING.md) 编译，或运行
`packaging/build-deb.sh` / `packaging/build-rpm.sh` 生成对应包。

## 快速使用

- 壁纸库默认 `~/Pictures/Wallpapers`（遵循系统图片目录；每个子目录一条壁纸）；
  旧的 `~/Templates` 若存在会作为次级目录继续扫描。用 `WPHUB_LIBRARY_DIRS` 覆盖。
- 界面：壁纸 / 创意工坊 / 下载 / 自动化 / 设置；自动化页可编辑播放列表、保存配置档、配置按时间/星期/电源/显示器组合，以及日出日落（按本地经纬度离线计算）和系统深浅色触发的 Smart Scenes。工坊结果可直接下载到壁纸库。
- 命令行：`we-ctl apply-scene <id|路径>`、`pause`、`status`（源码树里是
  `scripts/we-ctl`）；多屏可用 `--output <屏幕>` / `--outputs A,B` 定向，
  `we-ctl unassign` 取消逐屏绑定。
- 关闭主窗口后界面留在托盘；托盘「退出」只退出界面，内核服务独立运行、壁纸保持显示
  （停止壁纸：`systemctl --user stop wallpaper-native-kernel.service`）。
- 下载只接受 scene / video / image；`application` / `web`、脚本、压缩包、符号链接
  和可执行文件会在导入前被拒绝。工坊详情页可自行勾选「同时订阅到 Steam 创意工坊」
  （默认不勾选，下载不会自动修改账号订阅列表）。

## 功能

- **场景渲染**：`scene.pkg`（PKGV / TEX / scene.json）、带渲染目标的 pass 管线、
  puppet 骨骼动画、特效链、遮罩与链接层、文本对象。
- **交互与属性**：鼠标驱动特效/视差/粒子；作者的 text/color/bool/combo/slider
  属性可实时编辑，脚本属性执行内嵌 JavaScript（带资源上限）。
- **播放控制**：逐壁纸帧率（24–60）、时间倍率（0.25–3.0）、音量/静音；
  换壁纸不黑屏。
- **视频/图片**：安装包内置私有 FFmpeg（LGPL，不依赖系统 ffmpeg），可选进程内 VAAPI 零拷贝；图片保持宽高比。
- **视频贴图**：`.tex` 内嵌 MP4 按场景时钟逐帧解码并上传为动态贴图，优先 VAAPI 硬解、
  不可用时软件回退（`WE_VIDEO_TEX=0` 可关闭，`WE_VTEX_HW=0` 强制软件）。
- **音频响应**：PipeWire/PulseAudio 16 段频谱；多屏时 supervisor 单路采集后广播给所有屏幕。
- **省电策略**：设置页「省电」子页可为「部分遮挡 / 最大化 / 全屏 / 锁屏」分别选择
  正常 / 低速 / 暂停 / 终止，并调整低速帧率与部分遮挡阈值；支持 COSMIC、wlroots
  （sway / Hyprland / Wayfire 等）与 KDE Plasma（KWin），多屏逐屏独立判断。
  部分遮挡依赖窗口几何（COSMIC/KDE），wlroots 只能判断全屏/最大化；锁屏通过 logind 检测。
- **下载**：Steam 原生协议扫码登录，内容先落隔离目录，通过结构校验才入库；
  最多 4 个并发任务，可逐任务取消。
- **离线渲染**：`we-scene-render` 单帧输出，便于对拍和回归测试。

## 与常见方案的区别

| | 常见 Linux WE 播放器 | Wallpaper Hub |
|---|---|---|
| 运行时 | Wine + D3D 转译，或 Electron/CEF | 原生 Rust、EGL/GLES，无内置浏览器 |
| 承载面 | 普通窗口 / X11 root | 每输出一个 `zwlr_layer_shell_v1` 背景层 |
| 格式 | 只重实现子集或依赖专有运行时 | 自研 PKGV/TEX/scene.json/MDLV 解析器 |
| 验证 | 靠肉眼 | 确定性单帧离线渲染 |

## 已知限制

- 测试样本有限，不保证所有工坊壁纸完全还原；有问题请带工坊 id 提 issue。
- 仅 Wayland；GNOME 只能使用 hub 界面，X11 不支持。
- 多显示器：支持「复制到所有屏幕」默认行为、逐屏独立壁纸（`status.screens` /
  控制面 `outputs` 目标）与跨屏拼接（设置页「显示器」→ 跨屏拼接，或
  `we-ctl span --outputs A,B`），每块输出独立渲染、独立配速和遮挡休眠；
  逐屏独立属性覆盖尚未实现；场景配乐与视频壁纸音轨默认由主屏单路播放，可在「设置 → 音频」
  指定另一块屏幕负责出声（仍保持单路，指定屏断开时回退主屏）。
- 部分场景会引用引擎内置 shader / model：官方内置资产**不随本项目或安装包分发**，
  但程序自带自研 MIT 许可的兼容 fallback 资产（shader、工具层描述与程序化生成的纹理），没有 Wallpaper Engine 也能直接渲染。
  如果本机已通过 Steam 安装 Wallpaper Engine（app 431960），渲染器会自动扫描原生
  Steam、Flatpak Steam、Snap Steam 以及 `libraryfolders.vdf` 中的额外库，查找
  `steamapps/common/wallpaper_engine/assets`（也可用 `WE_ASSETS_DIR` 手动指定），
  并优先使用官方资产。解析顺序：`scene.pkg` 自带资源 → 官方资产（若存在）→ 内置兼容资产。
- 工坊场景通常已把引用到的其它作品素材打包在 `scene.pkg` 内；如果确实缺少，
  下载页和属性页会给出被引用作品的下载入口，由你决定是否下载；不会自动下载，
  也不会订阅这些作品。
- `.tex` 内嵌 MP4 的视频贴图优先使用 VAAPI 硬解，设备不可用或个别码流失败时回退软件逐帧解码；会额外占用一个后台解码线程和少量显存。
- 下载只做结构校验，不含杀毒引擎；详细威胁模型见 [安全](docs/SECURITY.md)。

## 法律

本项目源码采用 MIT 许可，内置兼容渲染资产（`crates/we-scene-render/assets-fallback/`，含程序化生成的纹理）也是
本项目原创的 MIT 代码。Wallpaper Engine 官方内置资产（shader、effects、
materials、models、fonts 等）**不包含在本仓库或安装包中**；如果用户本机已安装
Wallpaper Engine，渲染器会在运行时从用户的 Steam 安装目录读取并优先使用。
这些官方资产版权归 Wallpaper Engine 及其权利人所有，**不适用 MIT 许可**；详见
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
Wallpaper Engine 是其所有者商标，本项目与 Valve / Wallpaper Engine 无关联。壁纸由你
自行提供，请只使用你有权使用的内容；场景格式知识来自公开数据文件与独立验证。

可选的工坊下载使用你自己的 Steam 账号，需遵守 Valve 的 Steam 订阅协议和 Wallpaper
Engine 的条款；本项目不修改订阅/账号状态，也不提供绕过 Steam 认证或 DRM 的功能。

第三方组件与许可证清单见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

## 参与贡献

Issue 请附工坊 id / 场景日志；构建、测试和代码约定见
[CONTRIBUTING.md](CONTRIBUTING.md) 与 [构建](docs/BUILDING.md)。
