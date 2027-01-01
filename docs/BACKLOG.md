# Backlog / 待办

本文件记录 2026-12-13 评估后**已确认**的修改与后续待办。已实施的逐项勾掉；每项带验收标准。

## 已完成（包含在 v1.1.16）

- **发布准备（2027-01-01）**：版本号升至 `1.1.16`；在 Ubuntu 24.04 沙箱构建通用 deb `wallpaper-hub_1.1.16_amd64.deb`（`7bdb1524…`，glibc ≥ 2.39，145 个 fallback 资产文件）并在 Fedora 42 Docker 构建通用 RPM `wallpaper-hub-1.1.16-1.x86_64.rpm`（`45221a09…`）；AppStream/desktop 校验与解包版本检查通过。测试：`we-core` 18 passed（1 ignored）、`we-protocol` 7、`we-scene` 45、`we-scene-render` 349、`we-native` 129、`wallpaper-hub` 237 passed（6 ignored）。
- **Wallpaper Engine 2.9 兼容回退（Water Overlay / Quick Effects）**：新增 Water Overlay 内置兼容效果与 12 个 Quick Effects 文档预设的效果/粒子/材质回退资产；渲染器对特效定义、特效材质、粒子预设与粒子材质支持 pkg → 内置兼容资产回退及 Quick Effects 等价路径别名；合成场景离线渲染 0 跳过，粒子预设在真实解析器中可生成粒子。
- **最大化/锁屏黑屏修复**：frame 回调超时且有最大化/全屏窗口盖住壁纸时在提交前冻结，不再把 `eglSwapBuffers` 永久阻塞；表面关闭重建不再从兜底深灰淡入；`[状态]`/`[done]` 刷屏日志改为 `WE_DEBUG_WINDOWS=1` 开启。本地安装验证最大化低帧模式 `commit_pending_ms=0`、无 worker 重启。
- **配速防误降帧**：自适应降档只在自身渲染持续超载时触发；相位校准改为固定排空 30 个间隔后开始 Probe，校准失败后停止自动重扫。

## 已完成（包含在 v1.1.15）

- **发布准备（2026-12-25）**：版本号升至 `1.1.15`；构建通用 deb `wallpaper-hub_1.1.15_amd64.deb`（`43f4597d…`，glibc ≥ 2.39）与 `wallpaper-hub-1.1.15-1.x86_64.rpm`（`6cee844b…`）。测试：`we-core` 18 passed（1 ignored）、`we-protocol` 7、`we-scene` 45、`we-scene-render` 347、`we-native` 127、`wallpaper-hub` 237 passed（6 ignored）。
- **移除外部 assets 查找，仅使用内置兼容资产**：渲染器固定使用 `scene.pkg` → `/usr/share/wallpaper-hub/assets-fallback/`，移除 `WE_ASSETS_DIR`、Steam assets 扫描及 `we-core::steam` 对应的 resolver 与单测；README、官网、文档、man page、systemd unit 与 deb/RPM 打包描述同步，缺失 shader 的报错信息同步更新。
- **许可证改为 MIT-NC**：项目许可证改为 MIT Non-Commercial（MIT-NC，SPDX `LicenseRef-MIT-NC`），更新 `LICENSE`、6 个 Cargo 清单、项目自有源文件 SPDX 头、AppStream、deb copyright、RPM spec、README、官网、CONTRIBUTING、THIRD_PARTY_NOTICES、fallback 资产 README/生成器与 PNG 元数据；第三方组件许可证保持不变。
- **内置贴图按参考样本对照复刻（2026-12-24）**：新增 `scripts/rebuild_reference_assets.py`，重建 25 张粒子贴图及 `util/perlin_256`、`util/noise`、两张 gradient；修复 fog/smoke 形态与平滑序列帧、normal 通道布局、`misc/wave` 32 帧元数据；旧 `gen_fallback_assets.py` 默认不覆盖已发布贴图；同步更新资产来源说明（参考样本重绘，不再声称纯 clean-room）。
- **内核服务重新绑定 UI 后台生命周期（2026-12-24）**：关闭主窗口只收起窗口、UI 继续留在托盘后台，内核继续渲染；托盘「退出」/ SIGTERM / 停止 `wallpaper-hub.service` 时 `kernel::shutdown` 停止内核并关闭壁纸（手动启动的 `we-native` 走控制面 `quit` 兜底），systemd 内核 unit 使用 `PartOf=wallpaper-hub.service` 与 `After=wallpaper-hub.service`，`wallpaper-hub.service` 不再 `After=` 内核避免启动环；修复桌面图标直接启动 UI 时内核被 `BindsTo` 误停的问题（桌面实例不在 hub service 内，改由 UI 退出钩子停止内核）。文档、man page 与 `--help` 同步更新。

## 已完成（包含在 v1.1.14）

- **开箱即用内置兼容渲染资产（2026-12-22）**：新增 MIT `crates/we-scene-render/assets-fallback/`（基础/粒子/工具层 shader、公共 helper、工具层描述、内置 PNG 纹理（参考样本重绘 + 程序化工具贴图）与采样/精灵表元数据）；官方 assets 缺失时自动回退，`scene.pkg` 与官方 assets 仍保持优先。补强混合、blur、3D 粒子旋转、精灵表 UV/翻转、shape 投影与 composelayer 透传层；26 个本地场景隔离官方 assets 全部成功渲染，抽检差异大幅缩小。
- **发布准备（2026-12-22）**：版本号升至 `1.1.14`；构建通用 deb `wallpaper-hub_1.1.14_amd64.deb`（`61b6a9cf…`，glibc ≥ 2.39）与 `wallpaper-hub-1.1.14-1.x86_64.rpm`（`507d2898…`）。测试：`we-core` 23、`we-protocol` 7、`we-scene` 45、`we-scene-render` 347、`we-native` 127、`wallpaper-hub` 237 passed / 6 ignored。

## 已完成（包含在 v1.1.13）

- **发布准备（2026-12-21）**：版本号升至 `1.1.13`；在 Ubuntu 24.04 沙箱构建通用 deb `wallpaper-hub_1.1.13_amd64.deb`（`fea93466…`，glibc ≥ 2.39，AppStream 校验与私有 FFmpeg 视频探针通过）；在 Fedora 42 Docker 构建通用 RPM `wallpaper-hub-1.1.13-1.x86_64.rpm`（`e72a00fd…`）。测试：`we-core` 23、`we-protocol` 7、`we-scene` 45、`we-scene-render` 345、`we-native` 127、`wallpaper-hub` 237 passed / 6 ignored。
- **模块拆分第一至三步**：新增共享 `we-core` / `we-protocol`；运行时状态所有权收归内核（`library` API、`kernel_scene_props.json`、`props` 查询、`subscribe` 状态事件流）；内核服务独立自启，Hub 变为纯客户端，退出界面不停止壁纸，内核重启后自动重连并重新同步。
- **本地全功能测试修复**：修复内核重启后 Hub 未重新下发界面设置（事件流断开通知触发 `perf_synced` 复位）；修复音频流起播音量被 PipeWire/WirePlumber 历史音量覆盖（回读校验并有限重试）。
- **评估后放弃 Flatpak 沙箱打包**：Flathub 要求应用自包含，而 COSMIC 对沙箱客户端隐藏 layer-shell，宿主内核 + 沙箱 UI 无法满足提交要求；已移除 Flatpak manifest/脚本及相关代码分支，保留模块化与独立服务架构。

## 已完成（包含在 v1.1.12）

- **发布准备（2026-12-20）**：版本号升至 `1.1.12`；在 Ubuntu 24.04 沙箱构建通用 deb `wallpaper-hub_1.1.12_amd64.deb`（`38a20119…`，glibc ≥ 2.39，AppStream/desktop 校验与私有 FFmpeg 视频探针通过）；在 Fedora 42 Docker 构建通用 RPM `wallpaper-hub-1.1.12-1.x86_64.rpm`（`5e5cbb39…`）。测试：`we-scene` 45、`we-scene-render` 351、`we-native` 138、`wallpaper-hub` 250 passed / 7 ignored。
- **音频频谱单路采集多屏广播**：supervisor 统一承担 16 段频谱采集/分析；worker 以 `WE_AUDIO_REMOTE=1` 运行不再各自启动 `parec`。monitor 模式约 30 Hz 广播平均 16 段 + 左右声道（内部 `audio_feed`）；own 模式由 supervisor 轮询音频归属 worker 的 `audio_export` 再转发；静态 `bands` 广播到全部 worker；sink 切换/枚举和顶层 `status.audio`/`audio_sink` 集中到 supervisor；新 worker 拉起时重放音频状态并补发当前频谱；采集线程加入代次防止旧 `parec` 线程复活。测试：新增单测；mock-wl 双输出验证单 `parec`、双 worker 相同频谱、sink 切换/own/静态/关闭清理通过；`we-native` 138 passed。
- **渲染器核心能力补全**：`.tex` 头部 `noInterpolation`（NEAREST）与 `clampUVs`（REPEAT/CLAMP）在所有上传路径落地（包内/跨件/内置资源/粒子/视频）；`.tex` 内嵌 MP4 视频贴图优先 VAAPI 硬解，失败回退软件（`WE_VTEX_HW=0` 可强制软件；场景 `3704273480` 两路径逐像素一致）；粒子 `children[]` 支持 `origin`/`angles`/`scale`/`probability`（事件子层与 `inherit*fromevent`、MDL 动画/挂接此前已实现，本次清理过时注释并核实剩余仅未用的 MDLA tail/sim_json 数据体）；新增单测；`we-scene-render` 351 passed。
- **修复 COSMIC 窗口状态解析**：`zcosmic_toplevel_handle_v1.state` 的 Wayland array 被逐字节当枚举读，每个 u32 的零字节被误判为 `maximized`，导致普通/部分遮挡窗口都被当成最大化窗口；改为与 wlroots 共用的 4 字节 u32 解析，新增回归单测。
- **视频壁纸音轨**：视频壁纸播放容器第一条音频流（ffmpeg → `pw-cat`，与视频同步循环）；首帧上屏后起播；沿用单路音频归属/声音开关/壁纸音量（per-stream）；暂停与遮挡 SIGSTOP/SIGCONT 原位冻结；开关声音/切换归属/配速变化按视频播放时钟 seek 对齐；状态 `audio_tracks`/`audio_playing`/`volume` 覆盖视频。测试：`we-native` 134 passed；mock-wl 集成测试（单屏完整生命周期 + 双屏 owner 切换/回退，实际 PipeWire 流核对）通过。待办：发版。（0 拷贝路径与真实桌面已在本机验证）

## 已完成（包含在 v1.1.11）

- **Smart Scenes 日出日落与深浅色条件**：自动化页新增经纬度设置（离线 NOAA 简化公式计算今日日出/日落，极昼/极夜单独处理）与「日出日落」「深浅色」条件；深浅色经 XDG Desktop Portal `org.freedesktop.appearance color-scheme` 读取（5 秒缓存）；旧 `automation.json` 兼容；测试覆盖太阳时间、条件匹配、旧配置与宿主 Portal 读取。
- **壁纸声音输出归属**：默认跟随主屏单路；设置 → 音频可选指定任意已连接屏幕出声（其它屏静音，仍单路），指定屏断开回退主屏、重连恢复；supervisor 运行时 `output_audio` 切换（不重启 worker）；`sound_owner` / `audio_owner` 状态回报；mock-wl 双屏集成测试通过。
- **兼容性文档与 Ubuntu 26.04 验证**：已更新 `docs/COMPATIBILITY.md` 中 26.04 仍需单独打包的过期说明；2026-12-20 用清华镜像的 Ubuntu 26.04 rootfs（bwrap）安装 1.1.10 通用包验证通过（版本 / 私有 FFmpeg / desktop / metainfo）；未在真实 Kubuntu 26.04 Plasma 会话测试。
- **测试**：`we-native` 128 passed；`wallpaper-hub` 250 passed / 7 ignored（另 `manual_portal_theme_e2e` 真 Portal 通过）。
- **发布准备（2026-12-20）**：版本号升至 `1.1.11`；已在 Ubuntu 24.04 沙箱构建通用 deb `wallpaper-hub_1.1.11_amd64.deb`（`ac741a2f…`，glibc ≥ 2.39，AppStream 校验通过）。已构建通用 RPM `wallpaper-hub-1.1.11-1.x86_64.rpm`（`145020bb…`）。

## 已完成（包含在 v1.1.10）

- 修复 wlroots/sway 1.10 全屏窗口输出归属：全屏时只发 `output_leave` 导致所有屏幕一起休眠；全屏/最大化且输出集合为空时回退到最近已知输出，新增单测，实际在 sway 1.10.1 双虚拟输出验证。
- 修复 Hub 下载重试/重新下载后「最近任务」残留同 id 旧失败记录（重试开始时清理旧记录）。
- 新增忽略测试 `wp::steam::tests::manual_subscribe_e2e`，并用真实账号验证订阅/取消订阅与订阅列表状态。
- 完成 KDE KWin 6.3.6 虚拟后端与 headless sway 容器化验收：遮挡省电、终止/恢复、跨屏 span 截图像素核对与输出热插拔；日志与截图见 `scratch/artifacts/validation-1.1.9/`。
- **发布准备（2026-12-20）**：版本号升至 `1.1.10`；通用 deb `wallpaper-hub_1.1.10_amd64.deb`（`867ff36f…`，glibc ≥ 2.39）与 RPM `wallpaper-hub-1.1.10-1.x86_64.rpm`（`9b9165c3…`）；测试：`we-native` 126 passed、`wallpaper-hub` 245 passed / 6 ignored（另 `manual_subscribe_e2e` 真网络通过）。

## 后续验证记录（2026-12-20，v1.1.9 之后，容器/虚拟输出）

> 本机只有 COSMIC 单屏；这轮用 Docker 里的 KWin 虚拟后端与 headless sway 做验收，
> 仍不能替代真实 KDE 会话注销重登、真实 logind 锁屏时序与物理显示器混合缩放。

- **KDE（Debian trixie 容器，KWin 6.3.6 `--virtual` 2 块 1920×1080 输出）**：
  - 补齐 `/etc/xdg/menus/plasma-applications.menu` 并重建 KService 缓存后，
    `org_kde_plasma_window_management` 授权与绑定成功（验证了打包的隐藏 desktop 条目）。
  - 窗口 800×600 在阈值 30% 下为 normal、阈值 10% 下为 partial；全屏触发
    `fullscreen → terminate`，退出全屏自动重新拉起图片并重建层壳表面（日志出现新的
    `configure` / `已上屏`）；`lock` 命令触发终止/解锁恢复；两输出 span 切片日志正确
    （3840×1080 画布，左右各 1920 切片）。
  - 未覆盖：真实 logind 锁屏轮询（容器无 systemd-logind）、真实 KDE 注销重登、
    物理显示器混合缩放。
- **wlroots / sway（Debian trixie sway 1.10.1 headless，2 块 1280×720 输出）**：
  - 真实 span 截图（grim）：2560×720 四色测试图在左右两块输出上分别显示红/绿与蓝/黄，
    像素逐点核对通过；`create_output` 热插拔后自动拉起新 worker、span 重算并正确切片；
    `output unplug` 后停止 worker 并清除 span。
  - 发现并修复：sway 1.10 全屏时只发 `output_leave` 不发 `output_enter`，导致双屏都被
    判定为全屏终止；修复后补丁二进制在 sway 1.10.1 上验证全屏在 HEADLESS-2 时只有
    HEADLESS-2 休眠、移回 HEADLESS-1 后只有 HEADLESS-1 休眠（新增单测）。
  - 未覆盖：真实 GPU/混合刷新率/分数缩放与物理热插拔；wlroots 协议不提供窗口几何，
    部分遮挡在这些合成器上仍只支持全屏/最大化。
- **真实 Steam 账号（宿主已保存 token，经 `manual_subscribe_e2e`）**：
  - 无效条目订阅返回 `FileNotFound`；条目 `2098390419` 订阅 → 在订阅列表
    `AreFilesInSubscriptionList` 查询到 `inlist=true` → 取消订阅 → `false`；测试结束
    恢复初始状态。新增该忽略测试便于回归。
- **依赖下载 GUI 手工流程**：修复了重试/重新下载后「最近任务」残留同 id 旧失败记录的问题
  （重试开始时清理旧记录）；真实鼠标点击「重试」与依赖完成后父壁纸自动重载的 GUI 手工
  验收仍未做鼠标自动化，留待本机手工确认。

## 已完成（包含在 v1.1.9）

- 修复内置 `effects/shimmer` 的窄形参截断（`rotateVec2(v_TexCoord, ...)`），离线场景 3704273480 特效 68/68 全部建成。
- Hub 新增「自动化」页：播放列表编辑器与轮播（顺序/循环/随机、间隔、逐屏/全部启用）、配置档（保存当前布局/应用/热插拔补应用）、Smart Scenes（时间段/星期/电源/显示器组合条件 → 配置档或播放列表；日出日落/深浅色待后续）。
- 设置页新增「省电」子页：部分遮挡/最大化/全屏/锁屏 × 正常/低速/暂停/终止；低速帧率与部分遮挡阈值可调；锁屏经 logind 查询；终止释放渲染/解码/音频/表面并在条件解除后自动重新 apply；COSMIC/KDE 支持部分遮挡几何，wlroots 仅全屏/最大化。
- 跨屏拼接（Span）：`we-ctl span`、Hub 显示器设置、虚拟画布切片（scene/video/image）、热插拔重算与持久化。
- 私有 FFmpeg 8.0.1 运行时（Docker Ubuntu 24.04 构建，LGPL-2.1+，关闭 GPL/nonfree/network，启用 VAAPI）内含 `libav*`/`libsw*` + `ffmpeg`/`ffprobe`，随包装入 `/usr/lib/wallpaper-hub/`，无系统 ffmpeg/libav 依赖。
- 工坊详情页新增默认不勾选的可选「同时订阅到 Steam 创意工坊」复选框（独立于下载，用户主动点击才调用 Subscribe/Unsubscribe）。
- **发布准备（2026-12-20）**：版本号升至 `1.1.9`，CHANGELOG 归入 `[1.1.9] - 2026-12-20`；产出 1 个通用 deb（24 MB，`14e5edbf…`）+ 1 个通用 RPM（26 MB，`9665898a…`），见 `dist/SHA256SUMS-1.1.9` 与 `dist/release-notes-1.1.9.md`；在 Ubuntu 24.04 和 Fedora 42 Docker 中实际安装并验证 `we-native --version` 与私有 FFmpeg 视频探针；测试：`we-scene` 45、`we-scene-render` 346、`we-native` 125、`wallpaper-hub` 245 passed / 5 ignored。

## 已完成（包含在 v1.1.8）

- 移除内置官方资产，改为自动检测 Steam 目录：仓库与安装包不再携带 `we-assets/`
  （约 94 MB），渲染器按 `WE_ASSETS_DIR`（存在才生效）→ 原生 Steam → Flatpak/Snap
  Steam → `libraryfolders.vdf` 额外库的顺序查找
  `steamapps/common/wallpaper_engine/assets`；缺失 shader 提示安装 Wallpaper Engine
  或配置 `WE_ASSETS_DIR`；新增 6 条 resolver 单测。中英文 README、官网、AppStream、
  deb 描述、man page、systemd 注释、`THIRD_PARTY_NOTICES.md`、`packaging/copyright`
  及文档均显著标注不包含官方资产。
- 多屏主屏切换优化：只重启旧主屏与新主屏 worker，副屏 worker 保持运行；新增单测。
- **发布准备（2026-12-20）**：版本号升至 `1.1.8`，CHANGELOG 归入
  `[1.1.8] - 2026-12-20`；三套 deb 已构建并通过校验（Debian 13
  `35143e1a…`、Kubuntu 24.04 `aac11fd5…`、forky-cosmic `7c5bdbad…`，见
  `dist/SHA256SUMS-1.1.8` 与 `dist/release-notes-1.1.8.md`）；测试：
  `we-scene` 45、`we-scene-render` 344、`we-native` 120、`wallpaper-hub` 239
  passed / 5 ignored。三个包均确认不含 `we-assets` 路径，且包含 Steam 自动检测
  字符串与缺失提示。

## 已完成（包含在 v1.1.7）

- 多显示器支持：supervisor + 每输出独立 worker，支持复制到全部或逐屏独立壁纸、
  逐屏休眠/配速、热插拔与 `unassign`；Hub 设置页显示器卡片与详情面板逐屏按钮。
- `we-ctl` 多屏支持：`--output` / `--outputs` 定向（apply-* / set / set-prop /
  mouse）与 `unassign`，同步更新 man page、README、架构文档与官网 FAQ。
- 遮挡休眠扩展到 wlroots 与 KDE Plasma（COSMIC 保留）；KDE 旧版 KWin 自动注册
  用户级隐藏桌面项并刷新 KService 索引；多输出几何/输出归属过滤。
- 官方 Wallpaper Engine 内置资产随仓库与安装包提供（`we-assets/` →
  `/usr/share/wallpaper-hub/we-assets/`，不含 datasets）；应用 ID 改为
  `io.github.sunrise_valley.wallpaper_hub`，旧 ID 配置自动迁移。
- **发布准备（2026-12-19）**：版本号升至 `1.1.7`，CHANGELOG 归入
  `[1.1.7] - 2026-12-19`；三套 deb 已构建并通过校验（Debian 13
  `4f9900c9…`、Kubuntu 24.04 `d329a97e…`、forky-cosmic `4d9cb885…`，见
  `dist/SHA256SUMS-1.1.7` 与 `dist/release-notes-1.1.7.md`）；测试：
  `we-scene` 45、`we-scene-render` 341、`we-native` 119、`wallpaper-hub` 239
  passed / 5 ignored。

## 已完成（包含在 v1.1.6）

- 壁纸默认库改为 `~/Pictures/Wallpapers`；旧 `~/Templates` 作为次级根；设置页显示实际
  路径并带「打开壁纸目录」。
- 应用数据统一走 `XDG_DATA_HOME`，旧数据自动复制；内核与界面规则一致。
- 官方内置资产移入 `we-assets/` 并随 `.deb` 安装到 `/usr/share/wallpaper-hub/we-assets/`，
  渲染器自动查找，不再需要 `WE_ASSETS_DIR`；版权/许可说明见 `we-assets/README.md`。
- 应用 ID 改为 `io.github.sunrise_valley.wallpaper_hub`（Flathub `io.github.*` 映射规则：
  `sunrise_valley`→`sunrise-valley`、`wallpaper_hub`→`wallpaper-hub`，与 GitHub 仓库
  `Sunrise-Valley/wallpaper-hub` 对齐），旧 cosmic 配置自动迁移。
- AppStream 元数据修正并安装到 `/usr/share/metainfo/`；四个文件的 GPL SPDX 头按项目
  MIT 许可统一为 MIT。
- 跨工坊依赖改为用户确认：下载页树形待办 + 属性页下载入口，不自动下载。
- `we-ctl` 入包；分类/`Section`/man page/Plasma 自启动目标一并补齐。
- 渲染器跨件贴图改为**本包优先**，并扩展到同级目录、`WPHUB_LIBRARY_DIRS`、库根状态文件、
  `~/Templates` 和 Steam 工坊目录。
- `.tex` 内嵌 MP4 载荷现在会明确诊断（不是“缺依赖”）。
- `wp::deps` 流式依赖扫描 + `we-scene::Pkg::parse_stream`（只读包头/文本条目）。
- 修复 TRS scene-graph 下 `cropoffset` 补偿把对象推走：TRS 默认不再叠
  `crop_y×scale×2`（`crop_offset_draw_on()` + 单测；`WE_CROP=1` 强制开；
  puppet 网格 `crop_draw_offset_applies()` 仍兜底）。实测 `B灯台` 下沉 402 px
  （台灯/电话消失）、`B沙发` 下沉 229 px（靠背/左扶手/肘垫沉到身后，左手和
  举杯右手肘悬空）；修后与官方 Windows 帧/旧兼容路径逐区一致。依据 =
  `mafei-couch-backrest-20261013` 与用户 2026-12-14 的实机反馈。
- 修复 `3704273480` 发丝/纱衣/泳裤带的“撕裂”重影：骨骼网格层的 `waterwaves`
  默认改为 **amp0**（位移归零），头发/纱衣只跟骨骼动画；平铺图像层仍走参考
  `live`。依据 = 用户截图（红圈）+ 实况帧逐帧统计：水波位移把头发区时域标准差
  从 1.43 抬到 4.26（shape）/8.14（live），泳裤带区从 0.72 抬到 1.49。
  `WE_WAVE_NPHASE=shape|live` 可回旧口径 A/B。
- `.tex` 内嵌 MP4 视频贴图：`Payload::Mp4` 经 C shim（`wv_vtex_*`，内存 AVIO + 软件
  解码 + YUV→RGBA）逐帧解码，后台线程按场景时刻/循环推进，渲染线程用
  `glTexSubImage2D` 上传；同名贴图多图层共享；`WE_VIDEO_TEX=0` 回退跳过。实测
  `3704273480` 的 footagecrate 鸟类图层可见并随场景时间移动/循环。
- 重场景性能：`WE_PERF_STATIC_CACHE` 默认开（本地 26 场景逐字节一致）；新增
  `WE_PERF_AUTO`（默认开）：效果趟 ≥60 的复杂场景自动启用内容包围盒逐层/逐趟剪裁
  （视频贴图层不参与），对象数 ≥25 或声明特效趟 ≥40 的重场景自动融合连续位移特效链。
  `3704273480` 2560×1440 整帧 GPU 34.8→15.7 ms，实机从 17.6–19.6 fps 提升到稳定
  24 fps（144 Hz 整数刷新档）。

## 已确认的决定

1. **壁纸库默认目录**：`${XDG_PICTURES_DIR:-$HOME/Pictures}/Wallpapers`
   （本机为 `~/Pictures/Wallpapers`）。`~/Templates` 不再作为默认；若已存在，保留为
   **旧库次级只读根**，已有壁纸不搬家；新下载进新主目录。
   `WPHUB_LIBRARY_DIRS` 和配置里的 `library_dirs` 仍然优先。
2. **应用 ID**：`io.github.wallpaperhub.WallpaperHub` →
   `io.github.sunrise_valley.WallpaperHub` → `io.github.sunrise_valley.wallpaper_hub`
   （2026-12-19 按 Flathub `io.github.*` 仓库映射规则再调整；后者映射到
   `github.com/sunrise-valley/wallpaper-hub`）。桌面文件、图标、AppStream、托盘、窗口
   `app_id`、cosmic 配置目录一起改；两个旧 ID 的配置启动时都做一次迁移。
3. **跨工坊依赖**：默认**不自动下载**。下载 A 后，在「下载 → 最近任务」的 A 下方显示
   缩进的 `└─ 工坊依赖 B` 和「下载 / 暂不」；A 的属性页始终显示未下载依赖的下载入口。
   保留扫描器与渲染器的跨件修复；删除自动下载队列、闸门和自动上限。
4. **安装路径**：`/usr/bin`、`/usr/lib/systemd/user`、`/usr/share/{applications,icons,doc}`
   本身符合 Debian/FHS；优先修下面 P1 里的元数据、XDG 数据和许可问题。

- **发布 v1.1.4（2026-12-14）**：三套 deb 构建并复核通过（Debian 13 / `libav*61`、
  Kubuntu 24.04 / `libav*60`、Debian forky-cosmic / `libav*63`；均为 `1.1.4`、新
  app_id 文件名、`Section: graphics`、`Depends` 含 `python3`、AppStream 与 desktop
  校验通过，包内 CHANGELOG/元数据日期为 2026-12-14）；校验和见
  `dist/SHA256SUMS-1.1.4`，发布说明见 `dist/release-notes-1.1.4.md`；官网
  `site/` 版本与下载链接已更新到 1.1.4。

## 验证记录（2026-12-13，发布 2026-12-14）

- `we-scene` 45、`we-scene-render` 335、`we-native` 108、`wallpaper-hub` 237
  测试通过（hub 4 个忽略：2 个真网络 + 2 个本机手工审计）。
- `appstreamcli validate --no-net`、`desktop-file-validate`、
  `systemd-analyze verify`、man page `groff` 渲染均通过。
- 打包：`/usr/bin/{wallpaper-hub,we-native,we-ctl}`、`/usr/share/metainfo/`、
  `/usr/share/man/man1/`、新桌面/图标文件名、`Section: graphics`、
  `Depends` 含 `python3` 均已在生成的 deb 中核对。
- 隔离环境启动 1.1.4：UI/托盘启动成功；旧 data 文件、旧 cosmic 配置均迁移到新路径，
  旧配置里的 `default_fps=30` 被新 ID 读到。
- **真机安装 1.1.4 完成**：`dpkg` 1.1.4；新 app_id 的窗口/托盘出现；旧桌面文件和旧
  图标被替换；新 cosmic 配置目录生成且旧配置已复制；`~/Pictures/Wallpapers` 自动创建；
  `we-ctl status` 正常，壁纸 `2269193950` 恢复播放（30 fps / 2560×1440）。
- 安装后发现 `WE_ASSETS_DIR` 对 systemd 服务不可见：unit 已改为读取可选的
  `~/.config/wallpaper-hub/kernel.env`，本机写入该文件后场景正常加载。
- 本机生效库根：`/home/dev/Pictures/Wallpapers` + `/home/dev/Templates`。
- 真库依赖审计：26 条 scene，包内缺失依赖 0。
- 样本场景离线渲染通过，跨件误报 0。
- **未完成**：真实 KDE/其他桌面重登自启动实测；真实 Steam 账号依赖下载/自动重载
  端到端实测。其余 P2 待办已在本轮完成，见「后续验证记录（2026-12-14）」。
- 发布状态：tag `v1.1.4`、三套包、GitHub Release（三套 deb 资产已上传）与官网更新
  均已完成：https://github.com/Sunrise-Valley/wallpaper-hub/releases/tag/v1.1.4

## 后续验证记录（2026-12-14，v1.1.4 之后）

- 测试：`we-scene` 45、`we-scene-render` 338、`we-native` 108、`wallpaper-hub` 237
  （4 ignored）通过；新增 C 解码代码已用 Debian 13（libav 61）与 Ubuntu 24.04
  （libav 60）头文件 `gcc -fsyntax-only` 核对。
- **发布 v1.1.5（2026-12-14）**：三套 deb 构建并复核通过（Debian 13 `8ec2b908…`、
  Kubuntu 24.04 `fecb084f…`、Debian forky-cosmic `75797a7e…`；均为 `1.1.5`、含
  视频贴图/重场景自适应代码、`Section: graphics`、`Depends` 含 `python3`、AppStream
  与 desktop 校验通过）；校验和见 `dist/SHA256SUMS-1.1.5`，发布说明见
  `dist/release-notes-1.1.5.md`；`site/` 版本与下载链接已更新到 1.1.5。
- **发布 v1.1.6（2026-12-14）**：修复 KDE Plasma ordering cycle 后重打三套 deb 并复核
  通过（Debian 13 `e6c4afd2…`、Kubuntu 24.04 `31dbdb01…`、Debian forky-cosmic
  `932fad37…`；均为 `1.1.6`，包内两个 unit 已移除 `After=graphical-session.target`，
  `Depends`、AppStream 与 desktop 校验通过）；校验和见 `dist/SHA256SUMS-1.1.6`，
  发布说明见 `dist/release-notes-1.1.6.md`；`site/` 版本与下载链接已更新到 1.1.6。
  测试：`wallpaper-hub` 237 passed / 5 ignored（含新增
  `manual_dependency_download_e2e`）、`we-native` 108 passed。
- **P2 第 6 项（依赖交互）**：隔离环境（独立 `HOME`/`XDG_RUNTIME_DIR`/
  `WPHUB_LIBRARY_DIRS`，合成 `scene.pkg`，`--no-promo`、`--no-auto-apply`）实机截图
  验收（`scratch/diag/dep-ux/shots/`，未入库）：
  - 下载页（`--page downloads --demo-downloads`）：最近任务父条目下方缩进显示
    `└─ 工坊依赖 2098390419` +「下载」「暂不」；失败任务行有「重试」按钮。
  - 属性页（`--select-id demo-3`）：显示「跨工坊依赖」段、说明与「下载」入口。
  - 自包含壁纸（`--select-id 9990002`）：属性页不出现依赖段；全程未出现扫码/
    登录/网络错误，未点下载时本地扫描不发起工坊下载请求。
  - 当时仍待：真实 Steam 账号端到端下载 B 并在界面观察 A 自动重载（需账号下载，
    本轮未触发；代码路径与 `playing_matches_dir` 单测已核对）。2026-12-14 已用
    Docker 补测真实账号下载/失败隔离/依赖解析，见「Docker 补充验证」。
- **P2 第 9 项（自启动）**：本机只有 COSMIC 会话，不能做真实 KDE 重登；改为核对
  Debian `plasma-workspace` 5.27.5（Bookworm）与 6.3.6 包内
  `/usr/lib/systemd/user/plasma-workspace.target`：两者都由 Plasma 会话启动且
  `Requires/BindsTo=graphical-session.target`、`Before=xdg-desktop-autostart.target`；
  `WantedBy=graphical-session.target plasma-workspace.target` 的 enable 会生成对应
  `*.wants` 链接；`systemd-analyze verify --user` 与两份 unit 通过；README 中英文已
  写明 `enable` 同时覆盖 COSMIC/wlroots 与 KDE Plasma 5.27/6。真实 KDE 容器测试
  在 2026-12-14 Docker 补测中暴露并修复了一个 ordering cycle，见「Docker 补充验证」；
  带真实图形会话的重登仍需在有 KDE 的机器上观察窗口实际出现。
- **P2 第 10 项（视频贴图）**：① 离线 `3704273480` 1280×720 `--t 0/0.5/1.0/1.5/3.0/
  5.0`：图层数 17（开）vs 15（`WE_VIDEO_TEX=0`），鸟群 bbox 随时间从右侧飞过画面；
  t=0 第 0 帧全绿被色键完全抠除（与关闭时逐字节一致）；C 解码帧与 ffmpeg 抽帧尺寸/
  bbox/颜色一致。② 实机隔离内核 `3704273480`：日志出现
  `[视频贴图] ... 1920x1080 30.00 fps / 243 帧 / 8.10s`，图层 17，逐帧上传 60 帧正常。
  ③ 新增 `videotex` 单测 3 条（帧号取整/循环、PTS→帧号、非法/截断 MP4 失败路径）。
- **P2 第 11 项（重场景帧率）**：`WE_PROFILE_PASSES/TOTAL=1` 离线 2560×1440：
  `370` 原整帧 GPU 34.8 ms（31.3 ms 趟链）→ 自适应剪裁 20.4 → 加静态缓存/剪裁 20.4
  → 再融合位移链 15.7 ms。实机隔离内核（2560×1440、144 Hz、背景层被窗口遮挡）：
  基线（无视频/无优化）19.6 fps，仅视频 17.6 fps，默认（视频+静态缓存+重场景自适应
  融合/剪裁）稳定 24.1 fps（`pace_drop=1`、`eff_fps=24.0`，frame 回调间隔 p50 42 ms /
  p95 46 ms / max 49 ms）。本地 26 个场景 A/B：静态缓存全部逐字节一致；自动重场景
  只命中 5 个复杂场景，其中 370 `fuse` 最大差 1/255，286 最大 9，288 少量像素 ≤23；
  其余场景输出不变。30 fps（144 Hz 吸附 28.8）档在无遮挡桌面上 GPU 余量充足（15.7 ms /
  34.7 ms 预算），本机遮挡环境受合成器 frame 回调节流，未单独复测 28.8。

## Docker 补充验证（2026-12-14）

- **环境**：主机安装 `docker.io 28.5.2`；测试镜像 `wphub-test-sid`（Debian sid +
  `ca-certificates`）用于 Steam 测试，`wphub-test-plasma6`（Debian 13 trixie +
  systemd 257 + `plasma-workspace 4:6.3.6-2`）用于自启动测试；脚本与日志在
  `scratch/diag/docker-tests/`（未入库）。
- **P2 第 6 项 — Steam 真实账号依赖下载端到端**：新增 ignored 测试
  `wp::steam::tests::manual_dependency_download_e2e`（`crates/wallpaper-hub/src/wp/steam.rs`），
  在容器内只用本机 token 的临时副本（挂载只读 → 复制进容器 `/tmp`，不写入仓库/日志）：
  1. 无效条目 `9999999999` 以 `DownloadKind::Dependency` 真实请求 → 收到 `Event::Failed`
     （`这个工坊条目没有可下载的 Steam 内容（可能是外链或已失效）`）、隔离目录清理、
     `JOBS` 移除；
  2. 真实账号下载工坊素材 `2098390419`（Asset: Basic Clouds Movement，10 个文件 /
     2.5 MB）→ 导入库根、隔离目录清理、`library::resolve_id_in` 可解析、`deps=[]`；
  3. 合成 A 引用 B 的 `.tex`：B 在库根时 `missing_workshop_deps` 过滤后为空；移走 B
     后列出 `[2098390419]`；放回恢复为空。
  结果：`manual_dependency_download_e2e ... ok`（33.92 s，1 passed）。日志
  `scratch/diag/docker-tests/steam-e2e.log`。说明：Docker 覆盖真实下载/失败隔离/落盘
  依赖解析；图形界面里的「重试」点击与 B 完成后 A 自动重新加载仍由早先隔离 UI 截图、
  `SteamEvent::Done` 代码路径与 `playing_matches_dir` 等单测覆盖，未做 GUI 输入自动化。
- **P2 第 9 项 — KDE/Plasma 自启动目标（真实 Plasma 包）**：
  - **复现 v1.1.5 的真实缺陷**：在 systemd 容器里安装 `dist/...debian13.deb` 后
    `systemctl --user enable wallpaper-hub.service` 确实生成 `graphical-session.target.wants/`
    与 `plasma-workspace.target.wants/` 两处链接，但 `systemd-analyze --user verify` 报
    ordering cycle：`wallpaper-hub.service` 的 `After=graphical-session.target`（以及
    kernel unit 的同一行）与 Plasma 的 `plasma-workspace.target`（`Before=graphical-session.target`
    且 target 对 `.wants` 的隐式排序）冲突，启动事务把 `wallpaper-hub.service/start`
    删除，hub 保持 `inactive`。复现日志：
    `scratch/diag/docker-tests/kde-original-1.1.5-repro.log`。
  - **修复**（`packaging/systemd/wallpaper-hub.service`、
    `packaging/systemd/wallpaper-native-kernel.service`）：两 unit 不再写
    `After=graphical-session.target`，改为
    `After=cosmic-session.target plasma-kwin_wayland.service`（kernel 另加 hub 的
    `After` 由 hub 自己声明），保留 `WantedBy=graphical-session.target plasma-workspace.target`；
    缺失的桌面 unit 由 systemd 忽略。已用修改后的 unit 重打测试 deb（未替换 dist
    发布物）并在干净容器验证：`systemd-analyze --user verify` 对 Plasma 6.3.6 与
    5.27.5 target 均通过；`enable` 双链接存在；容器重启模拟重新登录后 lingering
    user manager 与链接仍在；以依赖方式拉起 `plasma-workspace.target`（直接
    `systemctl --user start` 被 `RefuseManualStart=yes` 拒绝）后，`wallpaper-hub.service`
    被启动并执行 `/usr/bin/wallpaper-hub`（容器无 `WAYLAND_DISPLAY`，进程以 101
    退出并按 `Restart=on-failure` 重启；日志无 ordering cycle），
    `wallpaper-native-kernel.service` 也被拉起。日志：
    `scratch/diag/docker-tests/kde-phase1.log`、`kde-phase2.log`。
  - 容器无 DRM/GPU/图形会话，无法验证窗口在 Plasma 桌面真实出现；修复已随 v1.1.6
    三套 deb 发布（v1.1.5 包内仍是旧 unit，升级到 1.1.6 即可）。

## 复核记录（2026-12-14，麻匪两图）

- `2887537617`（礼服斯卡蒂）：**根因是 TRS scene-graph 下仍叠旧 `cropoffset`
  绘制补偿**（`crop_y×scale×2`）。桌面版原始 scene-graph 已按 origin/size/scale
  把对象摆好，再叠这条会：`B灯台` 下沉 402 px（台灯/电话看不到）、`B沙发` 下沉
  229 px（靠背/左扶手/肘垫落到人物身后）⇒ 左手悬空、左扶手被错位前景和长发挡住、
  举杯的右手肘悬空。用官方 Windows 帧（`artifacts/mafei-couch-backrest-20261013/`）
  和 `WE_CHAIN_MODE=old` 对照确认：TRS 关掉 crop 后与两者逐区一致（`B沙发` 顶
  274、`B灯台` 451；diff mean 1.49 / 0.60%）。已修：TRS 默认不叠 crop
  （`crop_offset_draw_on()` + 单测；`WE_CROP=1` 强制开；puppet 网格另由
  `crop_draw_offset_applies()` 兜底）。之前误判为“沙发/长发 z 序”，已撤掉。
- `3704273480`（夏日影）：`身体---拆分` 的 4 条加法骨骼层（789/842/869/744，
  均 loop、rate 1.0）按真实时间推进。把 t=0/0.45/0.90/1.26 与 preview GIF 海滩段
  （f0/5/10/14）逐格对比，姿势、马尾摆幅与相位一致；髋部/泳裤带/腿环基本静止，
  与 preview 相同。内核实机帧（`scene_t=788.437`）与离线同 t 渲染逐像素对齐
  （除粒子随机项）⇒ 动画数据与内核通路无差异。
- `3704273480` 的**“画面撕裂”**（用户 2026-12-14 红圈：发丝/纱衣边/泳裤带）：
  不是骨骼动画，是角色层 7 条 `waterwaves` 的位移重影——`shape` 档钉住轮廓但
  颜色仍从偏 1–2 px 的 uv 采 ⇒ 细线旁边出现平行浅色“撕开”线。用用户截图相位
  （`scene_t≈101.4`）逐帧复现：`amp0` 后细线恢复单线；头发区时域标准差
  4.26→1.43、泳裤带 1.49→0.72。已把骨骼网格层的默认改为 `amp0`。
- 实机帧率问题见 P2 第 11 项（约 19.6 fps，摆动会顿）。

## P1 — 发布 / 上架软件中心前

### 1. 壁纸默认目录迁移到 `~/Pictures/Wallpapers`

> 已包含在 v1.1.4（2026-12-13，已验收）。

- [x] `crates/wallpaper-hub/src/wp/library.rs`：默认根改为
      `${XDG_PICTURES_DIR:-$HOME/Pictures}/Wallpapers`（`XDG_PICTURES_DIR` 从
      `~/.config/user-dirs.dirs` 读取，缺省 `~/Pictures`）。
- [x] `crates/we-native/src/library.rs`：同一份规则（内核不能依赖界面配置）。
- [x] `crates/we-scene-render/src/lib.rs` 的 `cross_item_roots`：加入新默认根，保留
      `~/Templates` 作为 legacy 候选。
- [x] `~/Templates` 存在时作为**次级根**继续扫描；下载/导入仍只进新主目录。
      不自动移动用户数据。
- [x] 设置页显示实际壁纸目录，并加「打开壁纸目录」按钮；README/PACKAGING/测试同步。
- [x] 验收：已有 `~/Templates` 里的 26 条壁纸升级后仍可见可播；全新用户自动创建
      `~/Pictures/Wallpapers`；自定义 `library_dirs` / `WPHUB_LIBRARY_DIRS` 不受影响。

### 2. 统一 `XDG_DATA_HOME`

> 已包含在 v1.1.4（2026-12-13，已验收）。

- [x] 界面与内核统一走一个 `data_dir()`：`$XDG_DATA_HOME/wallpaper-hub`，
      未设置时 `$HOME/.local/share/wallpaper-hub`。
- [x] 覆盖：`prop_overrides.json`、`scene_fps.json`、`presets.json`、`library_dirs`、
      `steam_token.json`、内核 `app_state`。现状是 token 已走 XDG，其余硬编码
      `$HOME/.local/share`。
- [x] 旧路径迁移：新目录不存在且旧目录存在时，复制/移动状态文件；不移动壁纸。
- [x] 验收：`XDG_DATA_HOME=/tmp/x` 启动后，所有状态/token 都在
      `/tmp/x/wallpaper-hub`，`~/.local/share/wallpaper-hub` 不再新增文件。

### 3. 应用 ID 重命名与配置迁移

> 已包含在 v1.1.4（2026-12-13，已真机验收）。

- [x] 新 ID：`io.github.sunrise_valley.WallpaperHub`（随后于 2026-12-19 改为
      `io.github.sunrise_valley.wallpaper_hub`）。
- [x] 更新：`resources/app.desktop`、`resources/app.metainfo.xml`、hicolor 图标文件名、
      `tray.rs`、`win_activate.rs::APP_ID`、`app.rs` 的 `APP_ID` 与测试、`build-deb.sh`。
- [x] 启动时若新 cosmic 配置目录不存在、旧
      `~/.config/cosmic/io.github.wallpaperhub.WallpaperHub` 或
      `~/.config/cosmic/io.github.sunrise_valley.WallpaperHub` 存在，则复制一份。
- [x] 验收：新配置目录生效；旧配置项（库目录/筛选/色彩等）没有丢；托盘和窗口
      `app_id` 与新桌面文件一致。

### 4. 安装 AppStream 元数据并修正内容

> 已包含在 v1.1.4（2026-12-13，已验收）。

- [x] `resources/app.metainfo.xml` 安装到 `/usr/share/metainfo/`。
- [x] 修正过期内容：`project_license`（原为 GPL-3.0-only）、`github.com/local/...` URL、
      remote 占位图标、分类（`Graphics` + `Utility`）、截图/版本说明。
- [x] 用 `appstreamcli validate` 验证；打包脚本在工具存在时做非致命校验。
- [x] 验收：验证通过；Discover/GNOME Software 能显示名称、描述、图标和许可证。

### 5. 统一许可元数据

> 已包含在 v1.1.4（2026-12-13，已验收）。按项目既有 MIT 许可把四个文件的 SPDX 头改为 MIT；
> `LICENSE`、Cargo、`packaging/copyright`、AppStream 一致。若后续确认这些文件
> 仍有 GPL 来源，需要整体回退并调整项目许可。

- [x] 四个源文件头改为 MIT：`app.rs`、`config.rs`、`wp/workshop.rs`、
      `wallpaper_prefs.rs`（初始导入时就是 MIT，后续提交误改成了 GPL）。
- [x] AppStream `project_license` 改为 MIT。
- [x] 验收：`LICENSE`、`Cargo.toml`、源码 SPDX、`packaging/copyright`、AppStream 五处
      完全一致。

## P2 — 交互与打包 polish

### 6. 跨工坊依赖改成用户确认

> 已包含在 v1.1.4（2026-12-13）：自动下载队列已删除，保留下载页树形待办和属性页入口。
> 仍需要真机验证下载/暂不/重试/重新应用（见下方未勾验收项）。

- [x] 保留：`wp::deps` 流式扫描、`we-scene::Pkg::parse_stream`、渲染器「本包优先 +
      多库根查找」修复。
- [x] 删除：自动依赖队列、依赖层级/大小上限、全局占用表和依赖闸门。
- [x] 新增 App 状态：待办依赖（父 id、依赖 id、标题）和选中壁纸的缺失依赖缓存。
- [x]「下载」页：A 的最近任务行下方缩进显示 `└─ 工坊依赖 B` + 「下载」「暂不」；
      「暂不」只收树形行，属性页仍然显示。
- [x] 属性页：选中 scene 壁纸时扫描本包（流式，毫秒级），只显示**库根里也没有**的依赖；
      每项提供下载按钮。
- [x] 依赖下载走独立模式：允许没有可播放内容的素材包，但保留全部安全校验。
- [x] B 完成后：清除所有指向 B 的待办、刷新列表；若 A 正在播放，重新 apply A。
- [x] 验收（隔离环境截图）：自包含壁纸不出现提示；缺 B 时树形行和属性页入口都出现；
      不点下载不会产生任何网络请求；失败任务显示「重试」按钮。
- [x] Docker 真实 Steam 账号端到端（2026-12-14）：无效条目失败隔离/清理、真实素材 B
      `2098390419` 下载（10 文件 / 2.5 MB）与库根解析、合成 A 的缺 B → `[B]` / B 落盘 →
      `[]` 扫描判据全部通过（见「Docker 补充验证」）。
- [ ] 图形界面手工确认：失败任务「重试」点击与 B 完成后 A 自动重新加载（Docker 无
      显示/输入自动化；`SteamEvent::Done` 清待办、刷新列表、播放中的父壁纸重新 apply
      由代码路径与 `playing_matches_dir` 单测覆盖）。

### 7. `we-ctl` 与安装内容一致

> 已包含在 v1.1.4（2026-12-13，已验收）。

- [x] 安装 `/usr/bin/we-ctl`（Python 3 标准库，20 KB）。
- [x] README 同时说明源码树路径 `scripts/we-ctl`。
- [x] 验收：装包后 `we-ctl status` 能连上内核。

### 8. 桌面条目与文档 polish

> 已包含在 v1.1.4（2026-12-13，已验收；`lintian` 未安装）。

- [x] `.desktop` 分类调整为 `Graphics;COSMIC;`。
- [x] Debian `Section:` 改为 `graphics`。
- [x] 新增 `wallpaper-hub(1)`、`we-native(1)`、`we-ctl(1)`。
- [x] 验收：`desktop-file-validate`、`lintian`（若可用）无相关警告。

### 9. 自启动目标验证

- [x] `wallpaper-hub.service` 增加 `WantedBy=plasma-workspace.target`，
      与 `graphical-session.target` 并存。
- [x] 对照 Debian 12/13 `plasma-workspace` 5.27.5 / 6.3.6 包内
      `plasma-workspace.target`：两者都由 Plasma 会话拉起、
      `Requires/BindsTo=graphical-session.target`，`WantedBy` 链接有效；
      `systemd-analyze verify --user` 通过；README 中英文已说明 `enable` 同时覆盖
      COSMIC/wlroots 与 KDE Plasma 5.27/6。
- [x] 验收：文档明确说明需要 `systemctl --user enable`，且 enable 会同时写入
      `graphical-session.target.wants` 与 `plasma-workspace.target.wants`。
- [x] Docker + 真实 Plasma 6.3.6 systemd 容器（2026-12-14）：发现 v1.1.5 unit 与
      `plasma-workspace.target` 的 ordering cycle 并修复源 unit；修复后 enable 双链接、
      verify（6.3/5.27 target）、容器重启模拟重新登录、依赖拉起 target 并执行 hub
      全部通过（见「Docker 补充验证」）。
- [ ] 在带真实图形/GPU 的 KDE 会话里注销重登观察界面与内核实际出现（容器只验证到
      systemd 目标与 ExecStart；修复已随 v1.1.6 包发布）。

### 10. `.tex` 内嵌 MP4 视频贴图

- [x] 新增 `.tex` 内嵌 MP4 逐帧视频贴图路径：`c/av_decode.c` 的 `wv_vtex_*`
      （内存 AVIO + libavformat/libavcodec 软件解码 + YUV/NV12/RGB→RGBA）+
      `videotex.rs` 后台线程按场景时钟/循环解码 + 渲染线程 `glTexSubImage2D` 上传；
      同名贴图多图层共享，`WE_VIDEO_TEX=0` 回退跳过。
- [x] 验收：`3704273480` 离线与实机均建出视频图层（图层 15→17），footagecrate
      鸟类图层可见并随场景时间移动/循环；新增帧号/循环单测 2 条。

### 11. 重场景实机帧率低于目标（2026-12-14 发现）

- [x] `3704273480`（麻匪 夏日影）在 2560×1440 实机 `we-ctl status` 显示
      `fps=30 / eff_fps=24 / pace_drop=1`，实测约 **19.6 fps**；场景时间仍按真实
      时间推进，所以头发/纱衣的摆动会一顿一顿（不是动画数据错误）。
- [x] 用 `WE_PROFILE_PASSES=1 WE_PROFILE_OUT=...` 在 2560×1440 下做逐趟剖析：
      整帧 GPU 34.8 ms（趟链 31.3 ms）。落地：静态层缓存 `WE_PERF_STATIC_CACHE`
      默认开；重场景自适应 `WE_PERF_AUTO`（默认开）——趟数 ≥60 自动启用逐层/逐趟
      内容包围盒剪裁（视频贴图层不参与），对象数 ≥25 或声明特效趟 ≥40 自动融合连续
      位移特效链（`WE_FUSE_SHIFT=0` 可单独关）。`370` 整帧 GPU 降到 15.7 ms。
- [x] 验收：2560×1440 实机默认配置稳定 **24.1 fps**（144 Hz 整数刷新档、`pace_drop=1`；
      frame 回调间隔 p50 42 ms / p95 46 ms / max 49 ms，无节拍抖动）；较基线 19.6 fps
      提升约 23%。30 fps 档（144 Hz 吸附 28.8）在无遮挡桌面的 GPU 余量已足够
      （15.7 ms / 34.7 ms 预算），但本机遮挡桌面受合成器回调节流未单独复测。
