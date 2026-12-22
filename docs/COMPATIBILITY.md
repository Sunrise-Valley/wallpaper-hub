# Desktop compatibility

The wallpaper layer is a `zwlr_layer_shell_v1` (wlr-layer-shell) background surface,
one surface per output. Wayland itself is not enough: the compositor must implement
that optional protocol. GNOME's Mutter does not.

| Desktop / compositor | Wallpaper layer | Hub UI |
|---|---|---|
| KDE Plasma 6 / 5.27 (Wayland) | ✅ | ✅ |
| Sway / Hyprland / Wayfire / Niri and other wlroots compositors | ✅ | ✅ |
| COSMIC | ✅ | ✅ (native target) |
| GNOME (Mutter), including Ubuntu 24.04 / 26.04 | ❌ | ⚠️ limited |
| X11 | ❌ | ❌ |

## GNOME

GNOME draws its own background inside GNOME Shell; there is no protocol that lets a
normal client place a surface behind it. `wlr-layer-shell` is not implemented by Mutter,
so `we-native` cannot create the wallpaper layer.

- On GNOME, the hub can still be launched as an ordinary application, but it cannot show
  a wallpaper.
- Ubuntu 24.04 defaults to GNOME on Wayland. Ubuntu 26.04 is Wayland-only and no longer
  offers an “Ubuntu on Xorg” session, so switching to Xorg is not a workaround.
- XWayland does not help: an X11 application is still a normal Wayland window to Mutter,
  not a desktop background.
- A future GNOME integration would need a GNOME Shell extension plus a headless frame
  source; it is not part of 1.1.x.

Use KDE Plasma (for example Kubuntu) or a wlroots compositor if you need the wallpaper
layer. GNOME users can still use the hub for browsing/downloading, but should treat the
live wallpaper feature as unsupported.

## Ubuntu / Kubuntu

- **Ubuntu Desktop 24.04 (GNOME)**: hub UI only.
- **Ubuntu Desktop 26.04 (GNOME 50, Wayland-only)**: hub UI only.
- **Kubuntu 24.04 (Plasma 5.27 / Wayland)**: full support.
- **Kubuntu 26.04 (Plasma 6.6 / Wayland)**: expected full support with the same
  universal package (`glibc ≥ 2.39`, built on Ubuntu 24.04); no per-release package is
  needed. The 1.1.10 package was installed and smoke-tested in an Ubuntu 26.04 rootfs
  (version + bundled FFmpeg); a real Kubuntu 26.04 Plasma session has not been tested.

## Other limitations outside COSMIC

- The tray uses StatusNotifierItem. KDE supports it natively; GNOME needs the
  AppIndicator extension.
- Multi-output: the kernel supervisor runs one single-output worker per connected
  output. Applying a wallpaper without a target copies it to every screen (and stores
  it as the default for newly connected screens); per-screen assignments are stored in
  `~/.local/share/wallpaper-hub/screen_assignments.json`. Each output has its own
  renderer, frame pacing and occlusion sleep. Spanning one wallpaper across outputs is
  supported (`we-ctl span` or Settings → Displays): outputs are laid out by their logical
  position/size into a virtual canvas and each renders its slice. Scene soundtracks and
  video audio tracks play from the primary output by default (single route; Settings →
  Audio can assign another output as the single audio owner, falling back to primary on
  disconnect). Audio spectrum capture is centralized in the supervisor: one `parec` /
  analyzer stream is broadcast to all workers (monitor mode), or the audio-owner worker's
  analysis is relayed in `own` mode; non-primary outputs use `wl_pointer` for
  pointer-driven effects (the global cursor session is attached to the primary output).
- Occlusion sleep is implemented per compositor protocol: COSMIC
  (`zcosmic_toplevel_info_v1`), wlroots (`zwlr_foreign_toplevel_manager_v1`, e.g. sway /
  Hyprland / Wayfire), and KDE Plasma (`org_kde_plasma_window_management`). GNOME has
  none of these and never creates a wallpaper surface anyway.
- On KDE Plasma, KWin 6.8+ allows `org_kde_plasma_window_management` to ordinary
  (non-sandboxed) clients. KWin ≤ 6.7 only announces it when the executable matches a
  `.desktop` file whose `Exec=` is an absolute path and whose
  `X-KDE-Wayland-Interfaces=` lists `org_kde_plasma_window_management`; the Debian
  package installs hidden `/usr/share/applications/wallpaper-hub-kernel.desktop`
  (`Exec=/usr/bin/we-native`) for this. On a KDE session `we-native` also checks its
  own canonical executable path before connecting: for custom/source builds it writes
  `$XDG_DATA_HOME/applications/wallpaper-hub-kernel.desktop` automatically and
  refreshes KService with `kbuildsycoca6`/`kbuildsycoca5` when available, so no manual
  configuration or relogin is needed. KWin denies restricted interfaces to sandboxed
  clients, so KDE occlusion sleep is not available inside a sandbox.
- Wallpaper Engine official built-in assets are not bundled. Original MIT-licensed
  compatibility fallback assets (shaders, utility descriptors and procedural textures)
  are included so scenes still render without Wallpaper Engine; official assets, when
  installed through Steam, take precedence for maximum fidelity. The renderer auto-detects native Steam (`~/.steam/steam`,
  `~/.local/share/Steam`, `~/Steam`), Flatpak/Snap Steam roots, and additional
  libraries from `libraryfolders.vdf`; `WE_ASSETS_DIR` can point to an `assets/`
  directory explicitly.
- Multi-output occlusion sleep matches each window to its output: wlroots reports the
  outputs a toplevel occupies, KDE matches the window's absolute geometry against
  output logical rectangles, and COSMIC uses the geometry event's output. KWin's
  implementation broadcasts window events to every bound client, so the one-worker-per-
  output model still tracks per-output state.
- The mini properties panel and “activate window” path are most complete on COSMIC.
- Multi-output, fractional scaling and hot-plug behaviour depend on the compositor.
See [Building](BUILDING.md) for development and [Packaging](PACKAGING.md) for the
available release targets.
