# Wallpaper Engine 官方内置资产（bundled）

本目录是从用户下载的 Wallpaper Engine `assets/` 原样移入项目的官方内置资源：

- `shaders/`：内置 vertex/fragment shader 与公共头文件
- `effects/`、`materials/`、`presets/`、`quickeffects/`、`scenes/`：内置特效与材质
- `models/`、`particles/`、`fonts/`、`scripts/`、`zcompat/`：内置模型、粒子、字体等

原下载目录中的 `datasets/`（WE 的 AI 数据集 / ONNX 模型，约 322 MB）**未包含**在仓库
和安装包中（渲染器不读取它，也避免超过 GitHub 单文件 100 MB 限制）；如需使用可放回
本目录（`we-assets/datasets/` 已被 `.gitignore` 忽略）。

## 版权与许可

这些文件版权归 Wallpaper Engine 及其权利人所有，**不适用本项目的 MIT 许可**。
随项目源码和安装包提供，仅用于渲染引用了引擎内置 shader/model 的场景壁纸；
本项目与 Valve / Wallpaper Engine 无关联。

字体目录中保留了各字体的原始许可证/说明文本（如 `fonts/SIL Open Font License.txt`）。
如需再分发本目录，请自行确认拥有相应权利。详见 `THIRD_PARTY_NOTICES.md` 与
`packaging/copyright`。

## 运行时查找顺序

`crates/we-scene-render/src/lib.rs` 的 `SceneRenderer::external_assets()`：

1. `WE_ASSETS_DIR` 环境变量（仅当路径是已存在目录时生效，用于开发/调试覆盖）
2. 可执行文件同前缀的 `share/wallpaper-hub/we-assets`
   （安装后即 `/usr/share/wallpaper-hub/we-assets`；Flatpak 中为 `/app/share/wallpaper-hub/we-assets`）
3. 源码树根目录的 `we-assets/`（本地构建/测试）
4. `/usr/share/wallpaper-hub/we-assets`

场景包 `scene.pkg` 内自带的 shader/model 始终优先于本目录。
