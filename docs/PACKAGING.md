# Packaging

The project ships **one universal Debian package** per version (once a legal release is
cut; historical 1.1.7 and earlier releases had per-target packages):

| Target | Release asset name | Dependencies |
|---|---|---|
| Debian 13 / Ubuntu 24.04–26.x / Debian forky+ | `wallpaper-hub_<version>_amd64.deb` | glibc ≥ 2.39, libva2, libdrm2, Wayland/XKB/EGL/Vulkan |
| Fedora 40+ / RHEL 10+ / openSUSE | `wallpaper-hub-<version>-1.x86_64.rpm` | glibc ≥ 2.39, libva/libva-drm, libdrm, Wayland/XKB/EGL/Vulkan, python3 |

The package bundles its own **private FFmpeg runtime** under `/usr/lib/wallpaper-hub/`
(shared libraries + `ffmpeg`/`ffprobe`, built once from the pinned LGPL FFmpeg source in
an Ubuntu 24.04 Docker image). `we-native` links to the private libraries with
RUNPATH `$ORIGIN/../lib/wallpaper-hub`, so there is no dependency on the host's
`libav*60/61/62/63` packages or an `ffmpeg` executable. Building on the oldest supported
glibc baseline (Ubuntu 24.04, glibc 2.39) keeps the binary forward-compatible across
Debian 13, Ubuntu 24.04/24.10/25.04/25.10/26.04 and forky.

## Package contents

- `/usr/bin/wallpaper-hub` — libcosmic front-end.
- `/usr/bin/we-native` — layer-shell kernel.
- `/usr/bin/we-ctl` — control-plane CLI (Python 3).
- `/usr/lib/wallpaper-hub/` — private FFmpeg 8.0.1 runtime (`libav*`/`libsw*`, `ffmpeg`,
  `ffprobe`; LGPL-2.1-or-later, license texts under
  `/usr/share/doc/wallpaper-hub/ffmpeg/`).
- `/usr/lib/systemd/user/wallpaper-hub.service` and
  `wallpaper-native-kernel.service`.
- **No Wallpaper Engine program files or raw asset dumps are bundled or read.**
  `/usr/share/wallpaper-hub/assets-fallback/` holds MIT-NC compatibility shaders/helpers,
  utility descriptors and built-in textures (particle/gradient/noise/perlin textures are
  reference-guided restyled reconstructions; constant utilities and clouds mask are
  procedural). Together with resources inside `scene.pkg` they are the renderer's only
  asset source; external Steam / Wallpaper Engine asset directories are not scanned. See
  `THIRD_PARTY_NOTICES.md`.
- desktop entry, hidden `wallpaper-hub-kernel.desktop`
  (`Exec=/usr/bin/we-native`, `X-KDE-Wayland-Interfaces=org_kde_plasma_window_management`
  for KWin ≤ 6.7 occlusion-sleep permission; custom builds get an equivalent user-level
  entry auto-written on KDE sessions), AppStream metadata
  (`/usr/share/metainfo/`), hicolor icon,
  manual pages under `/usr/share/man/man1/`, and
  README/CHANGELOG/ARCHITECTURE/COMPATIBILITY/SECURITY and
  `THIRD_PARTY_NOTICES.md` under `/usr/share/doc/wallpaper-hub/`.
- `Depends` is computed by `dpkg-shlibdeps`; `libegl1` and `libvulkan1` are added
  explicitly because they are loaded with `dlopen`.

## Build

1. Build the private FFmpeg runtime in Docker (Ubuntu 24.04, pinned source + SHA-256,
   LGPL config, RUNPATH `$ORIGIN` on every private library/tool):

   ```sh
   packaging/ffmpeg/build-bundle.sh        # -> scratch/ffmpeg-bundle/{include,lib,bin,licenses}
   ```

2. Build the package in an **Ubuntu 24.04** environment (Docker/rootfs/bwrap; glibc 2.39
   baseline) so the ELF and bundled runtime remain forward-compatible:

   ```sh
   ./packaging/build-deb.sh
   ```

   The script uses `FFMPEG_DEV_ROOT=scratch/ffmpeg-bundle`, links with RUNPATH
   `$ORIGIN/../lib/wallpaper-hub`, stages the private libraries/tools, computes `Depends`
   with `dpkg-shlibdeps` (ignoring private libavs and keeping their real system deps such
   as `libva2`/`libdrm2`), and writes `dist/wallpaper-hub_<version>_amd64.deb`.

3. Build the matching RPM from the same staged tree (Fedora 42 Docker only runs
   `rpmbuild`; binaries still come from the Ubuntu 24.04 baseline to keep glibc 2.39):

   ```sh
   packaging/build-rpm.sh   # -> dist/wallpaper-hub-<version>-1.x86_64.rpm
   ```

   The spec (`packaging/rpm/wallpaper-hub.spec`) embeds the same private FFmpeg tree and
   auto-generated ELF dependencies plus explicit sonames for `dlopen`'d EGL/Vulkan and
   Python; `rpmbuild` runs as the invoking user (`--user`) so `dist/` stays removable.

`dist/` is git-ignored. The default version comes from
`crates/wallpaper-hub/Cargo.toml`; `VERSION=` overrides it for local test builds.
Smoke-test the artifact by extracting it (`dpkg-deb -x`) and running
`usr/bin/we-native --version` plus `--video-probe` with `PATH=/nonexistent`; the private
libs/tools must load from `usr/lib/wallpaper-hub/` alone. Historical per-target package
builds (Debian 13 / Kubuntu 24.04 / forky) are obsolete.

## Release checklist

1. Bump the version in `crates/wallpaper-hub/Cargo.toml` and
   `crates/we-native/Cargo.toml`; update the two lockfiles and README package names.
   Also update the `<release>` entry in
   `crates/wallpaper-hub/resources/app.metainfo.xml`.
2. Move the `[Unreleased]` notes in `CHANGELOG.md` to the new version.
3. Run the tests in each crate (`cargo test --locked`; the Steam live tests are
   ignored by default).
4. Build the FFmpeg bundle (`packaging/ffmpeg/build-bundle.sh`), the universal deb on Ubuntu 24.04, and the RPM from the same staged tree (`packaging/build-rpm.sh`).
5. Verify the package (replace `<version>` with the version you built):
   ```sh
   dpkg-deb -f <deb> Package Version Architecture Depends
   dpkg-deb -x <deb> /tmp/pkg && strings /tmp/pkg/usr/bin/wallpaper-hub | grep -F '<version>'
   appstreamcli validate --no-net /tmp/pkg/usr/share/metainfo/*.metainfo.xml
   desktop-file-validate /tmp/pkg/usr/share/applications/*.desktop
   ```
6. Record the SHA-256 of each `.deb`.
7. Commit, create an annotated tag, push `main` and the tag.
8. Create a GitHub Release and attach the `.deb` and `.rpm`. Do not commit `dist/`.

## Reproducibility

`packaging/build-deb.sh` pins archive timestamps to the last commit date
(`SOURCE_DATE_EPOCH`), strips the binaries, and stages a fixed file list. Two builds
from the same source and target should be byte-identical; different targets are
expected to differ.

See [Compatibility](COMPATIBILITY.md) for which desktops each package can run on.
