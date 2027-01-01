# 更新日志 / Changelog

本项目的重要变更都记录在这里。格式遵循
[Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循
[语义化版本](https://semver.org/lang/zh-CN/)。

## [1.1.16] - 2027-01-01

### Added — Wallpaper Engine 2.9：Water Overlay 与 Quick Effects 兼容回退

* 新增 clean-room 内置兼容效果 **Water Overlay**（`effects/wateroverlay/`、`materials/effects/wateroverlay.json`、`shaders/effects/wateroverlay.{vert,frag}`）：按官方文档实现重叠波浪扰动、透明度遮罩与边缘收敛（边框像素保持不动），支持 `scale` / `strength` / `animationspeed` 参数键（并兼容 `speed` 别名）。
* 新增 **Quick Effects** 12 个文档预设的兼容回退资产：效果类预设 Depth parallax、Heat Haze、Water Ripple、Cloud Motion、Reactive fog、Light Shafts 与 Underwater（映射 Water Overlay）；粒子类预设 Snow、Rain、Screen drops、Dust motes、Light sparkle（`particles/quickeffects/` + `materials/quickeffects/`）；另提供 `quickeffects/<preset>/effect.json` 包装路径与 `shaders/quickeffects_common.h` 公共噪声/边缘辅助。
* 渲染器资源解析扩展：特效定义、特效趟材质、粒子预设/子预设与粒子材质在 `scene.pkg` 找不到时回退到内置兼容资产；兼容 `particles/presets/`、`materials/presets/`、`materials/quickeffects/` 与 `quickeffects/<preset>/effect.json` 等价路径及 `quickeffects/` ↔ `effects/` shader 别名。
* 验证：`we-scene-render` 349 passed；合成场景离线渲染确认 Water Overlay 与 6 个效果预设 0 跳过、时间动画/鼠标视差/边框固定生效，5 个 Quick Effects 粒子预设成功生成并渲染粒子；真实 2.9 样本验证待后续进行。
* 注：Quick Effects 的控制器 `preset.json`、SceneScript、透视层与 `collisionmodelstatic` 等运行时格式仍留待真实 2.9 样本核对后再补。

### Fixed — 最大化窗口盖住壁纸时后台黑屏/worker 反复重启

* 修复交帧冻结后仍会提交下一帧导致 `eglSwapBuffers` 永久阻塞的问题：`wl_surface.frame` 回调超过 100 ms 且当前有最大化/全屏窗口盖住壁纸时，不再按兜底放行去提交新帧，而是先冻结在最后一帧；窗口恢复后自动解除冻结继续出帧。
* 表面被合成器关闭后重建（锁屏/输出重配）不再从兜底深灰纯色淡入：只有抓到真正旧帧才启动 crossfade，否则首帧直接显示完整新场景，避免最大化遮挡时冻结在近黑过渡帧。
* 关闭 COSMIC/wlroots 每次窗口状态批次的 `[状态]` / `[done]` 刷屏日志（排障时设 `WE_DEBUG_WINDOWS=1` 打开），显著减少 journal 体积。
* 日志实测（2026-12-30~2027-01-01）：最大化遮罩触发 `eglSwapBuffers 已挂 1830 ms` → 冻结；锁屏/输出重配时表面关闭因交帧仍挂着走 exit 76，worker 反复重启并重建场景；崩溃前日志周期出现 `交帧挂满 15000 ms ⇒ 退出 76`。

### Changed — 配速：不再因上游合成器抖动误降帧

* 自适应降帧只在**自身渲染持续超载**时触发：最近窗口至少 60% 帧晚一个刷新，且上屏间隔中位数也超过目标周期。COSMIC Background 层实测的“多数帧精准 + 少量早晚一刷新”模式（中位数仍在目标档）不再被当成渲染不过来，避免 48/60fps 请求被自动连降到 24fps。
* 修复相位校准被饿死：换 fps 后从“连续 30 个间隔都命中目标档”改为固定排空 30 个间隔即开始 Probe；上游抖动下不再永远等不到 `开始校准上屏相位`。校准期间（含排空阶段）不做自适应降档；若扫遍候选仍无干净相位，记录实际偏离比例并停止每 30 秒自动重扫，直到换 fps/场景/策略变化。

### 打包与验证

* 通用 `wallpaper-hub_1.1.16_amd64.deb`（glibc ≥ 2.39，私有 LGPL FFmpeg 8.0.1，sha256 `7bdb15249ec7d1bfdd2ad502f0e3e0effb5d1e7c7bb8f950852a0dc93d86d1f7`）与 `wallpaper-hub-1.1.16-1.x86_64.rpm`（sha256 `45221a09de0494ec92372ec27f0255c7459830e6cbf873482e8c22f84195067c`）；包内 145 个 fallback 资产文件与源码一致，AppStream/desktop 校验及从包内提取的 `we-native`/`wallpaper-hub --version`（`PATH=/nonexistent`）通过。
* 测试：`we-core` 18 passed（1 ignored）、`we-protocol` 7、`we-scene` 45、`we-scene-render` 349、`we-native` 129、`wallpaper-hub` 237 passed（6 ignored）；本地安装 `1.1.15+local.7` 后内核/Hub 服务重启正常，最大化窗口低帧模式下 `commit_pending_ms=0`、无 worker 重启。

## [1.1.15] - 2026-12-25

### Changed — 仅使用内置兼容资产；许可证改为 MIT-NC；内核随 UI 退出停止

* 内核服务生命周期重新绑定 UI 后台：关闭主窗口仍收起窗口、UI 留在托盘，内核继续渲染；托盘「退出」/ SIGTERM / 停止 `wallpaper-hub.service` 时，`kernel::shutdown` 会停止内核服务并关闭壁纸；systemd 内核 unit 增加 `PartOf=wallpaper-hub.service` + `After=wallpaper-hub.service`，UI 服务停止/重启时同步传播；手动启动的 `we-native` 通过控制面 `quit` 一并停止。设置页的「重启内核服务」仍独立可用。
* 修复从桌面图标直接启动 UI 时内核启动失败：桌面启动的 UI 是独立进程而非 `wallpaper-hub.service`，内核 unit 若使用 `BindsTo=wallpaper-hub.service`，`systemctl start kernel` 会反向拉起 hub service，重复实例经单实例 socket 退出后又触发 `BindsTo` 把内核停掉；改为 `PartOf` + UI 退出钩子显式停止后，桌面启动与 service 启动两条路径都能正常显示并随 UI 退出关闭内核。
* 移除外部 assets 查找：渲染器不再读取 `WE_ASSETS_DIR`，也不再扫描原生 / Flatpak / Snap Steam 及 `libraryfolders.vdf` 中的 Wallpaper Engine assets；资源解析顺序固定为 `scene.pkg` 自带资源 → 内置兼容资产（`/usr/share/wallpaper-hub/assets-fallback/`）。`we-core::steam` 只保留 Steam 工坊内容目录发现与 VDF 解析；缺失 shader 的错误信息同步更新。
* 项目许可证由 MIT 改为 MIT Non-Commercial（MIT-NC，SPDX `LicenseRef-MIT-NC`），覆盖源码、内置兼容资产与原创 artwork；`LICENSE`、Cargo 清单、源文件 SPDX 头、AppStream、RPM/deb copyright、README/官网/文档同步更新。第三方组件保留各自许可（vendored protobuf 的 MIT、COSMIC 协议许可、Rust 依赖清单、私有 FFmpeg 的 LGPL-2.1-or-later 不变）；v1.1.14 及更早版本仍按 MIT 发布。
* 更新 fallback 资产 README/生成器及 PNG 元数据为 MIT-NC；重新生成纹理仅变更 `License` 元数据，像素内容不变。
* 补全内置兼容资产细节（不修改渲染器程序参数与默认值）：`common_composite.h` 为 `g_CompositeAlpha`/`g_CompositeOffset`/`g_CompositeColor` 补齐参数键与默认值注解，修复 `blur_combine` 的 `compositecolor` 未映射、合成颜色默认 0 导致整屏后处理发黑；`passthrough.vert` 补齐 `TRANSFORM` 分支，默认走裸裁剪坐标修复 `fullscreenlayer` 偏移/只覆盖左上角；`genericparticle.frag`/`genericropeparticle.frag` 补齐参数键、默认值与范围元数据。离线验证 2861113973（ICE）、3571777169、3299815325 三个整屏后处理场景黑块消失、整屏模糊正常，粒子渲染输出逐字节不变。
* 内置贴图改为按参考样本对照复刻：新增 `scripts/rebuild_reference_assets.py`，将解码后的参考贴图通道布局转换为 fallback 使用的 RGBA8888 并做轻微重绘，重建 25 张粒子贴图以及 `util/perlin_256`、`util/noise` 与两张 gradient；`particle/fog/fog1`、`particle/smoke/smoke2` 恢复参考云雾/烟团形态与平滑序列帧，`particle/misc/wave` 修正为参考的 32 帧（8x4、64x64）并更新元数据；常量工具贴图与 `util/clouds_256` 保持程序化生成。旧 `scripts/gen_fallback_assets.py` 默认不再覆盖已发布贴图。

### 打包与验证

* 通用 `wallpaper-hub_1.1.15_amd64.deb`（glibc ≥ 2.39，私有 LGPL FFmpeg 8.0.1，sha256 `43f4597d713eb6ad8416b01a257f39a02f10e6c455498fd492f44ed4d84be912`）与 `wallpaper-hub-1.1.15-1.x86_64.rpm`（sha256 `6cee844b10c0fede7009d4e63e907ce54b8b26403b0fa534ff94baaca9b70416`）；包内 98 个 fallback 资产文件与源码一致，AppStream/desktop 校验及 `we-native`/`wallpaper-hub --version`（`PATH=/nonexistent`）通过。
* 测试：`we-core` 18 passed（1 ignored）、`we-protocol` 7、`we-scene` 45、`we-scene-render` 347、`we-native` 127、`wallpaper-hub` 237 passed（6 ignored）。

## [1.1.14] - 2026-12-22

### Added — 开箱即用内置兼容渲染资产

* 新增 `crates/we-scene-render/assets-fallback/`（安装到 `/usr/share/wallpaper-hub/assets-fallback/`）：本项目原创的 MIT 许可 clean-room 兼容资产，包含 `genericimage2/3/4` 基础图像 shader、`genericparticle`/`genericropeparticle` 粒子 shader、`composelayer`/`flat`/`passthrough` 工具层 shader、`common.h`/`common_vertex.h`/`common_fragment.h`/`common_blending.h`/`common_blur.h`/`common_composite.h`/`common_particles.h`/`common_pbr.h` 公共辅助实现、最小工具层描述（composelayer/solidlayer/fullscreenlayer），以及由 `scripts/gen_fallback_assets.py` 程序化生成的原创 PNG 纹理（工具贴图、渐变、粒子精灵/序列帧）；不包含任何 Wallpaper Engine 官方代码或资产。
* 渲染器资源解析顺序：`scene.pkg` 自带资源 → 用户本机官方 Wallpaper Engine assets（Steam 自动检测或 `WE_ASSETS_DIR`，保持最高还原度）→ 内置兼容资产。未安装 Wallpaper Engine 的用户现在可以直接显示场景壁纸，不再因缺少 `genericimage2.vert`/`genericimage4.vert` 而黑屏或失败。
* 补强回退渲染还原度：修复 `common_blending.h` 混合模式 20、`common_blur.h` 高斯权重归一化与径向模糊、`common_particles.h` 3D 粒子旋转/朝向；粒子 shader 补齐完整精灵表选帧与 UV V 翻转、粒子贴图/工具层默认纹理解析；shape 支持方形到四边形投影变换，composelayer 透传层恢复全屏采样。抽检场景与官方资产渲染差异显著缩小（如 3704273480 平均绝对差由 ~22/255 降至 ~5.2/255、2887537617 由 ~8/255 降至 ~4.6/255、2481886649 降至 ~0.5/255）。
* 本地 26 个场景在完全隔离官方 assets 的离线回退测试中全部成功渲染（25 个场景全部特效趟建成、0 跳过；1 个场景仅保留原有 `q4_velvet_viz` 跳过项）。
* 安装包新增 `/usr/share/wallpaper-hub/assets-fallback/`；文档与 `THIRD_PARTY_NOTICES.md` 同步说明官方资产仍不随包分发、内置兼容资产为 MIT 原创实现。

### 打包与验证

* 通用 `wallpaper-hub_1.1.14_amd64.deb`（glibc ≥ 2.39，私有 LGPL FFmpeg 8.0.1，sha256 `61b6a9cf82fa4a84b24d5cb47f019853ce09fa1cc4d7fb83d00b590219c46a04`）与 `wallpaper-hub-1.1.14-1.x86_64.rpm`（sha256 `507d289866acf1d0771c9305fb3be7acfe05b449a75d4d5ad50498e3ab42948f`）；包内 98 个 fallback 资产文件与源码一致，AppStream/desktop 校验及 `we-native`/`wallpaper-hub --version`（`PATH=/nonexistent`）通过。
* 测试：`we-core` 23、`we-protocol` 7、`we-scene` 45、`we-scene-render` 347、`we-native` 127、`wallpaper-hub` 237 passed（6 ignored）；本地安装包 `1.1.13+local.5` 后内核与 Hub 服务重启正常，当前壁纸保持显示。

## [1.1.13] - 2026-12-21

### Changed — 模块拆分第一步：共享 we-core / we-protocol

* 新增零外部依赖的共享 crate `we-core`：统一 XDG 路径、`WPHUB_DATA_DIR`、默认/旧版壁纸库根目录、`WPHUB_LIBRARY_DIRS`/状态文件解析、Steam 根目录与 `libraryfolders.vdf` 解析、Wallpaper Engine 内置资产探测；Hub 与内核原来的重复实现改为 re-export，Steam 资产发现与库根规则现在只有一份。
* 新增 `we-protocol`：协议版本常量 `PROTOCOL_VERSION = 1`、`hello` 握手（`{"cmd":"hello"}` → `ok/service/protocol/version/capabilities`）、JSON 转义/字段取值辅助函数以及事件信封格式；内核 worker 与 supervisor 都处理 `hello`（旧内核收到会正常回未知命令，保持兼容），Hub 侧与内核侧共用同一套 `raw_value`/`json_escape`/`num_field`/`bool_field`/`f32_field` 语义。
* `we-scene-render` / `we-native` / `wallpaper-hub` 通过路径依赖使用这两个共享 crate；现有 Cargo.lock 更新（无新增第三方依赖）。测试从 Hub/内核/渲染器重复副本迁到 `we-core`（23 passed）与 `we-protocol`（7 passed），其余测试保持通过。

### Changed — 模块拆分第二步：运行时状态所有权收归内核

* 本地壁纸库根目录新增控制面命令 `{"cmd":"library","roots":[...]}`：界面不再直接写 `$XDG_DATA_HOME/wallpaper-hub/library_dirs`，改为下发 API；supervisor 负责规范化根目录、原子持久化 `library_dirs`、设置运行时根目录并广播给所有 worker，新拉起的 worker 在 `apply` 前自动重放当前根目录；持久化失败会如实回执错误且不改变运行时状态。
* 逐场景属性覆盖快照改由内核所有：`set-prop` 生效后内核把当前场景的完整覆盖表写入 `kernel_scene_props.json`（`flock` 串行化 + 临时文件原子 rename，多屏 worker 并发安全）；内核启动/每次成功 `apply` 场景时只从该快照恢复，不再把 UI 的 `prop_overrides.json` 当运行时状态。旧 `prop_overrides.json` 仅在 `kernel_scene_props.json` 尚不存在时迁移一次（保留旧类型值转字符串口径），损坏的内核快照不会被覆盖。
* 移除内核里已废弃的逐场景 fps 恢复/决策旧代码（fps 只走控制面 `set`）；`WE_RESTORE_APP_STATE=0` 仍可关闭属性快照恢复；`hello` capabilities 增加 `library` / `scene-props`。架构文档同步更新状态归属与磁盘文件表。

### Changed — 模块拆分第三步：Hub 变成纯客户端与状态事件协议

* 内核服务改为独立后台服务：`wallpaper-native-kernel.service` 随图形会话自启（`WantedBy=graphical-session.target plasma-workspace.target`），控制 socket 移至 `$XDG_RUNTIME_DIR/wallpaper-hub/kernel.sock`（旧 `$XDG_RUNTIME_DIR/we-native.sock` 客户端自动兼容回退）；Hub 不再在退出时停止内核——托盘退出/信号只收尾界面自身（`kernel::shutdown` 幂等且只记日志），壁纸继续显示；宿主上 socket 未就绪时仍可由界面请求 `systemctl --user start`，重启内核按钮走 `systemctl --user restart`。
* 控制面新增状态查询与事件流：`{"cmd":"props","scene":"<id>"}` 只读返回内核自有的逐场景属性快照；`{"cmd":"subscribe","events":["status"]}` 由 supervisor 回执后在独立写线程上推送版本化事件信封（`event_line`/`parse_event_header`/`event_data`，约 1 Hz），慢客户端不会阻塞主循环；Hub 订阅 `status` 事件并通过同一 `NativeStatus` 路径刷新界面，不支持 `subscribe` 的旧内核继续用 3 秒轮询兜底。`hello` capabilities 增加 `events`；`we-ctl` 增加 `props <scene-id>` 并适配新 socket 路径。
* 新增 `we-core::paths::{kernel_socket_path, legacy_kernel_socket_path}` 与事件/订阅相关单测；文档、man page 与 systemd unit 同步更新。经评估不再进行 Flatpak 沙箱打包（Flathub 要求应用自包含，而 COSMIC 对沙箱客户端隐藏 layer-shell，宿主内核 + 沙箱 UI 无法满足提交要求）。

### Fixed — 本地全功能测试发现的问题

* 内核重启后 Hub 未重新下发界面设置：事件订阅流断开/连接失败时向 UI 发送合成断开状态（`ok:false`），使 `perf_synced` 复位；重连后重新执行启动同步（fps / 省电策略 / 色彩 / 属性等）。
* 视频/场景音频流刚起播时 PipeWire/WirePlumber 可能按历史记录覆盖首次音量设置（实测日志出现请求 100% 回读 25%）：`set_stream_volume_until` 在回读与请求相差 >1% 时以 80 ms 间隔最多重试 4 次，确保壁纸音量最终生效。

## [1.1.12] - 2026-12-20

功能版本：视频壁纸音轨、多屏频谱单路采集广播、渲染器采样/视频贴图硬解/粒子子层参数补齐，以及 COSMIC 遮挡状态解析修复。

### Changed — 低速模式默认帧率 5 → 6

* 「省电」低速模式默认帧率上限由 5 fps 调整为 6 fps：6 同时整除常见素材帧率 24/30/48/60（每 4/5/8/10 帧取一帧），并且整除 60/90/120/144/180/240/300/360 Hz（整数个刷新/帧）；相比 5 fps 只多 20% 渲染次数，比 8 fps 更省且对 30 fps 素材同样整齐。165 Hz 屏会吸附到 28 个刷新（≈5.89 fps）；偏好 24 fps 素材更细采样时仍可在「设置 → 省电」调到 8（120/144/240 Hz 上精确，60/165/180 Hz 会吸附）。已有配置中保存过的数值保持不变，可用 ±1 调整。

### Added — 音频频谱单路采集、多屏广播

* 多屏频谱改为由 supervisor 统一采集/分析一次，再通过内部 `audio_feed` 命令广播给所有 worker：worker 带 `WE_AUDIO_REMOTE=1` 启动，不再各自 spawn `parec`；每 16 段平均谱 + 左右声道（`g_AudioSpectrum16Left/Right`）约 30 Hz 同步下发，`audio_export` 用于 `own` 模式从音频归属 worker 取谱后转发。
* `audio` 命令的 sink 切换、sink 枚举和顶层 `status.audio` / `status.audio_sink` 都由 supervisor 集中处理；静态频谱（`bands`）仍广播给全部 worker；新拉起或热插拔的 worker 会自动重放当前音频状态并补发当前频谱。
* 采集线程加入代次号：切换 source（monitor/own/off）或 sink 时旧 `parec` 线程立即失效，不会复活成第二路采集。
* 测试：新增 `feed_remote`、协议解析、广播行组装和状态注入单测；mock-wl 双输出集成验证只存在 supervisor 下 1 个 `parec`、两 worker 收到相同频谱、sink 切换/own 模式/静态频谱/关闭清理均正常。

### Added — 渲染器核心能力补全

* `.tex` 采样状态按头部 `flags` 完整落地：`bit0 = noInterpolation` → `GL_NEAREST`，`bit1 = clampUVs` 决定 `CLAMP_TO_EDGE`/`REPEAT`；此前只处理 wrap、过滤恒为 LINEAR。包内/跨件/内置资源/粒子/视频贴图所有上传路径统一走同一采样规则，`WE_TEX_FLAGS=0` 仍可整体回退旧行为。
* `.tex` 内嵌 MP4 视频贴图优先用 VAAPI 硬解（GPU 解码后回读 NV12 再转 RGBA），设备/格式不可用或解码失败时自动回退软件解码；日志标明「VAAPI 硬解」/「软件解码」，`WE_VTEX_HW=0` 可强制软件做 A/B。实测场景 `3704273480` 两路径渲染结果逐像素一致。
* 粒子 `children[]` 补齐子实例变换与触发参数：`origin`（场景像素偏移）、`angles`（并入方向空间）、`scale`（连乘对象缩放/发射器偏移）、`probability`（按父粒子 id 确定性门控事件子层）；事件子层 `eventspawn/eventfollow/eventdeath`、`inherit*fromevent` 与 MDL 动画/挂接此前已实现，同时清理了过时的「未实现」注释。
* 测试：新增 `noInterpolation`/采样选择、`audio_feed` 同类协议、粒子子层字段解析/概率门控/偏移及 VAAPI 视频贴图解析单测；`we-scene-render` 351 passed，`we-native` 138 passed。

### Added — 视频壁纸音轨

* 视频壁纸现在播放视频文件的第一条音频流：ffmpeg 解码为 48 kHz 立体声后经 `pw-cat` 输出，`-stream_loop -1` 与视频同步循环；首帧上屏后才启动音轨，不拖慢首帧。
* 沿用壁纸音频的单路语义：默认主屏单路，可在「设置 → 音频」指定其它已连接输出；`set sound=off` 静音；手动暂停 / 遮挡暂停通过 SIGSTOP/SIGCONT 与视频一起冻结并原位恢复；`terminate` 释放资源；切换声音开关或声音归属、以及配速变化时按视频播放时钟 seek 对齐后重起。
* 音量沿用壁纸音量（属性面板标签由「场景音频」改为「壁纸音频」），仍只作用于内核自己的 PipeWire 流（`pactl set-sink-input-volume`），不碰系统音量；状态 `audio_tracks` / `audio_playing` / `volume` 同时反映视频音轨，无音轨的视频不启动音频进程。
* 0 拷贝视频按目标 fps 逐帧推进（例如源 30 fps、目标 25 fps）时音轨用 `atempo` 按同一倍率变速，保持音画同步。
* 测试：新增 `atempo` / ffmpeg 参数单测；mock-wl 集成测试覆盖视频音轨起播、音量、暂停恢复、开关声音、切换视频与静音视频清理，以及双屏声音归属切换/回退（含实际 PipeWire 流检查）。

### Fixed — COSMIC 遮挡状态解析

* 修复 COSMIC（`zcosmic_toplevel_handle_v1`）窗口状态数组按字节而不是按 32 位值解析的问题：每个 u32 的高 3 个零字节被误认成 `maximized`，导致几乎所有普通窗口都被判定为「最大化窗口」，部分遮挡几乎无法命中，且修改「最大化窗口」动作会影响实际被区域遮挡的窗口。现与 wlroots 共用按 4 字节切分的状态数组解析，并补回归单测。

## [1.1.11] - 2026-12-20

功能版本：Smart Scenes 新增日出日落与系统深浅色条件；多屏壁纸声音可指定输出屏幕（默认仍主屏单路）。

### Added — Smart Scenes 日出日落与深浅色条件

* 自动化页「情景模式」新增「日出日落位置」卡片：填写纬度/经度（-90..90、-180..180，北纬/东经为正），离线用 NOAA 简化公式按当前本地日期计算并显示今日日出/日落时间（极昼/极夜单独处理）。
* 每条情景规则新增两个环境条件：
  * **日出日落**：任意 / 白天（日出到日落）/ 夜晚（日落到次日日出）；未设置有效经纬度时该条件不会命中。
  * **深浅色**：任意 / 浅色 / 深色；通过 XDG Desktop Portal `org.freedesktop.appearance color-scheme` 读取（每 5 秒刷新一次缓存），没有 Portal 的环境下不命中。
* 旧版 `automation.json` 自动兼容（新增字段有默认值，不丢失原规则）；新增太阳时间（赤道/北京/极昼极夜）、昼夜/深浅色匹配、旧配置兼容测试；新增忽略的真实 Portal 读取测试 `manual_portal_theme_e2e`。

### Added — 壁纸声音输出屏幕选择

* 设置 → 音频新增「壁纸声音输出」卡片：默认「跟随主屏（默认）」，也可指定任意已连接输出作为壁纸声音归属屏；其它屏幕（含主屏）静音，始终只保留一路壁纸音轨。指定屏断开时自动回退主屏，重新连接后自动恢复；界面显示当前实际出声屏幕。
* 多屏 supervisor 新增 `sound_owner` 控制命令与运行时 `output_audio` 切换（不重启 worker、不打断画面），状态回报 `sound_owner` / `audio_owner`；配置持久化在 `Config.sound_owner`。worker 新增 `output_audio` 状态字段；场景配乐按需挂载/停止，并修正 `sound=off` 时新场景初次挂载仍可能出声的问题。
* 注：当前实际播放音轨的是场景的 `sound` 对象；视频壁纸音轨尚未实现。

## [1.1.10] - 2026-12-20

维护版本：修复多屏 wlroots 遮挡误休眠与下载重试后「最近任务」残留旧记录，并补充容器化验收记录。

### Fixed

* 多屏 wlroots 遮挡：旧版 sway（1.10）在窗口进入全屏时只发 `output_leave` 而不发
  `output_enter`，导致窗口输出集合变空、被保守判定为“存在于所有屏幕”，全屏在副屏时
  连主屏壁纸也一起终止/休眠。窗口全屏/最大化且输出集合为空时改用最近一次已知输出归属，
  新增单测；已在 sway 1.10.1 双虚拟输出上验证只有全屏所在屏休眠、移回另一屏后正确切换。
* Hub「最近任务」：重试或重新下载同一工坊条目时先清理该 id 的旧记录，避免重试成功后
  列表同时留下旧的失败行（带可再点的「重试」）与新的结果行。

### Tests

* 新增忽略的真网络测试 `wp::steam::tests::manual_subscribe_e2e`：用已保存账号验证无效
  条目订阅失败、订阅后 Steam 订阅列表 `inlist=true`、取消订阅后 `false`，结束时恢复
  初始状态；默认不随常规测试运行。

## [1.1.9] - 2026-12-20

### Added — 工坊页可选订阅

* 工坊详情页下载入口旁新增「同时订阅到 Steam 创意工坊」复选项：**默认不勾选**，下载不会自动订阅；用户主动点击才调用 Steam 原生协议 `PublishedFile.Subscribe#1` / `Unsubscribe#1`。
* 未登录时点击订阅会进入扫码登录队列，登录完成后执行；订阅状态按会话显示（已订阅可点击取消订阅）；失败信息明确显示。

### Changed — 内置私有 FFmpeg 运行时与单一通用 deb

* 安装包不再依赖系统 `ffmpeg`/`libav*`：`packaging/ffmpeg/Dockerfile` 在 Ubuntu 24.04（glibc 2.39）中从固定版本 FFmpeg 8.0.1 源码构建 LGPL 私有运行时（关闭 GPL/nonfree/network，启用 VAAPI），输出 `include/`、`lib/`、`bin/ffmpeg`、`bin/ffprobe` 与许可文本；所有私有库/工具带 `RUNPATH=$ORIGIN`。
* `we-native` 通过 RUNPATH `$ORIGIN/../lib/wallpaper-hub` 加载私有 FFmpeg；新增自动探测随包 `ffmpeg`/`ffprobe` 工具，shm 视频兜底与场景音频也无需用户安装 ffmpeg；`WE_FFMPEG`/`WE_FFPROBE` 覆盖仍保留。
* `packaging/build-deb.sh` 改为接收 `FFMPEG_BUNDLE_DIR`，打包 `/usr/lib/wallpaper-hub/` 私有库和工具（约 24 MB 安装包），`Depends` 不再出现任何 `libav*` 系统包，仅保留 `libva2`/`libva-drm2`/`libdrm2` 等稳定系统依赖，Recommends 去掉 `ffmpeg`；`copyright` / `THIRD_PARTY_NOTICES.md` 增加 LGPL 说明和源码构建方式。
* 改为在 Ubuntu 24.04 基线构建单个通用 `wallpaper-hub_<version>_amd64.deb`，替代原先按 Debian 13 / Kubuntu 24.04 / forky 分打的三个包；已在 Ubuntu 24.04 与 Debian 13 rootfs 中完成解包运行与 `--video-probe` 冒烟验证（软件/VAAPI 解码、私有库与工具均自洽）。

### Added — 跨屏拼接（Span）

* 新增 `span` 控制命令与 Hub 设置页「显示器」卡片入口（拼接所有屏幕 / 关闭拼接），`we-ctl span [all|off|--outputs A,B]` 同步支持；按各输出逻辑位置与尺寸计算虚拟画布，每块屏幕只显示对应切片。
* 场景渲染器在投影取景阶段按虚拟画布切出本输出可见区（`SpanView`），视频（0 拷贝 UV 裁剪 / shm viewport）与图片（CPU 切片）同步支持；span 配置随 `screen_assignments.json` 持久化，输出拓扑变化时自动重算并下发。
* 新增渲染器 span 切片单测与 supervisor 持久化/几何解析测试。

### Added — 省电策略矩阵与设置页「省电」子页

* 设置页新增「省电」标签：部分遮挡 / 最大化窗口 / 全屏窗口 / 锁定屏幕四种状态各自选择正常 / 低速 / 暂停 / 终止；低速帧率上限（1–60 fps）和部分遮挡面积阈值（1–100%）可调，配置持久化并在连上内核时自动下发。
* 内核改为按优先级（锁屏 > 全屏 > 最大化 > 部分遮挡）计算当前状态与动作：
  * 低速：只降低渲染配速，不暂停视频/音频；
  * 暂停：停止出帧并 SIGSTOP/静音解码与音频（原行为）；
  * 终止：释放渲染器、EGL 表面、解码器、音频和层壳表面，条件解除后自动重新 `apply` 原壁纸并恢复帧率；
  * 部分遮挡在 COSMIC/KDE 按窗口几何覆盖率判断（可设阈值）；wlroots 协议没有窗口几何，只能检测全屏/最大化；锁屏由 supervisor 每 2 秒查询 logind `LockedHint` 并广播给 worker。
* 旧的 `set sleep=` 仍兼容，但 Hub 下发 `sleep_policy` 后以矩阵为准；status 回报 `policy_state` / `policy_mode`。
* 新增内核单测覆盖策略优先级、命令解析、KDE 几何覆盖率和旧选项映射。

### Added — 播放列表、配置档与情景模式

* Hub 新增「自动化」页，状态保存在 `$XDG_DATA_HOME/wallpaper-hub/automation.json`：
  * 播放列表编辑器：新建/删除/重命名、从当前选中的壁纸添加条目、上下移动、移除条目；顺序（播完停）/循环/随机三种模式，切换间隔可按 30 秒调整；可启用（所有屏幕或指定屏幕）或停止轮播。
  * 配置档：把当前各屏幕的壁纸/播放列表布局保存为命名配置档，可一键应用、重命名、删除；新接入屏幕自动补应用。
  * 情景模式（Smart Scenes）：按顺序匹配时间段（支持跨午夜）、星期、电源（任意/外接/电池）、显示器组合，命中后切换配置档或播放列表；规则变化时才切换，不反复覆盖手动修改；支持启用/停用、排序、编辑条件。
* 手动应用壁纸/取消屏幕绑定会解除对应的播放列表自动轮播控制（按屏取消时记录静态覆盖，避免默认播放列表下一拍覆盖回来）。
* 新增 6 条自动化单测（持久化与规范化、列表模式推进、情景条件与优先级、时间/星期边界、删除/手动覆盖清理、sysfs 电源读取）。

### Fixed — 内置 `effects/shimmer` 不再跳过

* HLSL 兼容层新增「窄形参实参补 swizzle」：当已知宽度的向量变量（如 `varying vec4 v_TexCoord`）传给用户自定义函数的窄向量形参（如 `vec2 rotateVec2(vec2 v, float r)`）时自动补 `.xy`/`.xyz`；覆盖此前 `effects/shimmer` 的 `rotateVec2(v_TexCoord, ...)` 编译失败。
* 离线渲染 `3704273480` 实测 68 趟特效全部建成、0 趟跳过（原先跳过 `shimmer`）；新增单测，其他场景逐字节回归测试通过。

## [1.1.8] - 2026-12-20

### Changed — 移除内置官方资产，改为自动检测 Steam 目录

* 仓库与安装包不再携带 Wallpaper Engine 官方内置资产（`we-assets/` 已移除；
  `packaging/build-deb.sh` 不再打包）。引用引擎内置 shader/model 的场景现在需要
  用户本机已通过 Steam 安装 Wallpaper Engine（app 431960）。
* 渲染器自动检测 `WE_ASSETS_DIR`（显式覆盖，存在才生效）→ 原生 Steam
  （`~/.local/share/Steam`、`~/.steam/steam`、`~/.steam/root`、`~/Steam`）→
  Flatpak Steam（`~/.var/app/com.valvesoftware.Steam/...`）→ Snap Steam，并解析
  `steamapps/libraryfolders.vdf` / `config/libraryfolders.vdf` 里的额外库路径
  （兼容新版 `"path"` 与旧版数字键格式），查找
  `steamapps/common/wallpaper_engine/assets`。
* 缺失 shader 时的错误信息会明确提示安装 Wallpaper Engine 或配置 `WE_ASSETS_DIR`；
  新增 6 条 resolver 单测（显式覆盖、失效回退、VDF 额外库、Flatpak/Snap、旧版 VDF
  转义、缺失路径）。
* README 中英文、官网中英文、AppStream、deb 描述、man page、systemd unit 注释、
  `THIRD_PARTY_NOTICES.md`、`packaging/copyright` 与 `docs/PACKAGING.md` /
  `BUILDING.md` / `COMPATIBILITY.md` 均显著标注「不包含官方资产、需本机 Steam
  安装的 Wallpaper Engine 提供」及自动检测规则。

### Changed — 多屏主屏切换

* 输出变化导致主屏切换时，supervisor 只重启旧主屏与新主屏 worker（用于切换音频与全局指针归属），其余副屏 worker 保持运行，不再重启全部屏幕；新增单测覆盖选择逻辑。

## [1.1.7] - 2026-12-19

### Added — `we-ctl` 多屏支持

* `scripts/we-ctl` 补齐多屏控制：`apply-image` / `apply-video` / `apply-scene` /
  `set` / `set-prop` / `mouse` 支持 `--output <屏幕>`（单屏）与 `--outputs A,B`
  （多屏，逗号分隔；`all`/`*` = 所有屏幕），选项可放在命令任意位置；新增
  `unassign [--output | --outputs]` 取消逐屏绑定并回到默认壁纸（省略目标 =
  清除所有逐屏绑定）。`dump --output` 仍保持「抓取合成后输出帧」开关语义。
  同步更新 `we-ctl(1)` 与 `we-native(1)` / `wallpaper-hub(1)` 版本信息。

### Added — KDE / wlroots 遮挡休眠

* 遮挡休眠不再只支持 COSMIC：启动时按合成器选择一种窗口状态协议——
  COSMIC `zcosmic_toplevel_info_v1`、wlroots `zwlr_foreign_toplevel_manager_v1`
  （sway / Hyprland / Wayfire 等，state 含 fullscreen/maximized/minimized 与
  output_enter/output_leave）、KDE Plasma `org_kde_plasma_window_management`
  v17–18（`window_with_uuid` / `get_window_by_uuid` / `state_changed` /
  `geometry` 绝对逻辑坐标 / `unmapped`，`get_stacking_order` 兜底去重）。
  多屏 worker 按输出过滤窗口：wlroots 用 output_enter/leave，KDE 用窗口几何与
  `zxdg_output_v1` 输出逻辑矩形匹配。旧版 KWin（≤6.7）通过包内隐藏的
  `/usr/share/applications/wallpaper-hub-kernel.desktop` 声明
  `X-KDE-Wayland-Interfaces=org_kde_plasma_window_management` 授权；内核在 KDE
  会话启动时还会读取自身规范可执行路径，若系统条目未覆盖（源码/自定义前缀安装）
  则自动写入用户级 `$XDG_DATA_HOME/applications/wallpaper-hub-kernel.desktop`
  并调用 `kbuildsycoca6/5` 刷新 KService 索引，无需用户手动配置；
  新增单元测试覆盖 wlroots 状态数组、KDE 位域状态、多输出几何匹配与 KDE 授权条目。

### Added — 官方内置资产随包

* 用户下载的 Wallpaper Engine 官方内置 `assets/`（shaders / effects / materials /
  models / fonts 等，约 94 MB；上游 `datasets/` ONNX 数据集未包含）已移入仓库
  `we-assets/`，打包时安装到
  `/usr/share/wallpaper-hub/we-assets/`。渲染器自动按可执行文件前缀/源码树查找，
  无需配置 `WE_ASSETS_DIR`；仅当 `WE_ASSETS_DIR` 指向存在的目录时才作为覆盖，
  不存在的旧路径会被忽略。版权与许可归属见 `we-assets/README.md` 和
  `THIRD_PARTY_NOTICES.md`（不属项目 MIT 许可）。

### Added — 多显示器支持

* 内核改为多屏 supervisor + 每块输出一个单输出 worker：每块屏幕独立渲染
  scene / video / image、独立配速、独立遮挡休眠和逐屏状态；`apply` 支持
  `outputs` 目标，省略或 `"all"` 表示复制到所有屏幕并更新默认，指定屏幕名则只改
  该屏幕；`unassign` 可恢复「跟随默认」。新增 `screen_assignments.json` 持久化
  默认与逐屏绑定，旧 `last-applied` 自动迁移；热插拔保留绑定、worker 意外退出自动拉起。
* 控制面 `status` 新增 `screens` 数组（主屏字段保持兼容）；`set` / `set-prop` /
  `mouse` 支持 `output` / `outputs` 定向。Hub 设置页新增「显示器」卡片（跟随默认 /
  复制到全部），详情面板在多屏时显示「仅 <屏幕名>」按钮；属性/色彩/帧率下发按
  屏幕定向，启动同步逐屏恢复。场景/视频音频只由主屏 worker 播放。

### Changed — 应用 ID

* 应用 ID 调整为 `io.github.sunrise_valley.wallpaper_hub`：按 Flathub 对
  `io.github.*` 的仓库映射规则（`_`→`-`）正好指向现有仓库
  `github.com/sunrise-valley/wallpaper-hub`；桌面文件、图标、AppStream、托盘、窗口
  `app_id` 与 cosmic 配置目录同步更新，旧的两个 ID
  （`io.github.sunrise_valley.WallpaperHub`、`io.github.wallpaperhub.WallpaperHub`）
  的配置在启动时自动复制迁移。

## [1.1.6] - 2026-12-14

### Fixed — KDE Plasma 自启动

* 修复 `wallpaper-hub.service` 与 `wallpaper-native-kernel.service` 在 KDE Plasma
  登录时因 `After=graphical-session.target` 与 Plasma 的 `plasma-workspace.target`
  形成 systemd ordering cycle、导致 `wallpaper-hub.service/start` 被启动事务删除而
  不自动启动的问题。两个 unit 改为按桌面就绪标记排序
  （`After=cosmic-session.target plasma-kwin_wayland.service`，hub 仍排在 kernel
  之后），保留 `WantedBy=graphical-session.target plasma-workspace.target`。
  在 Debian 13 + systemd 257 + `plasma-workspace 6.3.6` 容器中验证 `enable` 双链接、
  `systemd-analyze --user verify` 与依赖拉起 target 均通过。

### Added — 测试

* 新增默认忽略的 Steam 依赖下载端到端测试
  `wp::steam::tests::manual_dependency_download_e2e`（无效条目失败隔离、真实工坊
  素材下载与落盘、缺失依赖扫描判据）。

## [1.1.5] - 2026-12-14

### Added — `.tex` 内嵌 MP4 视频贴图

* `Payload::Mp4` 贴图（如 `3704273480` 的 footagecrate 鸟类）现在按场景时钟逐帧
  软件解码（`c/av_decode.c` 的 `wv_vtex_*`：内存 AVIO + libavformat/libavcodec +
  YUV/NV12/RGB→RGBA；后台线程按需解码，渲染线程 `glTexSubImage2D` 上传），同名贴图
  被多个图层引用时共享同一解码器。`WE_VIDEO_TEX=0` 可回退为跳过该层。

### Changed — 重场景性能

* 静态层缓存（`WE_PERF_STATIC_CACHE`）默认开启；本地 26 个场景静态帧对比逐字节一致。
* 新增重场景自适应（`WE_PERF_AUTO`，默认开）：效果趟数 ≥60 的复杂场景自动启用逐层/
  逐趟内容包围盒剪裁（视频贴图层不参与剪裁与静态冻结）；对象数 ≥25 或声明特效趟
  ≥40 的场景自动融合连续位移特效链（`WE_FUSE_SHIFT=0` 可单独关）。
  实测 `3704273480` 2560×1440 整帧 GPU 34.8 → 15.7 ms，实机 17.6–19.6 → 稳定
  24.1 fps（144 Hz 遮挡桌面整数刷新档）；普通场景保持原样。

### Changed — 文档

* README 中英文补充 `systemctl --user enable` 同时为 `graphical-session.target`
  （COSMIC / wlroots）与 `plasma-workspace.target`（KDE Plasma 5.27 / 6）创建
  自启动链接的说明；`.tex` 内嵌 MP4 视频贴图已从已知限制移入功能列表。

## [1.1.4] - 2026-12-14

### Changed — 路径与安装

* 壁纸库默认目录改为 `${XDG_PICTURES_DIR:-$HOME/Pictures}/Wallpapers`
  （本机 `~/Pictures/Wallpapers`）；旧的 `~/Templates` 若存在会作为**次级目录**继续
  扫描，已有壁纸不搬家。下载/导入进新的主目录。
* 应用数据统一走 `XDG_DATA_HOME`（默认 `~/.local/share/wallpaper-hub`）；
  旧 `~/.local/share/wallpaper-hub` 里的状态文件会复制到新位置，不覆盖已有文件。
* 应用 ID 改为 `io.github.sunrise_valley.WallpaperHub`；桌面文件/图标/托盘/窗口
  `app_id` 同步更新，旧 cosmic 配置目录自动复制到新 ID 下。
* 安装 AppStream 元数据到 `/usr/share/metainfo/`，并修正许可证、项目 URL、图标、
  分类、截图和版本说明；软件中心现在能显示完整条目。
* `we-ctl` 安装到 `/usr/bin`（依赖 `python3`）；新增 `wallpaper-hub(1)`、
  `we-native(1)`、`we-ctl(1)` man page。
* Debian `Section` 改为 `graphics`；桌面分类改为 `Graphics;COSMIC;`；
  `wallpaper-hub.service` 额外挂到 `plasma-workspace.target`。
* 内核 systemd 服务读取可选的 `~/.config/wallpaper-hub/kernel.env`，方便为需要内置
  shader/model 的场景设置 `WE_ASSETS_DIR`（不打包任何引擎资产）。
* 四个源文件的 SPDX 头从 `GPL-3.0-only` 统一为项目实际的 MIT 许可；`LICENSE`、
  Cargo、`packaging/copyright` 与 AppStream 现在一致。
* 设置页显示实际库根目录，并新增「打开壁纸目录」按钮。

### Changed — 跨工坊引用

* 跨工坊贴图不再只查 Steam 工坊目录：优先使用场景包内自带的副本（WE 通常会把素材
  复制进包），包内没有再依次查同级目录、`WPHUB_LIBRARY_DIRS`、库根状态文件、
  `~/Pictures/Wallpapers`、旧的 `~/Templates` 和 Steam 工坊目录。

### Added — 缺失依赖提示

* 下载 A 完成后扫描 `scene.pkg`，只把**包内确实没有**的跨工坊引用列出来：
  下载页在 A 的最近任务下方缩进显示 `└─ 工坊依赖 B`（下载 / 暂不），A 的属性页
  也始终提供下载入口。不会自动下载，也不会订阅这些作品。
* 依赖下载允许没有可播放内容的素材包，但保留符号链接、脚本、可执行文件和大小上限等
  全部安全检查；B 完成后若 A 正在播放，会自动重新应用 A 让跨件素材生效。

### Fixed — 渲染日志

* 自包含的场景不再对包内已有的跨工坊素材误报「依赖缺失」；确实无法静态解码的
  视频贴图（`.tex` 内嵌 MP4）现在会明确标注，而不是笼统说成缺少工坊作品。

### Fixed — 场景对象被 `cropoffset` 补偿推走（沙发/扶手/台灯）

* 桌面版原始 scene-graph（`WE_CHAIN_MODE=trs`，默认）已经按 `origin`/`size`/`scale`
  把对象摆好；旧的 `cropoffset` 绘制位移 `crop_y×scale×2` 再叠上去，会把裁剪对象
  整体推走。实测 `2887537617`：`B灯台` 下沉 402 px（台灯/电话整块消失）、
  `B沙发` 下沉 229 px（靠背/左扶手/肘垫落到人物身后，左手和举杯的右手肘悬空）。
  现在 TRS 路径默认**不再叠**这条位移（puppet 网格即使在 `WE_CROP=1` 下也不叠，
  `WE_CROP_MESH=0` 回旧）；旧兼容路径 `WE_CHAIN_MODE=old` 仍保留这条补偿。
  `WE_CROP=1` 可强制开做 A/B。修后与官方 Windows 帧、旧兼容路径逐区一致
  （`B沙发` 顶 274 vs 官方 259；`B灯台` 451 vs 旧路径 451）。

### Fixed — 角色水波重影/撕裂

* 骨骼（puppet）网格层上的 `waterwaves` 默认改为 **amp0**（位移项归零），头发、
  纱衣、泳裤带只跟骨骼动画走。原 `shape` 档固定轮廓、但颜色仍从位移后的 uv
  采样，细线旁会出现平行的浅色“撕开”线（`3704273480` 用户圈图的发丝/纱衣边/
  泳裤带）。实况帧统计：头发区时域标准差 4.26（shape）/8.14（live）→ 1.43，
  泳裤带 1.49 → 0.72。平铺图像层仍是参考 `live`；`WE_WAVE_NPHASE=shape|live`
  可回旧口径 A/B。

## [1.1.3] - 2026-12-13

### Changed — 合规

* 粒子系统第二轮清理：移除注释里的旧实现/参照名称、源码路径和对比措辞；噪声、音频响应、
  涡旋和控制点吸引的说明改为标准行为描述，测试/内部标识保持中性命名。渲染行为不变。

## [1.1.2] - 2026-12-12

### Changed — 渲染与来源

* Bloom 改为独立实现（亮度阈值 + 可分离二项式模糊 + 加法合成），不再嵌入第三方
  shader 源码；观感接近原实现，但不保证逐像素一致。
* 清理代码与文档中的外部实现文件名、行号、资产路径和平台版本引用；测试/内部标识
  改为中性命名。
* 移除依赖本机引擎资产目录的诊断 bin；内置 shader/model 目录不再自动探测，需用
  `WE_ASSETS_DIR` 显式指定。只依赖包内资产的壁纸不受影响。
* 测试用 `WE_FUSE_DUMP_DIR` 更名为 `WE_SHADER_CORPUS_DIR`。

### Changed — 文档与仓库

* 文档统一收进 `docs/`：新增文档索引、桌面兼容性、打包流程和安全说明；构建说明按
  当前多 crate 布局重写，架构文档从根目录移入。
* 删除已过期的发布说明和旧的 systemd 示例 unit；`dist/` 不再保留历史上的示例包
  （构建产物仍写入被 git 忽略的 `dist/`）。

### Changed — 合规

* README 与官网补充 Steam 订阅协议 / Wallpaper Engine 条款提示：工坊下载需使用
  自己的账号、只使用有权使用的内容，项目不绕过 Steam 认证或 DRM。
* 新增 `THIRD_PARTY_NOTICES.md`：记录 waywallen 与 COSMIC 协议文本的许可证、
  Rust 依赖清单和 artwork 来源；`.deb` 一并安装。
* 替换来源不明的奖杯图标为自制图标；`packaging/copyright` 补充第三方许可说明。
* `CONTRIBUTING.md` 明确禁止绕过 Steam 认证、授权或 DRM 的改动。

## [1.1.1] - 2026-12-12

### Security — 工坊内容与输入边界

* **下载 manifest 路径闸门**：在写入隔离目录前校验 Steam depot manifest 的
  文件名，拒绝 `..`、绝对路径、空路径和符号链接条目，防止恶意工坊内容把文件
  写到壁纸库/缓存目录之外。校验发生在 `validate_item` 之前。
* **Shader `#include` 收口**：include 名只允许安全的相对路径，拒绝绝对路径和
  `..`；文件只接受普通文件并按大小限制读取；展开过程增加总字节数、include
  条数和递归深度预算，避免设备文件/超大文件/指数展开把内核拖死。
* **字体、文字与 `pointsize` 上限**：`pointsize` 与最终字体像素夹到安全范围，
  文字输入/输出和脚本源码设硬上限，避免恶意场景用天文数字字号或超长文本
  触发巨大分配。
* **贴图与渲染目标预算**：TEX 解码增加单图像素/尺寸上限；每个场景的贴图与
  RT 分别设总预算（默认 768MiB / 1024MiB，可用 `WE_TEX_BUDGET_MB`、
  `WE_RT_BUDGET_MB` 调整），单张贴图/RT 另有 256MiB 与单边 16384 上限；
  effect FBO 的 `scale` 做有限性和范围校验。
* **场景资源路径收口**：粒子/材质/`.tex-json`/图层图片和跨工坊引用统一走
  安全相对路径校验；跨件引用的工坊 id 必须是十进制数字。
* **宣传图外链**：只允许 `https://`，拒绝本机/内网/解析到内网的地址，关闭
  自动跳转；每张壁纸最多 24 条，宣传图缓存有 256 个文件 / 128MiB 上限。
* **无界读取限制**：`project.json`、manifest 解压、`scene.pkg`、资源、字体、
  宣传图/缩略图、工坊缓存和配置文件都设大小上限；设备文件/FIFO/目录不再
  被当作普通文件读取。
* **图片解码限制**：缩略图/宣传图使用 `image::Limits`，限制单边、总像素和
  解码分配；坏图/超限图返回占位图，不再把原始字节交给 iced 无上限解码。
* **脚本资源上限**：Boa 上下文限制循环、递归、VM 栈和 `ArrayBuffer`，
  属性脚本与文本脚本源码/文本长度受限；避免恶意脚本在场景构建或每帧更新时
  长时间占用内核。
* **下载可靠性/凭据**：登录、详情、depot key、CDN 列表、manifest 请求加
  60 秒超时（manifest 下载 300 秒）；下载前检查磁盘剩余空间并预留 512MiB
  余量；refresh token 改为同目录临时文件 + `0600` + `rename` 原子写入。

### Added — 下载页与工坊

* 新增独立「下载」页：同时最多 4 个下载任务、逐任务取消、完成/失败/取消
  历史，以及“打开所在目录/重试”操作。
* 工坊详情标签自动换行；缩略图左上角增加「5 星 + ≥200 评分」奖杯角标。
* 工坊浏览结果解析星级和评分人数，用于奖杯标记。

### Changed — 页面

* 移除「发现」页，浏览/搜索/排序/筛选统一收进「创意工坊」页。
* 左侧导航顺序调整为：壁纸 / 创意工坊 / 下载 / 设置。
* `--page discover` 保留为兼容别名，落到创意工坊页。

### Changed — 版本

* 三个发布包更新为 1.1.1：Debian 13、Kubuntu 24.04、Debian forky/sid
  （COSMIC 测试环境）。

## [1.1.0] - 2026-12-12

### Fixed — 粒子：烟雾与火焰的序列帧、速度与轨迹

* **精灵表帧序上下颠倒**（Torch 等 `sequence` 粒子）：贴图上传时按模型 UV 约定
  翻行，粒子的程序化 UV 没有对应补偿 ⇒ 第 f 帧采到镜像行、单帧内容也倒置。
  现在在参考 `genericparticle.vert` 的采样坐标上统一翻回（`SpriteSheetBlend`
  的两个角都处理），Torch 的 64 帧火焰/烟雾顺序与 `fire1_preview.gif` 逐格一致。
  回退：`WE_PARTICLE_UV_VFLIP=0`。
* **`instanceoverride.rate` 缩放整台粒子系统的 dt**（发射、老化、运动一起），
  不再只乘发射率：Torch（`rate=0.45`）可见粒子数 12 → 24，烟雾按 0.45× 实时
  速度播放、层叠数量与参考引擎的参考渲染相符（30 帧时序相关在 lag 5–7 吻合）。
  回退：`WE_PARTICLE_RATE_TIME=0`。
* **`instanceoverride.speed` 同时缩放重力与角速度**：Ash（`speed=5`）的下落、
  torchembers 的下坠与火星自转不再偏慢。回退：`WE_PARTICLE_GRAVITY_SPEED=0`
  （只回退重力）。
* **粒子对象 `angles` 作用于速度与位置**（默认 world）：Torch 的 `z=-0.636`
  火焰与火星向约 36° 右上铺开、Ash 的灰尘扇区方向与参考渲染相符。
  回退：`WE_PARTICLE_DIR_SPACE=local`。
* **`turbulentvelocityrandom` 的锥角按 `(scale/2)·π` 钳制**（`scale=0.2` ⇒
  ±18°；旧的线性口径只有 ±5.7°），火焰横向宽度与参考引擎的参考测量吻合。
  回退：`WE_PARTICLE_TVR_CONE=linear`。
* **`sphererandom` 的 2D 采样改为面积均匀圆盘，并逐轴乘 `directions`**：
  torchembers 的 `"1 0.1 0"` 水平窄带恢复，火星不再从各向同性的盒内取样。
  A/B：`WE_SPHERERANDOM_2D=legacy` / `gauss`。
* **`instanceoverride.color` / `colorn` 在所有逐帧算子之后最终生效**：Torch 的
  `colorchange`（橙 → 红）不再盖过对象覆盖色，火焰保持参考表现中的白色。
  回退：`WE_PARTICLE_COLOR_OVERRIDE_FINAL=0`。
* **流场（`flowmask`）的竖直方向补偿**：链内趟四边形 V 反向会让水流/烟雾的
  上下流动与参考引擎相反；现在只反 `flowMask.y`，水平方向不动。
  回退：`WE_FLOW_SIGN=0`。
* **全屏特效层改用渲染目标尺寸建 FBO**（对象尺寸 ≥ 场景画布 95% 时）：
  SteamLogoShattered 的 3840×2160 模型层不再把细碎白尘走样成“高速白色火苗”，
  恢复参考表现里的软灰烟雾；小层仍按对象尺寸渲染，人群/骑士细节不变。
  强制口径：`WE_FX_FBO=object|target`。

### Fixed — 内核：显示器热插拔后黑屏

* 交帧挂起冻结（最大化/全屏窗口盖住壁纸时触发）在合成器关闭并重建层壳表面后
  没有解除，新表面永远收不到 buffer。表面重建路径现在先撤掉旧的 frame 回调，
  再解除冻结，热插拔后自动重建渲染器出帧，不再需要重启内核。

### Changed — 诊断开关与内部清理

* 新增 `WE_TEX_MIPMAP=1`：为模型贴图生成 mipmap（默认关，保持现有采样）。
* 场景图默认档从 `WE_CHAIN_MODE=legacy` 更名为 `WE_CHAIN_MODE=trs`（行为不变）。
* 移除对已退役参考实现的代码与注释引用；判据只保留 独立实现、
  对应 shader、参考渲染与本地实测。

## [1.0.3] - 2026-12-11

### Fixed — 上屏节奏与画面连续性

* 内核改用 `wp_presentation` 的真实上屏时间做配速依据，不再用整数毫秒的 frame
  回调推断是否漏帧；自适应降帧只在确实漏刷新时生效。
* 新增启动相位校准：自动搜索让每个上屏间隔落在目标刷新档的提交相位，并用长窗口
  确认；换壁纸时保留已校准的相位，换帧率/降档时才重新校准。
* 修复了画布网格在换壁纸时被重置到随机相位、导致 2/4 刷新交替（观感一顿一顿）的问题。
* 文字脚本（时钟/日期）改为运行时刷新：脚本每秒重新求值，文本变化时原地更新贴图。
* 粒子运动步长增加低通平滑；`velocityrandom` 缺省范围按格式语义修正。

### Changed — 帧率范围

* 控制面与界面的最低帧率从 15 提高到 **24**，范围统一为 **24–60**。

## [1.0.2] - 2026-12-08

### Changed — 恢复原来的应用图标（2026-12-08）

* 按用户要求，应用图标与 README 图标恢复为原来的「屏幕 + 日落」图标；v1.0.1 的新画框
  logo 不再使用。
* README 维持精简版；重新构建三套发布包（1.0.2）。

## [1.0.1] - 2026-12-08

### Changed — 新 logo、应用图标与精简 README（2026-12-08）

* 新增项目 logo `docs/assets/logo.svg`（画框 + 场景 + hub 节点），并同步为应用图标
  `crates/wallpaper-hub/resources/icons/hicolor/scalable/apps/icon.svg`。
* README / README.en 大幅精简：保留简介、桌面兼容矩阵、安装、快速使用、功能、与常见方案
  的区别、构建入口和已知限制；详细的壁纸库布局、工坊步骤、架构图、仓库目录、窗口/托盘
  细节和环境变量列表移除，深入内容见 `ARCHITECTURE.md` 与 `docs/BUILDING.md`。
* 重新构建三套发布包（Debian 13 / Ubuntu 24.04 / Debian forky-sid），版本 1.0.1。

## [1.0.0] - 2026-12-08

### Release — 第一个正式版

* 在 0.4.5 的基础上完成 **Debian 13** 与 **Ubuntu 24.04** 的正式构建，并明确桌面兼容矩阵：
  * **完整支持**：KDE Plasma 6 / 5.27（Wayland）、Sway / Hyprland / Wayfire / Niri 等
    wlroots 合成器、COSMIC；
  * **仅 hub 界面**：GNOME（Mutter 不实现 `wlr-layer-shell`，动态壁纸无法上屏）；
  * **不支持**：X11 会话（仅 Wayland）。
* 构建系统：`crates/we-scene-render/build.rs` 从 ffmpeg 头文件读取
  `LIBAVCODEC/FORMAT/UTIL_VERSION_MAJOR` 推导 `libav*` soname（ffmpeg 6/7/9 分别是
  60/61/63 系），不再写死成单一版本；`packaging/build-deb.sh` 支持
  `CARGO_TARGET_DIR`，容器/CI 可把构建产物放在源码树外。
* systemd：内核单元加 `RestartPreventExitStatus=2`，没有 layer-shell 的桌面上不再
  无限重启，只报一次明确错误。
* 预编译包要求 glibc ≥ 2.39；Debian 13 包依赖 `libav*61`（ffmpeg 7.1），
  Ubuntu 24.04 包依赖 `libav*60`（ffmpeg 6.1）。

## [0.4.5] - 2026-12-07

### Added — 创意工坊下载（二维码登录，2026-12-06）

* 创意工坊详情面板新增「下载到壁纸库」：直接使用 Steam 客户端协议，**不安装/不绑定
  Steam 客户端**，也不需要输入密码。
* 登录方式是应用内二维码：Steam 手机 App → Steam Guard → 扫描二维码确认；登录后
  只在本机保存 refresh token（`~/.local/share/wallpaper-hub/steam_token.json`，0600）。
* 下载先落在 `~/.cache/wallpaper-hub/steam` 隔离目录；通过校验后才移入
  `~/Templates/<id>/`，已有同 id 目录不覆盖。
* 导入闸门只接受 `scene` / `video` / `image`；拒绝 `application` / `web`、可执行文件、
  脚本、压缩包、符号链接和异常路径。
* 新增 `--settings-tab <0..3>` 截图/验收参数；`--steam-login` 可直接打开扫码界面。

### Changed — 底部翻页按钮放大（2026-12-07）

* 翻页条字号 11 → 13、按钮内边距 `[2,7]` → `[5,11]`、按钮间距 2 → 6、整条上下
  留白 4 → 8；页码/上一页/下一页更易点中，分页逻辑不变。

### Fixed — 创意工坊筛选栏排版（2026-12-07）

* 筛选栏宽度从 230px 加宽到 280px；chip 改为按可用宽度自动换行，长标签
  （`1920 x 1080 - 全高清`、`双显示器（标准）` 等）不再被裁掉或挤成多行。
* 组说明移到组头下方单独一行，小节标题与 chip 统一缩进，横向/纵向间距一致。

### Changed — 场景图统一到 原始坐标约定（2026-12-07）

* 结构性问题：渲染器把旧版实现的 **raw y-up 场景坐标**与逐层/根 y 镜像、父子
  折叠、锚点半尺度混用；知郁的脸/头花/刘海/披肩发只能靠 0.4 系数、头部骨骼
  标定和按 id 的 rect-chain 例外来凑。
* 现在默认 `WE_CHAIN_MODE=trs`：对象 origin 按 桌面版 原始 y-up 像素坐标，
  `world = 父世界 × 对象 TRS`（不折叠、不逐层镜像）；y 翻转放到投影
  （`WE_PROJ_FLIP`，默认开）；挂接平面子层与锚点用 ×1；y 落点修正默认关。
* 结果：知郁的 face、头花、刘海、披肩发、耳朵与 preview 对齐，不再需要按
  壁纸 id 的头部标定/半尺度；多个本地测试场景 等场景
  对拍无明显位置破坏。旧行为可用 `WE_CHAIN_MODE=fold|old` + `WE_PROJ_FLIP=0`
  回退做 A/B（`WE_ATTACH_PLANE_SCALE` / `WE_MESH_YFIX` 等旋钮仍在）。

### Fixed — 知郁 测试场景 的脸/头发/身体分离（2026-12-07）

* 在默认 场景图 下，puppet 身体/眼睛/头发/头花都使用同一原始坐标
  空间，脸、头发、身体自然合在一起；挂在 puppet 身体下的子网格继承父层
  y 落点修正的逻辑保留给旧路径。

### Fixed — 瞳孔/虹膜被眼睑盖住（2026-12-07）

* 眼睛 MDLV0023 的索引缓冲里，虹膜三角形平均位置 ~2079，白色眼睑/眼白
  ~5623；材质是 translucent + depthtest disabled ⇒ **绘制顺序就是可见
  顺序**，眼睑后画会把虹膜盖住。
* 不做整段反转（那会让闭眼时虹膜盖在眼睑上），而是按**贴图颜色**给三角形
  分层：采样眼睛贴图的 UV，白色（眼白/眼睑）先画、蓝色虹膜居中、深色
  （睫毛/眉毛）最后画；同层内保持原顺序，稳定排序。
* 分层再修正：深色判据从 `RGB 和 < 240` 改成**亮度 < 150**，蓝色虹膜判据
  放宽到 `b > 40`。眼睛贴图里大量睫毛笔画是半透明深灰（实测 `(127,115,123)`、
  `(80,73,79)`），旧阈値漏掉它们 ⇒ 睫毛被当成眼白排在虹膜之前，虹膜压住睫毛
  （用户圈出的“瞳孔/眼眶图层不对”）。现在瞳孔在**眼白之上、睫毛/上眼睑线
  之下**，与 preview 的层次一致。
* 测试场景 的蓝色瞳孔/虹膜出现，眼白不再盖住虹膜，睫毛压在虹膜之上；
  `WE_EYE_TRI_ORDER=0` 可回旧顺序做 A/B。309 个测试通过。

### Changed — 停止角色面部波动（2026-12-07）

* 知郁的脸部波动来自身体 puppet 动画层 2448/2518（不是 water 特效）；
  身体脸皮在这些层里单独变形，而眼睛是独立 puppet（动画 327）只挂到头骨，
  两层不同步，波动时会露出底层的脸/眼睑轮廓。
* 现在带「眼睛」挂接子层的 puppet 父层**冻结骨骼动画**：脸和眼睛都按静止
  姿态，眼睛不再相对脸漂移。`WE_STATIC_FACE=0` 可回到旧行为做 A/B。
* 冻结骨骼后脸区仍有波动，来源是两类**时间特效**（实测：耳/镜框 12 帧整数
  搜索 0,0，脸的几何本来就是静止的）：
  * 刘海/侧发是**平图像子层**（没有 puppet，走参考 `live` 档），水波把发丝
    整体左右推 4–8 px、扫过眼睛和脸。现在静态脸模式下把「父层是冻结的身体、
    图像名含头发/不含后、高度 ≤ 父层 0.6 倍」的子层水波位移归零（amp0，
    只改位移项）；长整发/后发与场景水波照常。`WE_FACE_HAIR_STILL=0` 做 A/B。
  * 眼睛的 `effects/iris` 用 `sin(g_Time*0.6)` + 每秒跳变偏移虹膜采样，
    `waterripple` 再叠一层行波 ⇒ 瞳孔亮纹左右游移。现在静态脸模式下把眼睛
    层 shader 里 `g_Time` 的使用冻成 0（声明保留）。
  * 身体层自身的水波/摆动特效在**角色轮廓外**的水面产生位移，沿脸/颈边缘形成
    一条左右滑动的亮边。冻结身体层的 `g_Time` 后这条轮廓稳定；远处背景/镜子的
    水面仍由其它层驱动。
  * A/B：眼睛/身体层的时间冻结用 `WE_FACE_FX_STILL=0` 回 `live`；脸前平图像
    头发的 amp0 用 `WE_FACE_HAIR_STILL=0`；`WE_STATIC_FACE=0` 则整组关闭。
* 测试场景 实测（t=0 vs 4s，2560 输出）：脸区时差 mean 7.9 → 1.3；虹膜区
  2.6s 时差 mean 1.78 → 0.002；冻结身体层后脸/颈轮廓的位移亮边也消失
  （左眼区 2.66 → 1.06，脸颊 9.28 → 5.60，剩余为镜面水波本身）。309 个测试通过。

### Fixed — 眼睛/刘海的层级顺序（2026-12-07）

* 同一 puppet 父层下，眼睛子层原来按场景声明顺序排在刘海之后，眼睛/眼白会
  盖在刘海上。现在把图像名含「眼睛」的子层挪到第一个「前排头发」兄弟之前：
  后排头发 → 眼睛 → 刘海 → 头花，符合“头发盖眼睛”的正常观感。
* 只影响同时有眼睛/刘海子层的场景（本机仅 测试场景）；其余 17 个场景
  逐字节不变，309 个测试通过。

### Fixed — shader 预处理把行尾注释当成 combo 宏（2026-12-07）

* `#if TEX //if there's a texture` 这类行尾注释被逐字符扫描，生成了
  `#define if 0` 等宏，导致 `clipping_mask`、`rounded_mask` 等特效 shader
  语法错误、整趟被跳过。现在扫描 combo 前先剥离 `//` 与 `/* */` 注释。
* 补上 HLSL 导数函数名兼容：`ddx/ddy` → `dFdx/dFdy`。
* 知郁的特效失败从 3 趟降到 1 趟（仅剩 `shimmer` 的 vec4/vec3 隐式截断）。

## [0.4.4] - 2026-12-06

### Changed — 关窗口 = 真的关闭窗口（2026-12-06）

* X / Alt-F4 现在会真正销毁主窗口：前台不再留任何本程序的窗口（没有隐藏窗口、
  没有保活窗口），只保留托盘 + 内核后台；托盘「显示主窗口」/ 再次启动程序会按
  关闭前的尺寸重建窗口。
* 依赖 libcosmic 的 `iced::daemon` 事件循环（零窗口不退出），因此不需要任何
  隐藏窗口来吊住进程；托盘订阅在无窗口状态下继续工作。
* 迷你属性面板随主窗口一起收起；只剩 layer 面板时点「展开界面」会把主窗口建回来。
* `--close-window` / `--activate-window` / `--toplevels` 仍作为验收诊断参数。

## [0.4.3] - 2026-12-06

### Added — 真正的右侧属性竖条（2026-12-06）

* 迷你模式改为独立的 **layer-shell 面板**：320px 宽、锚定屏幕右侧，主窗口真正
  最小化，只占屏幕右边一条；不再靠缩主窗口，因此没有内容拉伸/重新适配。
* 「仅属性」按钮 / `--mini` 进入；面板顶部「展开界面」或托盘「显示主窗口」退出并
  还原主窗口。
* winit 的 `set_minimized` 在这个 Wayland 后端是空实现，改走
  `zcosmic_toplevel_manager_v1` 的 `set_minimized` / `unset_minimized`。

### Changed — 色相滑条与滑块外观（2026-12-06）

* 画面色彩的「色相」从圆形色盘改为普通滑条（范围 -π…π，读数仍显示角度）。
* 所有滑条的把手从 8×24 细竖条改为 **16×16、4px 圆角**的方块，更好抓。

### Fixed — 色彩拖动掉帧（2026-12-06）

* 色彩滑块拖动期间不再每个 tick 同步写 cosmic-config（限频约 0.8s 一次），
  松手 `ColorDragEnd` 强制落盘终值；滑块补了 `on_release`，终值不会丢。

## [0.4.2] - 2026-12-06

### Changed — 界面按 参考桌面版结构重做（2026-12-06）

* 主界面去掉左侧导航栏，改为顶部来源标签（已安装 / 发现 / 创意工坊）+ 右侧固定
  **320px** 详情栏、**260px** 预览区；筛选改为 **230px** 左侧竖向面板。
* 缩略图三档 **176 / 240 / 320**（默认 240×135），行距 16px；单击选中、
  **双击直接应用**；方角卡片、40px 半透明标题条、选中 3px 强调色描边。
* 底部统一状态 + 确认/取消操作条；翻页改为居中 `« 页码 »`；设置页改为
  「性能 / 通用 / 音频 / 指针」四类标签 + groupBox 分区。
* 布局尺寸对照 参考桌面版的实际界面逐项校准：320px 详情栏、230px 筛选栏、
  176/240/320 三档缩略图与 16px 行距均按真实比例落地（不是凭印象估的）。

### Changed — 内核生命周期绑定到 UI（2026-12-06）

* 启动 UI：先检查 `we-native.sock` 与 `we-native` 进程，已有就复用，**绝不重复开**；
  都没有才 `systemctl --user start`。
* 托盘「退出」/ SIGTERM：先发控制面 `quit`（覆盖手动起的进程），再停内核 unit；
  UI 是内核属主，关掉 UI 就停掉后台（参考桌面版语义）。
* 内核 unit 不再随登录自启；需要登录自启界面时启用 `wallpaper-hub.service`。
* 修复标题栏关闭按钮：libcosmic CSD 的 X 原来直接 `window::close()` 销毁窗口，
  导致托盘「显示主窗口」找不到 toplevel；现在 X 只是最小化到托盘。

## [0.4.1] - 2026-12-06

### Fixed — `instanceoverride.count` 同时缩放发射率（2026-12-06）

* WE 的 `count` 是**粒子数量倍率**：旧版实现 `LoadEmitter` 的
  `newEm.rate *= modifiers.Count()` 与 WSR `newEm.rate *= count` 两条独立参照一致。
  我们此前只把它乘到 maxcount 上 ⇒ 带 count 覆盖的壁纸（如 测试场景 的萤火虫
  count=0.28/0.35）粒子密度偏高。现在发射率也乘 `count_mul`（普通发射与
  eventspawn/eventfollow/eventdeath 的事件发射同时生效）；`WE_PARTICLE_COUNT_RATE=0`
  可回旧行为做 A/B。实测 测试场景 的 `fireflies·firefliestrail` 存活数
  6 → 3（同一帧），其余不受 count 影响的层不变。

## [0.4.0] - 2026-12-06

### Added — 补齐 粒子特性（2026-12-06）

* **`capvelocity`**：把粒子速度模钳到 `maxspeed`，支持 `blendinstart/end` 窗口
  （参考 lightning 预设用到；实现依据 独立实现 的同名算子）。
* **`reducemovementnearcontrolpoint`**：按到控制点的距离（inner/outer 半径 +
  reductioninner/outer）逐子步降低粒子速度；lightning 预设用它把电弧根部钉住。
* **`maintaindistancetocontrolpoint`**：把粒子约束在以控制点为球心、半径 `distance`
  的球面上；`variablestrength=0` 硬贴面，`>0` 为径向弹簧力。
* **`maintaindistancebetweencontrolpoints`**：把粒子沿 CP0→CP1 的投影夹在线段内，
  垂直偏移（闪电的锯齿）保留。
* **`positionoffsetrandom`**：出生点加 `distance×0.02` 以内的随机抖动，并把沿
  CP0→CP1 的分量投影掉（lightning 电弧的自然锯齿）。
* **`hsvcolorrandom`**：HSV 随机出生色；色相是归一化 0..1，`huesteps` 分档，
  缺省值按 Wallpaper Engine 的行为（0..1 / 6 档 / sat 0.5..1 / val 0.5..1）。
* **`colorlist`**：从作者 `colors` 调色板随机取色（支持 `"r g b"` 与三元数组，
  0..255 写法自动归一化）。
* **`remapinitialvalue`**：按出生位置到控制点的距离，经 input/output 区间映射成
  初始 size 或 color（operation 支持 set/remap/add/subtract/multiply）；没有
  `output` 时与参考实现一致地跳过。
* **`collisionsphere` / `collisionplane`**：球面/无限平面碰撞，推出表面并按
  `collisionbehavior`（slide/bounce/stop/kill）处理速度；plane 支持 `bouncefactor`。
* **`collisionbox` / `collisionbounds`**：以控制点为中心的轴对齐盒体，逐轴压回
  表面并按 `restitution` 反射该轴速度（半尺寸缺省 `1024 1024 256`）。
* **`mapsequencebetweencontrolpoints`**：按序号把粒子摆在 CP0→CP1 之间（含
  `arcamount` 抛物弧、`limitbehavior`/flags 镜像往返、`sizereductionamount` 尺寸衰减
  和相干噪声），并把速度清零；lightning 电弧的粒子分布依赖它。
* **`rope` / `ropetrail` 渲染器**：WE 在 `parseParticleRenderer` 里会把材质 shader
  强制换成 `genericropeparticle`；本实现按其**无几何 shader** 分支（对应 shader 的
  `#else`，也就是没有 GS 时的 CPU 展开路径）在 CPU 侧逐行展开绳带：
  `rope` 把同一 `mapsequencebetweencontrolpoints` 序列（`spawn_sequence / count` 分组）
  的存活粒子连成带子；`ropetrail` 按 `length/segments` 定时采样每颗粒子的位置历史
  （环形缓冲，shader 的 `TRAILRENDERER` UV 分支 + `g_RenderVar0.z` 采样相位），
  顶点批容量按 `segments` 放大。`WE_PARTICLE_LEGACY=1` 回退成普通 sprite。
* **`mapsequencebetweencontrolpoints` 缺省值修正**：`controlpointend` 缺省是 **1**
  （此前落到 0 ⇒ 线段退化成点），`count` 缺省取发射器的
  `maxtoemitperperiod`（参考 thunderbolt
  的 32 颗一条闪电即依赖它）。
* **`remapvalue` 算子**：按 Wallpaper Engine 的词汇表与缺省语义实现
  （缺省 `operation=multiply` / `input=lifetimefraction` / `output=size` /
  `transformfunction=none` / `transforminputscale=2` / `transformoctaves=3` /
  区间 0..1；`flags=1`）。输入/输出枚举覆盖完整的 20 项：
  lifetimefraction、maxlifetime、size、opacity、speed、
  rotation、angularspeed、distancetocontrolpoint、positionbetweentwocontrolpoints、
  runtime、timeofday、particlesystemtime、layertime、color、position、velocity、
  controlpoint、deltatocontrolpoint、directiontocontrolpoint、layerorigin；区间是
  **vec3**（数字 = 三分量同值），输出支持 opacity/size/color（渲染期）与
  velocity/speed/rotation/angularspeed/position（模拟期），并带 blend 窗口。变换函数
  支持 none/sine/square/saw/triangle/simplexnoise/fbmnoise。
* **事件子粒子层**（`children[].type = eventspawn / eventfollow / eventdeath`）：
  子层不再被跳过。`eventspawn`/`eventdeath` 在父粒子出生/死亡位置按子预设的
  `instantaneous` 一次性爆发；`eventfollow` 为每个父粒子维护发射累加器、按子预设
  `rate` 在父粒子当前位置持续发射（firefliestrail 等）。子层容量按
  `子预设 maxcount × 实例上限` 在**建层前**放大，避免批缓冲截断。
* **`inheritinitialvaluefromevent`（初始化器）**：子粒子出生时从触发事件的父粒子
  拷贝属性。缺省 `input="setcolor"`，词汇表 =
  输出糖表（set/multiply color/opacity/coloropacity、set/add velocity、set/multiply
  size、set/add rotation、set/add angularvelocity）。
* **`inheritvaluefromevent`（算子）**：每帧按父粒子当前快照重写子粒子属性
  （缺省 `input="setcoloropacity"`；父粒子已死 ⇒ 保持最后一次的值），
  支持 blend 窗口。参考 `inheritinitialvaluefromevent` / `inheritvaluefromevent`
  预览场景均能渲出“子粒子继承父色”的效果。
* **`layerimage` 发射器**：按图片层的不透明像素（alpha ≥ 16）生成粒子。场景
  `objects[].dependencies` 现在解析对象形态（`{id,index,type:"emitterimage"}`，
  以前声明成 `Vec<i64>` ⇒ 参考 layerimage 预览整份场景解析失败）；构建粒子层时
  沿依赖找到图片对象，经模型/材质解出 `.tex`、解码 RGBA，把不透明像素中心映射到
  对象矩形（支持 center 及各对齐方式）后作为出生点。初速缺省 0.1..0.2，
  `offsetmin/offsetmax` 抖动；`flags` 缺省 0x10000 =
  "Copy layer color"（粒子出生色取图片像素色）。参考 layerimage 预览从“加载失败”
  变为渲出着色粒子构成的图案。

### Fixed — 参数缺省值对齐（2026-12-05）

对照 Wallpaper Engine 参考版本 的实际行为，核对了 scene/particle 解析的缺省值与语义：

* `alphafade` 的缺省 `fadeintime`/`fadeouttime` 都是 **0.5** ——与我们的实现一致。
* `sizechange` 的缺省 `startvalue=1 / endvalue=0 / starttime=0 / endtime=1` ——一致。
* `colorchange` 的缺省 `endvalue` 是 **"0 0 0"**（只有 `startvalue`
  是 "1 1 1"）。旧实现两边都用白 ⇒ 只写 `startvalue` 的 colorchange 不会把粒子压黑。
  已修正。
* `colorrandom` 的缺省 `min` 是 **"0 0 0"**、`max` 是 "255 255 255"；旧实现 min 也用白
  ⇒ 漏写 `min` 时粒子恒为白色。已修正。
* 随机初始化器的缺省区间：`alpharandom` 0.05..1、
  `lifetimerandom` 0..1、`sizerandom`（2D）0.001..1（3D 为 5..50）、`rotationrandom`
  0..2π、`angularvelocityrandom` 0 0 ±5，`exponent` 都是 1。前三项的旧缺省
  （1..1 / 1..10 / 10..50）已按 2D 口径修正；后两项本来一致。
* `alphachange` 与 `sizechange` 共用同一套 start/end 语义和缺省，作用在 alpha 上
  （`p.alpha = p.initial.alpha × fadeValue(...)`）。此前完全没实现（场景数据里有 10 个
  预设用到），现已补上；alpha 算子按 preset 声明顺序执行，每个算子都从出生 alpha
  重算，多个算子时最后一个生效。
* Ice 在相同场景时刻的离线渲染逐字节不变（278 个渲染器测试全过）。

## [0.3.1] - 2026-12-05

### Fixed — 架构/健壮性（2026-12-05）

这一轮是架构检修：没有加新功能，修的是会在特定壁纸/多场景/坏文件上现形的结构性问题。

* **省电档 `effects=none` = 静态帧**：内核不再逐帧渲染，而是先输出**一帧满特效画面**，
  然后冻结它作为静态壁纸（0 唤醒；重新设 `effects=all` 从同一帧恢复动画）。渲染器侧也
  修掉了"只跑第 0 趟 ⇒ 只写离屏 RT、永不上屏 ⇒ 纯色"的 bug（按「底图 + 链收尾 +
  bloom + present」的保留集绘制），CLI/其他调用者不会再得到纯色。
* **场景时钟不再跳**：暂停/遮挡恢复时不再一次吞掉整个睡眠时长；速度从 3× 回到 1× 也
  不会倒退。模型改为 `scene = offset + wall × scale`，1× 仍逐位等于墙钟（无浮点漂移），
  倍率变化只重定 offset，墙钟跳变 > 0.5 s 时冻结场景时刻。
* **动画起始相位表改为每次 build 的局部数据**：换壁纸不再沿用上一个场景的
  `animationlayers[].visible` 起始帧（原来存在进程级 `OnceLock` 里，第二个场景永远用
  第一个场景的系数）。
* **`WE_PERF_SCISSOR` 默认改回关**（与 ARCHITECTURE.md 一致），并在插序粒子/光斑/
  present 前显式清 scissor。包围盒只在首帧探一次，默认开会永久剪掉之后才移动/长大的内容。
* **看门狗 / display_guard 的致命退出改用 `_exit`**：不再在 `we-commit` 仍卡在
  `eglSwapBuffers` 时跑 atexit（`commit_guard` 已实测 `process::exit` 会 1/12 SIGSEGV）。
* **`set-prop` 覆盖表没有实际变化时不再重建场景**：UI 每次 apply 后补发的
  `clear=true` 整套属性不再触发第二次 ~0.6 s 的全场景构建。
* **0 拷贝视频没有可解帧时不再忙等**：`next()` 返回 `None` 时推后 `video_next`，
  不再 `poll(0)` 空转 100% CPU。
* **作者内容健壮性**（都改为 `Err`/降级，不再 abort 或挂起内核）：截断 PNG 的越界
  panic、MDLS 父链成环、MDLS 声明长度超过文件、视差父链成环、帧表达式深递归、boa
  脚本死循环、LZ4 声明解压大小、资源名绝对路径 / `..` 越界读取。
* **粒子颜色**：默认取色口径不再丢掉 `colorrandom`。Gaze（测试场景）的 Ember/Glow
  颜色只写在 `colorrandom` 里，旧默认会回落到纯白；现在出生色 = `colorrandom` ×
  继承链 tint（只有对象/preset/材质显式写了颜色才乘）—— 与 独立实现 的 `ColorRandomProgram` 一致，橙/暖色粒子和发射器光晕恢复。
* **粒子颜色"发淡/死白"的两条公式修正**（独立实现、独立实现 两份参照一致）：
  * `alphafade` 的 `fadeintime`/`fadeouttime` 是**归一化寿命位置**（0..1），不是秒，
    缺省 0.5。旧代码按秒算 ⇒ Gaze 的 `emberglow_small`（fadein 0.5、缺 fadeout）
    整段寿命几乎不透明，多颗大光斑叠加成一片死白；`ember`（fadeouttime 1）反而在
    最后 1 秒被错误压暗。现在光晕按 WE 的三角形曲线淡入淡出，颜色更深、不再糊成白团，
    火星临死前也保持应有的亮度。
  * `alpharandom`/`lifetimerandom`/`sizerandom` 的 `exponent` 真正参与抽样：
    `t = rand^exponent` 再 lerp。旧代码解析了却从不使用 ⇒ Gaze 光晕的 exponent 2
    失效、平均 alpha 偏高。`WE_PARTICLE_ALPHA_NORM=0` / `WE_PARTICLE_INIT_EXPONENT=0`
    可分别回到旧口径做 A/B（两者同时关 = 逐字节复现旧渲染，已用 Gaze 250 帧验证 md5）。
* **粒子实例覆盖/子层/预模拟（Ice 的窗口黄光、右下角火焰、剑身白块）**：
  * `instanceoverride.color`/`colorn` 是**替换**粒子出生色，不是乘子；同时补上
    `color`（0..255）与 `brightness`。依据旧版实现的 `ApplyColorOverride` 与
    独立实现（其注释用 NieR 2B 的 shipped preview 验证过：暖橙
    `colorrandom` + 青色 `colorn` 出来是青色火花）。Ice 的 `Light shafts 0`
    预设色是暖黄、场景 `colorn 0.75294` 灰 ⇒ 旧“乘子”口径把窗口光染成黄色；
    现在恢复中性白。`WE_PARTICLE_COLOR_OVERRIDE=mult` 回旧 A/B。
  * **子粒子层继承父对象的 `instanceoverride`**（旧版实现构造子层时传 `override_state.clone()`）。旧实现给子层 `default()` ⇒ Ice 右下角
    `Torch`（alpha 0.11 / count 0.4 / lifetime 1.17 / rate 0.46）的火屑完全没被
    压暗/限量，比原版亮且多一个数量级。
  * **`starttime` 是首帧前预模拟，不是延迟出场**（旧版实现 `Warmup` + 独立实现 `PreSimulate`）。旧实现把 `Light shafts 0`
    （starttime 10）延迟到第 10 秒才亮；现在首帧即稳态，与 参考首帧一致。
    惰性执行（第一次 `update` 时，此时 quad/motion 等 setter 已生效），
    `WE_PARTICLE_STARTTIME=delay` 回旧 A/B。
* **粒子精灵表相邻帧混合（烟雾"一顿一顿"）**：`animationmode:"sequence"` 的 64 帧精灵表
  现在按 WE 的 `SPRITESHEETBLEND=1` 对相邻两帧按 `v_TexCoordBlend` 插值（旧版实现；`flags` 的 bit1 `spritenoframeblending` 关掉）。
  旧实现每帧只取一帧 ⇒ 25/30 fps 上 64 帧烟雾每次跳 1~2 格，看起来一顿一顿。
  `WE_PARTICLE_SHEET_BLEND=0` 回旧口径。
* **诊断**：`WE_MESH_BIND_POSE=1` 可忽略 MDLSv2 的装配参考姿态、直接用 bind/散件姿态，
  用来区分"某块布料被参考姿态搬走"与"bind 本身就在那里"（Ice 裙摆排查用）。
* **模糊/泛光参数读取**：Ice 的后处理层 `Слой постобработки` 用
  `effects/blur/effect.json`（`scale 0.55`、`VERTICAL=1`、`KERNEL=0`、1/4 分辨率
  FBO、`blur_combine_mask` 遮罩、`compositecolor 1 1 1`）——逐项已读（调试确认
  `g_Scale=0.55`、材质 `VERTICAL=1` 生效、遮罩绑定、4 趟链建齐）。另外
  `general.bloom`（Ice：true / 0.07 / 0.9）之前**解析了但默认不启用**；linux-WE 与旧版实现都按场景字段决定
  （前者注入泛光层、后者建 post-process） ⇒ 现在默认跟随场景，`WE_BLOOM=0` 可强制关
  （护栏/AB 用）。`WE_MAT_COMBOS` 的注释一直写成“默认关”，实际
  `flag_default_on` 是默认开——注释已纠正（这正是模糊链 `VERTICAL` 生效的原因）。
* **UI**：搜索不再每敲一个字就全量扫盘；`entry_dir` 优先用扫描时记下的目录，
  详情/设置页每次 view 不再重读 `library_dirs` 并 stat 所有 Steam 根。
* **commit 线程启动失败**不再让状态永远停在 `Requested`（否则每帧都被当成"交帧未回"）。

### English summary

Architecture hardening: plegacyr-save (`effects=none`) now presents one full-quality frame
and freezes it as a static wallpaper (0 wakeups; `effects=all` resumes from that frame);
the renderer also no longer draws only into the offscreen scene RT (the old blank-screen
bug) for other callers; the scene clock no longer jumps on pause/occlusion resume or
when the speed returns to 1× (offset-based clock, 1× stays bit-identical to wall time);
per-build animation-start phases no longer leak across wallpapers; `WE_PERF_SCISSOR` is
off by default and sticky scissors are cleared before out-of-band particle/glow/present
draws; fatal exits use `_exit` (no atexit race with a blocked `eglSwapBuffers`);
`set-prop` skips the rebuild when the override table did not change; zero-copy video no
longer busy-spins when no frame is available; malformed/author-controlled package data
(truncated PNG, MDLS parent cycles/lengths, parallax cycles, deep frame expressions,
runaway JS loops, LZ4 declared sizes, absolute/`..` asset paths) now fails soft instead
of aborting or hanging the kernel; the UI no longer rescans the library on every
keystroke or re-reads library roots on every view. Particle birth colors again use
`colorrandom` (the default chain had dropped it, turning Gaze's embers/glow white);
the object/preset/material color chain is now a multiplier applied only when a layer
explicitly sets a color. Two more particle formulas now match all three reference
implementations: `alphafade` treats `fadeintime`/`fadeouttime` as normalised lifetime
positions (default 0.5) instead of seconds, so Gaze's glow pulses instead of stacking
into a flat white blob (and embers no longer dim in their last second); and the
`exponent` of `alpharandom`/`lifetimerandom`/`sizerandom` is actually applied
(`t = rand^exponent`), so the glow's `exponent: 2` biases alpha toward the low end.
`WE_PARTICLE_ALPHA_NORM=0` and `WE_PARTICLE_INIT_EXPONENT=0` restore the old math for
A/B (both off reproduces the old render byte-for-byte). Particle instance overrides now
match WE: `instanceoverride.color`/`colorn` replace the birth colour (Ice's window light
shafts are neutral white instead of yellow), child particle layers inherit the parent
object's override (the bottom-right torch's embers get its alpha 0.11 / count 0.4 /
lifetime 1.17 / rate 0.46 instead of running at full strength), and `starttime` pre-runs
the particle system before the first frame instead of delaying emission (Ice's light
shafts are present from frame 1). New `color` and `brightness` overrides are parsed too.
`WE_PARTICLE_COLOR_OVERRIDE=mult` and `WE_PARTICLE_STARTTIME=delay` restore the old
behaviour for A/B. Blur parameters: Ice's post-processing layer (`effects/blur`) is fully
driven by the effect JSON/material (scale 0.55, VERTICAL, KERNEL, quarter-res FBOs,
combine mask) and was verified end-to-end; scene `general.bloom` is now honoured by
default (both open-source references key off it), with `WE_BLOOM=0` forcing it off. The
`WE_MAT_COMBOS` comments were corrected to match the actual default-on behaviour that
made the material-declared `VERTICAL=1` blur pass work. Sprite-sheet particles with
`animationmode:"sequence"` now enable WE's `SPRITESHEETBLEND` (adjacent-frame
interpolation, skipped when the `spritenoframeblending` flag is set), which removes the
visible frame stepping in the 64-frame smoke/fog sequences; `WE_PARTICLE_SHEET_BLEND=0`
restores the old stepping. A `WE_MESH_BIND_POSE=1` diagnostic was added while isolating
the Ice dress/puppet issue.

## [0.3.0] - 2026-12-04

帧率模型重做的一版，同时修掉「换壁纸必挂」：连续切换场景不再把进程卡进
`eglSwapBuffers` 等不到回收，也不再出现几百毫秒的黑屏。粒子系统补齐了一批与 WE
不一致的语义。

### Changed

**帧率：15–60、默认 25、单一真源**

* **一个写入点**：帧率只认控制面的 `set fps=`。`WE_SCENE_FPS` 不再生效（启动时打一行
  「已忽略」），旧 drop-in / 环境变量 / app 存档都不能再偷偷改它。
* **范围 15–60，默认 25**：越界请求夹到边界并回报**原始请求值**（`status` 新增
  `fps_req` / `fps_min` / `fps_max`），不再有 1–240 与 20 两套口径。
* **热改**：`set fps` 只改字段并重置下一帧排程（`scene_next`），不重建渲染器。
* **逐壁纸 `.wallpaper-hub.json`**：每张壁纸自己的 fps 写在壁纸目录的统一文件里
  （只碰这一个文件，不改场景原文件）；没有该文件时用全局默认，且**不会**自动写盘。
  解析顺序：壁纸文件 > 全局默认（`default_fps`，默认 25）。
* **审计出的五条真因**（都已修）：① 环境变量 / drop-in / app 存档 / 控制面多处写 fps
  互相覆盖；② 默认值 20 与界面 25、范围 1–240 与 15–60 两套口径；③ 改 fps 后不重置
  `scene_next`，旧节奏最多拖一拍；④ 内核重启从 app 存档恢复 fps，覆盖用户刚设的值；
  ⑤ 逐壁纸 fps 只活在界面进程内存里，重启即丢。

### Fixed

**换壁纸必挂（交帧竞态 + wl_surface 复用）**

* **交帧竞态**：`apply` 到来时若上一帧的 `eglSwapBuffers` 还在 `we-commit` 线程里，
  不再就地丢渲染器（`Gl::drop` 看到 Busy 会 `_exit(0)`，`capture_frame` 还会跨线程抢
  EGL context）。改为记下 `(kind, path)` 排队，主循环在交帧回收后由
  `finish_pending_switch` 落地完整切换。图片 / 视频换源同样适用。
* **`rebuild_scene` 守卫**：改 scale / fit / 色彩 / 属性触发的重建也走同一条排队规则，
  交帧没退时只置 `pending_rebuild`，绝不在阻塞线程上丢渲染器。
* **`wl_surface` 复用**：0 拷贝渲染器的 `wl_egl_window`/EGLSurface 绑在 wl_surface 上，
  同一块表面上建第二个窗口时合成器会保留上一轮的 buffer / frame-callback 状态 ⇒
  第二次 `eglSwapBuffers` 可能永远等不到回收。换源时给新渲染器开一套**全新**
  `wl_surface`（`recreate_surfaces`），场景与图片/视频两个分支都走。
* **切换不再黑屏**：旧表面不立刻销毁，先移入过渡层继续显示旧壁纸最后一帧；新渲染器
  （或图片/视频首帧）真的上屏后才销毁（`drop_retired`）。实测切换全程 0 帧黑屏
  （此前约 350 ms）。

### Fixed — 粒子

* **dt 冻结**：暂停 / 遮挡 / 切后台时粒子不再按墙钟继续积分，恢复后不「跳帧」。
* **方向坐标系**：`DIR_SPACE`（世界 / 局部）按 WE 语义解析，2D 扇形按 15° 基准展开。
* **雾帧速**：雾层按场景帧率而不是固定步长推进。
* **屏幕空间 origin**：`origin` 在屏幕空间下不再被发射器变换重复叠加。
* **跟随父级开关**：`follow parent` 按粒子对象自己的开关决定是否吃父级变换。
* **精灵表网格**：`sheet` 的列/行布局与 `framemode` 对齐 WE，切帧不再串格。
* **颜色继承链**：恢复 `对象 → preset → material → 白` 的取色顺序（保留 `colorchange`）。
* **密度与尺寸**：`sizechange` 的 `endvalue` 缺省回到 0，密度按对象尺寸计算。

### English summary

Frame rate is now one number from one place: the control-plane `set fps`, clamped to
15–60 with a default of 25; `WE_SCENE_FPS` is ignored, changes are hot (no renderer
rebuild), and per-wallpaper overrides live in `.wallpaper-hub.json` (wallpaper file >
global default, never written implicitly). The audit's five root causes — competing
writers, two default/range conventions, a stale `scene_next`, fps resurrected from the
app state file on restart, and per-wallpaper fps living only in UI memory — are fixed.
Wallpaper switching no longer hangs: an in-flight `eglSwapBuffers` defers the whole
switch (`finish_pending_switch`), `rebuild_scene` gets the same guard, every source
change hands the renderer a fresh `wl_surface` (`recreate_surfaces`, both scene and
image/video branches), and the old surface stays mapped until the new first frame is
presented (`drop_retired`) — measured zero black frames, previously ~350 ms. Particles
got dt freezing, direction space, fog frame speed, screen-space origin, a follow-parent
toggle, sprite-sheet grid layout, the object→preset→material→white colour chain, and
density/size defaults.

## [0.2.0] - 2026-10-23

界面与筛选向 Wallpaper Engine 对齐的一版：工坊筛选按真实语义重写，三页的密度、
翻页与筛选面板布局重做。

### Changed

**筛选系统（工坊页）：按 WE 真实语义重写**

* **`excludedtags[]` 黑名单语义**：勾选 = **不排除**，只有未勾的项才进 `excludedtags[]`。
  组内 OR、组间 AND 全部由这一侧表达 —— 一页只发**一条**请求，不再按标签组合叉乘。
* **筛选组照抄 WE 词表**：类型（场景 / 视频 / 网页 / 应用程序 ＋ 壁纸 / 预设）、
  年龄分级（大众级 G / 家长指导 PG-13 / 成人 R-18）、分辨率（宽屏、超宽屏、双显示器、
  三显示器、纵向监视器/手机，每个宽高比子组带「所有 / 无」，另有「其他分辨率」
  「动态分辨率」）、标签（25 个真实风格标签，`Unspecified` 排在末尾，与 WE 一致）。
* **「仅显示」组**（WE 里唯一不可折叠的组）：广受好评 → `requiredtags[]=Approved`；
  移动端兼容 → 额外排除 Application / Web。
* **默认值 = WE 默认**：Application 不勾（WE 工坊浏览页同样不显示它）、PG-13 与 R-18 不勾、
  分辨率与标签全勾 ⇒ 默认查询只带 `excludedtags[]`，不带 `requiredtags[]`、不带 `searchtext`。
* **「重置过滤器」= 回到默认值**（再套 `defaultfilterconfig`），不是「清空筛选」。
* **分组数 5 → 4**：删掉「来源」组（Official / Workshop / Local）。引擎已不与 Steam 通信，
  来源不再是有效筛选维度；配置里残留的 `source:*` 行会按未知组丢弃。
* 筛选有单测钉住：从规格表**独立推导**「这些项没勾」时应有的 `excludedtags` 集合，
  再与生成的 URL 逐项比对（不靠肉眼对参数名）。

**界面**

一轮以「密度与可读性」为目标的界面整理（全部有布局单测钉住，不靠截图猜）：

* **筛选面板默认展开**，并记住手动折叠状态（`Group::expanded` 持久化到 `Config::workshop_fold`）。
  面板高度上限 28% 窗口高，超出部分在面板内部滚动，不再把详情区挤没。
* **发现页改为「热度推荐」**：不再复用筛选面板，直接走 `browsesort=trend` 的热门排序
  （`BrowseSurface::{Hot, Workshop}`），只带搜索词、不带筛选组；工坊页仍走完整筛选。
* **三页各自的底部翻页行**（`view_page_bar`）：首页 / 上一页 / 7 个页码 / 下一页 / 尾页，
  页码跟着当前页居中滚动，翻页不再需要回到顶部。
* **预览图与控件间距 16 px**：右侧面板的缩略预览和下面的属性控件分开，视觉上不再黏成一块。
* **网格滚动条留 12 px 沟槽**（`grid_scrollable` + `GRID_SCROLL_GUTTER`/`GRID_SCROLL_RESERVE`）：
  卡片右边缘不再压着滚动条；列数计算同时扣掉「滚动条 8 + 沟槽 12」，
  最右一张卡片不会被裁（滚动区是纵向的，横向没有滚动条可救）。
* **默认窗口 1488×900**（`WIN_DEFAULT`，开窗设置与 `AppModel` 初值共用一处）：
  默认档（280×158）一排 **3 列**、右侧固定 16 px 余量。旧默认 1400 只能排 2 列、
  右边空 ≈232 px（即用户说的「两列 + 一小列空白」）。

### English summary

Filters now mirror Wallpaper Engine's real semantics: a checkbox means *not excluded*, so only
unchecked items go into `excludedtags[]` (OR inside a group, AND across groups — one request per
page instead of a cross product); four groups copying WE's vocabulary (type, rating, resolution
with per-aspect "all/none", 25 style tags), an always-open "show only" group
(`requiredtags[]=Approved`, mobile-compatible → exclude Application/Web), WE's defaults
(Application, PG-13 and R-18 unchecked), and "reset" restoring those defaults rather than
clearing. The library/workshop UI got a density pass: filters open by default with persisted
collapse state, Discover becomes a `browsesort=trend` hot list, a bottom page bar on every page,
16 px between preview and controls, a 12 px grid scroll gutter, and a 1488×900 default window
(3 columns at the default card size).

## [0.1.0] - 2026-10-22

首个公开发布版本。First public release.

### Added

**场景解析（`we-scene`）**

* `scene.pkg` 解析：PKGV 容器、条目表、按需读取，容错旧/新写法的头。
* `.tex` 贴图解码：DXT/BC 压缩格式、mip 链、GIF/精灵图帧序列。
* `scene.json` 场景图解析：图层树、特效链、材质与着色器参数、粒子系统、
  骨骼动画（`mdl`）、时间轴与属性脚本。

**渲染器（`we-scene-render`）**

* 自研 GL/EGL 渲染器（GLES 3，走 `glow` + `khronos-egl`），无 CEF、无 WebView、
  无 Proton。
* 逐趟（pass）管线：组合 pass、特效 pass、渲染目标（RT）分配与依赖排序、
  中间缓冲复用。
* puppet 骨骼网格蒙皮（顶点权重 + 逐帧骨骼矩阵）。
* 遮罩烘焙（mask bake）：把遮罩/alpha 预烘到贴图，运行时只做采样。
* 链接层（linked layers）：同一场景内多个图层共享同一对象与变换。
* 文字对象：内嵌字体、系统字体回退、描边与阴影。
* 单帧离线渲染器（`we-scene-render` CLI）：同参数同像素，用于回归对比与差异定位。

**内核（`we-native`）**

* layer-shell 内核：每个输出一张 `wlr-layer-shell` `background` surface，真正的
  壁纸层，不是「藏起来的窗口」。
* 控制面：`$XDG_RUNTIME_DIR` 下的 Unix socket，一行一个 JSON 的请求/响应。
* 视频壁纸零拷贝路径（dmabuf → EGLImage，不经 CPU 拷贝）。
* 遮挡休眠：被全屏/最大化窗口遮挡时停止渲染并 `SIGSTOP` 解码进程，露出时恢复。
* frame callback 驱动的帧率控制，支持逐场景 fps 表。
* 看门狗：主循环卡死或合成器无响应时以非零码退出，交给 systemd 重启。

**界面（`wallpaper-hub`，libcosmic）**

* 壁纸库网格视图，列数随窗口宽度自适应。
* 工坊浏览视图（搜索、筛选、详情页）。
* 属性面板：作者暴露的用户属性（颜色、滑杆、开关、下拉、文字）实时下发到内核。
* 圆形色盘（HSV），拖动即时预览。
* 逐场景 fps 与播放速度（0.25× ~ 3.0×，步进 0.05）。
* 场景音频音量滑杆。

**打包与工程**

* `packaging/build-deb.sh`：一条命令产出可 `apt install ./x.deb` 的 amd64 包；
  `Depends` 由 `dpkg-shlibdeps` 从两个 ELF 实测计算，不靠手写猜测。
* systemd 用户单元（内核 + UI）、desktop entry、hicolor 图标。
* CI（`cargo check`）与 issue 模板。

### Changed

* **壁纸库根目录成为正式概念**：默认 `~/Templates`，优先级为
  `WPHUB_LIBRARY_DIRS` > UI 设置 > 状态文件 > 默认值；Steam 工坊目录降级为
  「存在才扫」的可选来源，引擎不再需要 Steam 客户端。
* 缩略图三档尺寸 + 响应式网格，面板变宽不再挤爆格子。
* UI 去掉登录/订阅入口 —— 引擎从不与 Steam 通信。
* 播放速度与场景音频滑杆归入「引擎内置项」，与作者属性分开。
* `.deb` 去掉 `Suggests: steam`，长描述改写为「壁纸来自本地目录」。
* `build-deb.sh` 在构建前 `unset LD_LIBRARY_PATH`/`LD_PRELOAD`，避免私有 GL/ffmpeg
  sysroot 泄漏进链接步骤导致 `Depends` 算错。
* `wallpaper-hub.service` 改为 `Restart=on-failure` + `SuccessExitStatus=0`：关窗口
  是正常退出，不拉起；崩溃才重启。

### Fixed

* 属性绑定：`{"user": …}` 形式的属性引用现在正确解析（此前整条属性静默失效）。
* 数值型条件比较：`>`/`<`/`==` 在 number 与 string 混用时按数值比较。
* 遮罩空间：遮罩在正确坐标系里采样，不再随父层缩放漂移。
* 负 scale 镜像：与 参考实现行为对齐 —— **不镜像**。
* 单帧离线渲染器由「两遍上屏」改为「一遍」，输出与实时路径逐像素一致。
* 关闭窗口不再复活（见上：unit 的 `Restart`/`SuccessExitStatus` 组合）。
* **调壁纸音量不再改系统音量**：改为 per-stream —— 音量只作用于我们自己 spawn 的
  播放流（`pactl set-sink-input-volume`，用 `-P we.stream.id=<tag>` 唯一定位），
  不再碰 `@DEFAULT_SINK@`；UI 也不再从 sink 读滑杆初值。
* 颜色/滑杆拖动 20 Hz 节流，拖动时不再把内核消息队列打满。

### Notes

* 预编译 `.deb` 在 **Debian forky** 上构建，`Depends` 含 **`libc6 (>= 2.43)`**。
  Debian 13（trixie）、Ubuntu 24.04/22.04 及更旧的系统装不上；请在这些系统上跑
  `./packaging/build-deb.sh` 自建，脚本会在本机重算 `Depends`。
* 仅在有限的场景样本上验证过（开发期约 17 个场景）。复杂特效与遮罩语义仍可能与
  原引擎有差异，欢迎带 workshop id 报 issue。
* 仅支持 Wayland（主要测 COSMIC）；X11 未实现。
* 本仓库不含任何 Steam 内容或壁纸素材，不需要账号 / SteamID / token，不做登录、
  订阅或下载。

### English summary

First public release: a native Wayland engine for Wallpaper Engine *scene* wallpapers.
Added `scene.pkg`/`.tex`/`scene.json` parsing, a from-scratch GL/EGL renderer (pass
pipeline, render targets, puppet skinning, baked masks, linked layers, text objects),
a layer-shell kernel (JSON control socket, zero-copy video, occlusion sleep, frame
callbacks), a libcosmic UI (library grid, workshop browser, properties panel, circular
colour wheel, per-scene fps), a single-frame offline renderer, and a `build-deb.sh`
that computes `Depends` from the binaries. Library roots are now a first-class concept
(default `~/Templates`; Steam is an optional scan source). Fixed user-property binding
(`{"user": …}`), numeric conditionals, mask space, negative-scale mirroring,
double-present in the offline renderer, window-close respawn, and — most visibly —
the wallpaper volume slider no longer moves the system volume (per-stream gain).
Note: the prebuilt `.deb` requires `libc6 >= 2.43` (built on Debian forky).

[1.1.13]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.12...v1.1.13
[1.1.12]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.11...v1.1.12
[1.1.11]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.10...v1.1.11
[1.1.10]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.9...v1.1.10
[1.1.9]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.8...v1.1.9
[1.1.8]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.7...v1.1.8
[1.1.7]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.6...v1.1.7
[1.1.6]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.5...v1.1.6
[1.1.5]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.4...v1.1.5
[1.1.4]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.3...v1.1.4
[1.1.3]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.2...v1.1.3
[1.1.2]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.1...v1.1.2
[1.1.1]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.1.0...v1.1.1
[1.1.0]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.0.3...v1.1.0
[1.0.3]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.0.2...v1.0.3
[1.0.2]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.0.1...v1.0.2
[1.0.1]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v0.4.5...v1.0.0
[0.4.5]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v0.4.4...v0.4.5
[0.4.4]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v0.4.3...v0.4.4
[0.4.3]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v0.4.2...v0.4.3
[0.4.2]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Sunrise-Valley/wallpaper-hub/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Sunrise-Valley/wallpaper-hub/releases/tag/v0.1.0
