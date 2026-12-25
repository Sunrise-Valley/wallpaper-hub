<p align="center">
  <img src="docs/assets/logo.svg" width="120" alt="Wallpaper Hub logo">
</p>

<h1 align="center">Wallpaper Hub</h1>

<p align="center"><a href="README.md">中文</a> | <strong>English</strong></p>

<p align="center">
  <a href="https://sunrise-valley.github.io/wallpaper-hub/"><img alt="Official website" src="https://img.shields.io/badge/website-wallpaper--hub-0f766e"></a>
  <a href="https://github.com/Sunrise-Valley/wallpaper-hub/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Sunrise-Valley/wallpaper-hub/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/Sunrise-Valley/wallpaper-hub/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Sunrise-Valley/wallpaper-hub"></a>
  <img alt="License: MIT-NC" src="https://img.shields.io/badge/license-MIT--NC-blue">
  <img alt="Platform: Linux / Wayland" src="https://img.shields.io/badge/platform-Linux%20%2F%20Wayland-informational">
</p>

**A native Linux engine for Wallpaper Engine *scene* wallpapers: renders `scene.pkg`
on a `wlr-layer-shell` background surface on Wayland — no Wine, no Electron, no
WebView.**

- Own Rust parser + GL/EGL renderer for scene, video and image wallpapers.
- libcosmic front-end: library browsing, workshop search/filters, property editing,
  playlists, profiles and condition-based Smart Scenes (time, weekday, power, displays,
  sunrise/sunset from local coordinates, and system light/dark appearance),
  per-wallpaper fps and volume.
- Downloads page: four concurrent jobs, per-job cancel, completed/failed/cancelled
  history.
- Optional workshop downloads: Steam Mobile App QR login, quarantine and structural
  validation before import.

> [!IMPORTANT]
> **Wallpaper Engine official built-in assets are not bundled in this repository or
> its packages.** Wallpaper Hub ships its own MIT-NC-licensed compatibility fallback
> assets (base shaders, shared shader helpers and particle/material compatibility
> layers). The renderer uses only resources inside `scene.pkg` and these built-in
> assets; it never scans or loads Steam / Wallpaper Engine `assets` directories,
> so scenes render out of the box without Wallpaper Engine installed.

<p align="center">
  <img src="docs/assets/hub-ui.png" width="1200" alt="Wallpaper Hub main window: installed wallpapers with details and properties">
</p>

**Version:** 1.1.15 ·
[Website](https://sunrise-valley.github.io/wallpaper-hub/) ·
[Releases](https://github.com/Sunrise-Valley/wallpaper-hub/releases) ·
[CHANGELOG](CHANGELOG.md) ·
[Documentation](docs/README.md)

## Documentation

| Document | Contents |
|---|---|
| [Website](https://sunrise-valley.github.io/wallpaper-hub/) | Features, installers, compatibility and FAQ |
| [Architecture](docs/ARCHITECTURE.md) | Parser, renderer, kernel, control plane, data on disk |
| [Building](docs/BUILDING.md) | Dependencies, per-crate builds, running, tests |
| [Packaging](docs/PACKAGING.md) | Debian/Kubuntu/forky packages, verification, release checklist |
| [Compatibility](docs/COMPATIBILITY.md) | Desktop/compositor support, GNOME/Ubuntu notes |
| [Security](docs/SECURITY.md) | Threat model, input limits, vulnerability reporting |
| [Third-party notices](THIRD_PARTY_NOTICES.md) | Vendored code, dependency and artwork licenses |
| [Contributing](CONTRIBUTING.md) | Ground rules, tests, code conventions |

## Desktop compatibility

The wallpaper layer needs `zwlr_layer_shell_v1`. Wayland alone is not enough: the
compositor must implement that optional protocol.

| Desktop / compositor | Wallpaper layer | Hub UI |
|---|---|---|
| KDE Plasma 6 / 5.27 (Wayland) | ✅ | ✅ |
| Sway / Hyprland / Wayfire / Niri and other wlroots | ✅ | ✅ |
| COSMIC | ✅ | ✅ (native target) |
| GNOME (Mutter), including Ubuntu 24.04 / 26.04 | ❌ | ⚠️ UI only |
| X11 | ❌ | ❌ |

GNOME does not implement `wlr-layer-shell`; Ubuntu 26.04 is Wayland-only and no longer
offers an Xorg session to fall back to. Ubuntu users should use Kubuntu/Plasma. See
[Compatibility](docs/COMPATIBILITY.md).

## Install

Only **two packages** are needed now (deb + rpm; both bundle private FFmpeg and require
glibc ≥ 2.39), from [Releases](https://github.com/Sunrise-Valley/wallpaper-hub/releases):

| System | Package | Notes |
|---|---|---|
| Debian 13 / Ubuntu 24.04–26.x / Debian forky+ | `wallpaper-hub_1.1.15_amd64.deb` | apt-family universal package; no system ffmpeg/libav required |
| Fedora 40+ / RHEL 10+ / openSUSE | `wallpaper-hub-1.1.15-1.x86_64.rpm` | dnf/zypper-family universal package; same bundled FFmpeg |

```sh
sudo apt install ./wallpaper-hub_1.1.15_amd64.deb
# or: sudo dnf install ./wallpaper-hub-1.1.15-1.x86_64.rpm
systemctl --user daemon-reload
systemctl --user enable --now wallpaper-native-kernel.service wallpaper-hub.service
```

`enable` installs autostart links for both `graphical-session.target` (COSMIC /
wlroots sessions) and `plasma-workspace.target` (KDE Plasma 5.27 / 6). The kernel service
is bound to the UI background lifecycle: closing the main window keeps the UI in the
tray and the wallpaper running; quitting from the tray or stopping `wallpaper-hub.service`
stops the kernel and the wallpaper as well (you can still stop the kernel directly with
`systemctl --user stop wallpaper-native-kernel.service`).

For other distributions (e.g. Arch/Nix) or local changes, see [Building](docs/BUILDING.md),
or run `packaging/build-deb.sh` / `packaging/build-rpm.sh`.

## Quick start

- The library defaults to `~/Pictures/Wallpapers` (following the system Pictures
  directory; one wallpaper per subdirectory). An existing `~/Templates` is kept as a
  secondary root; override everything with `WPHUB_LIBRARY_DIRS` (colon-separated).
- UI pages: Wallpapers / Workshop / Downloads / Settings; workshop results can be
  downloaded directly into the library.
- CLI: `we-ctl apply-scene <id|path>`, `pause`, `status` (the source tree ships it
  as `scripts/we-ctl`); target one or more screens with `--output <name>` /
  `--outputs A,B`, and use `we-ctl unassign` to drop per-screen overrides.
- Closing the main window keeps the UI in the tray and the wallpaper running; quitting
  the UI from the tray also stops the kernel and closes the wallpaper (you can still
  stop it directly with `systemctl --user stop wallpaper-native-kernel.service`).
- Downloads accept scene / video / image only. `application` / `web`, scripts, archives,
  symlinks and executables are rejected before import. The workshop detail panel offers an
  opt-in "Also subscribe on Steam Workshop" checkbox (unchecked by default; downloads never
  change your subscription list automatically).

## Features

- **Scene rendering**: `scene.pkg` (PKGV / TEX / scene.json), pass pipeline with render
  targets, puppet skinning, effect chains, masks/linked layers, text objects.
- **Interaction and properties**: pointer-driven effects/parallax/particles; author
  text/color/bool/combo/slider properties edited live; script properties run embedded
  JavaScript with resource limits.
- **Playback**: per-wallpaper fps (24–60), time scale (0.25–3.0), volume/mute; no black
  frame when switching wallpapers.
- **Video/image**: private bundled FFmpeg (LGPL, no system ffmpeg required) with optional in-process VAAPI zero-copy; images keep
  their aspect ratio.
- **Video textures**: MP4 payloads embedded in `.tex` files decode frame by frame on the
  scene clock and upload as dynamic textures, preferring VAAPI hardware decoding with a
  software fallback (`WE_VIDEO_TEX=0` disables, `WE_VTEX_HW=0` forces software).
- **Audio response**: 16-band PipeWire/PulseAudio spectrum; on multi-monitor setups the
  supervisor captures once and broadcasts the spectrum to every screen.
- **Occlusion sleep**: fullscreen windows/lock screen stop rendering and pause ffmpeg;
  CPU usage drops close to zero. Supported on COSMIC, wlroots (sway / Hyprland / Wayfire)
  and KDE Plasma (KWin), evaluated independently per output on multi-screen setups.
- **Downloads**: native Steam protocol with QR login, quarantine plus structural
  validation, four concurrent jobs with per-job cancel.
- **Offline rendering**: deterministic single-frame output for comparison and
  regression testing.

## Differences from common setups

| | Typical Linux WE player | Wallpaper Hub |
|---|---|---|
| Runtime | Wine + D3D translation, or Electron/CEF | Native Rust, EGL/GLES, no embedded browser |
| Surface | Normal window / X11 root | One `zwlr_layer_shell_v1` background layer per output |
| Formats | Subset reimplementation or proprietary runtime | Own PKGV/TEX/scene.json/MDLV parsers |
| Verification | Visual inspection | Deterministic offline frames |

## Known limitations

- The test corpus is limited; not every workshop wallpaper is reproduced exactly. Report
  issues with the workshop id.
- Wayland only; GNOME can only use the hub UI, X11 is unsupported.
- Multi-monitor: copy-to-all is the default, and each screen can also have its own
  wallpaper (`status.screens` / control-plane `outputs` targets). Each output renders,
  paces and sleep-gates independently; spanning a single wallpaper across outputs is
  available from Settings → Displays or `we-ctl span`; per-screen property overrides are
  not implemented yet; scene soundtracks and video audio tracks play from the primary
  output only by default, with a Settings → Audio option to assign another output as the
  single audio owner (falling back to primary if it disconnects).
- Some scenes reference built-in shaders/models. Raw official Wallpaper Engine built-in
  asset files are **not bundled** in this repository or its packages, and the renderer
  does not search external Steam / Wallpaper Engine asset directories. It uses only
  resources inside `scene.pkg` and its built-in MIT-NC-licensed compatibility assets
  (shaders, utility descriptors, reference-restyled compatibility textures and
  procedural utility textures), so scenes render without Wallpaper Engine. Lookup
  order: resources inside `scene.pkg` → built-in compatibility assets.
- Workshop scenes normally bundle materials they reference from other items inside
  `scene.pkg`; if something is genuinely missing, the Downloads page and the
  wallpaper's property page offer a download shortcut for the referenced item. Nothing
  is downloaded automatically and no items are subscribed.
- Embedded MP4 video textures prefer VAAPI hardware decoding and fall back to software
  per-frame decoding when the device or bitstream is unsupported; they cost one
  background decode thread plus a small amount of GPU memory.
- Downloads perform structural validation only, not antivirus scanning; see
  [Security](docs/SECURITY.md) for the threat model.

## Legal

The project source code and built-in compatibility render assets
(`crates/we-scene-render/assets-fallback/`, including procedural utility textures and
reference-guided restyled compatibility textures) are maintained by the project and
distributed under the MIT Non-Commercial (MIT-NC) license (SPDX: `LicenseRef-MIT-NC`,
see [LICENSE](LICENSE)) for non-commercial purposes only. Wallpaper Engine program
files and original built-in asset files (shaders, effects, materials, models, fonts,
raw textures, etc.) are **not included** in this repository or in its packages, and
the renderer does not scan or read them at runtime; the built-in textures are derived
restyled reconstructions and no raw reference files are stored here. Official names
and original assets remain the property of their respective rights holders;
third-party components keep their own licenses. See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
Wallpaper Engine is a trademark of its owner and this project is not affiliated with
Valve or Wallpaper Engine. Wallpapers are supplied by you; use only content you have
the right to use. Format knowledge comes from public data files and independent
verification.

Optional workshop downloads use your own Steam account and are subject to Valve's
Steam Subscriber Agreement and Wallpaper Engine's terms. The project does not change
subscriptions or account state, and does not bypass Steam authentication or DRM.

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for third-party components and
licenses.

## Contributing

Include the workshop id / scene log in issues. See [CONTRIBUTING.md](CONTRIBUTING.md)
and [Building](docs/BUILDING.md) for tests and conventions.
