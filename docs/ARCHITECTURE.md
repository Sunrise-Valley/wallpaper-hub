# Architecture

This document describes how Wallpaper Hub is put together: the three blocks, the control
plane between them, the renderer's pass model, and the failure-handling machinery that
keeps a broken wallpaper from taking the desktop with it.

Everything here is implemented in this repository. There is no Wine, no D3D translation
layer, no embedded browser.

---

## 1. The three blocks

```
 ┌────────────────────────────────────────────────────────────────────────┐
 │ UI — crates/wallpaper-hub                                              │
 │                                                                        │
 │  libcosmic application (COSMIC / iced)                                 │
 │   · library scan: local library roots (+ optional Steam dir) → list    │
 │   · workshop metadata browsing (thumbnails, search, paging)            │
 │   · detail panel: author user-properties (bool/color/text/combo/slider)│
 │   · settings: per-scene fps, render scale, effects, sleep policy       │
 │   · all state changes go out as control-plane commands                 │
 └───────────────────────────────┬────────────────────────────────────────┘
                                 │  unix stream socket
                                 │  $XDG_RUNTIME_DIR/wallpaper-hub/kernel.sock
                                 │  request:  one JSON object + "\n"
                                 │  response: one JSON object + "\n"
 ┌───────────────────────────────▼────────────────────────────────────────┐
 │ KERNEL — crates/we-native                                              │
 │                                                                        │
 │  main loop (calloop, one Wayland event queue)                          │
 │   · one zwlr_layer_shell_v1 surface per wl_output, background layer    │
 │   · viewporter: render at physical size, advertise logical size        │
 │   · wl_pointer (on our surface) + ext_image_copy_capture cursor        │
 │     session (global pointer) → renderer.set_mouse()                     │
 │   · control socket thread → apply/pause/quit/set/set-prop/mouse/audio  │
 │   · video wallpapers: ffmpeg child process, SIGSTOP when not visible   │
 │   · audio: PipeWire/Pulse sink enumeration + 16-band spectrum          │
 │   · guards: watchdog, display_guard, commit_guard, slowloop            │
 └───────────────────────────────┬────────────────────────────────────────┘
                                 │  direct Rust calls (linked as a library)
 ┌───────────────────────────────▼────────────────────────────────────────┐
 │ RENDERER — crates/we-scene-render                                      │
 │                                                                        │
 │  SceneRenderer::open(dir, w, h)                                        │
 │   · we_scene::pkg  → PKGV entries (scene.json, textures, effects)      │
 │   · we_scene::tex  → TEXV/TEXI/TEXB → decoded RGBA / DXT              │
 │   · we_scene::scene→ objects, camera, general, effects, scripts        │
 │   · compile: objects → passes (target RT, shader, uniforms, blend)     │
 │   · per frame: advance clocks → resolve uniforms → draw pass 0..N      │
 │   → screen FBO, or → dmabuf for the zero-copy path                     │
 └───────────────────────────────┬────────────────────────────────────────┘
                                 │
                    wl_surface (layer-shell background)
                                 │
                          compositor → display
```

The UI never talks to GL or the wallpaper layer directly. The kernel never parses
`scene.pkg` itself — it hands the wallpaper directory to the renderer. The renderer knows
nothing about surfaces; it draws into whatever FBO / dmabuf it is given. That split is
what makes the offline single-frame CLI possible: same renderer, same scene, no
compositor.

Renderer shader/resource lookup is `scene.pkg` → built-in MIT-NC-licensed compatibility
assets in `crates/we-scene-render/assets-fallback/` (installed as
`/usr/share/wallpaper-hub/assets-fallback/`). The renderer never scans or loads external
Wallpaper Engine / Steam asset directories. The built-in set contains compatible
shader/helper implementations, minimal utility-layer descriptors and fallback textures
(procedural constants/cloud mask plus reference-guided restyled particle, gradient and
noise/perlin textures).

The UI is the control-plane client of the kernel service. The kernel runs as the user
service `wallpaper-native-kernel.service`, bound to the UI's background lifecycle:
closing the main window keeps the UI in the tray so the kernel keeps rendering; exiting
the UI (tray quit / SIGTERM) or stopping `wallpaper-hub.service` stops the kernel as well
(the UI exit hook stops the service; `PartOf=` in the kernel unit propagates UI service
stop/restart). All privileged Wayland protocols, media decoding and audio stay in that
host service.

Two dependency-free shared crates sit underneath these blocks:

* `we-core` — XDG paths, library-root resolution and Steam Workshop library/VDF parsing.
  The UI, kernel and renderer re-export the same rules instead of keeping mirrored copies.
* `we-protocol` — wire protocol version/service constants, `hello` handshake, JSON scalar
  helpers and the event-envelope format shared by both ends of the control plane.

---

## 2. Control plane

A line-oriented JSON protocol over a Unix stream socket. One request object per line, one
response object per line, no framing beyond the newline. The parser is deliberately
tolerant (it reads the fields it needs and ignores the rest) so that an older UI and a
newer kernel can still talk. Protocol versioning and the shared JSON helpers live in
`we-protocol`; `hello` lets a client discover the protocol version and capabilities of
the running kernel without breaking older kernels (they answer unknown-command error).
Event envelopes (`{"protocol":1,"event":"…","seq":N,"data":…}`) are defined there for the
future subscribe/push event stream.

Requests:

| Request | Meaning |
|---|---|
| `{"cmd":"hello"}` | protocol handshake: replies `ok`, `service`, `protocol` (currently 1), `version`, `capabilities`; advertised by both the supervisor and workers |
| `{"cmd":"library","roots":["/a","/b"]}` | runtime library roots: supervisor persists them to `library_dirs` and broadcasts them to every worker (replayed to new workers before `apply`) |
| `{"cmd":"props","scene":"<id>"}` | read one scene's kernel-owned property snapshot: replies `ok`, `scene`, `props` |
| `{"cmd":"subscribe","events":["status"]}` | event stream (supervisor only): replies `ok/protocol/events/interval_ms`, then pushes `{"protocol":1,"event":"status","seq":N,"data":{…status…}}` lines about once per second until the client closes |
| `{"cmd":"status"}` | report what is playing, frame counts, cpu, rss |
| `{"cmd":"apply","kind":"scene\|video\|image","path":"<dir, file or wallpaper id>","outputs":["DP-1"]}` | load and play; `output`/`outputs` omitted or `"all"` = all screens (copy/default), a name/list = only those screens |
| `{"cmd":"pause"}` / `{"cmd":"resume"}` | user pause, independent of occlusion |
| `{"cmd":"quit"}` | tear down surfaces and exit |
| `{"cmd":"set","fps":60}` | global frame rate |
| `{"cmd":"set","sleep":"fullscreen\|maximized\|never"}` | sleep policy |
| `{"cmd":"set","scale":"physical\|logical"}` | render size policy |
| `{"cmd":"set","effects":"on\|off"}` | effect chain |
| `{"cmd":"set","fit":"cover\|stretch\|center\|contain"}` | canvas fit |
| `{"cmd":"set","color":"b,c,s,h,t,g"}` | picture colour adjust |
| `{"cmd":"set","time_scale":1.5,"volume":60}` | playback speed / audio volume |
| `{"cmd":"set-prop","props":{"<name>":"<value>"},"clear":false}` | scene user properties |
| `{"cmd":"unassign","output":"DP-1"}` | drop a per-screen override and return to the default wallpaper |
| `{"cmd":"mouse","x":0.5,"y":0.5}` | normalized pointer position |
| `{"cmd":"audio","on":true,"source":"monitor","sink":"default","bands":[16 floats]}` | spectrum control |
| `{"cmd":"dump","prefix":"…","count":N,"source":"scene"}` | write raw frames (diagnostics) |

A status reply looks like:

```json
{"ok":true,"kind":"scene","path":"…","playing":true,"suppressed":false,
 "user_paused":false,"frames":1234,"fps":60,"decode_w":2560,"decode_h":1440,
 "outputs":1,"cpu_s":1.17,"rss_mb":39.0}
```

`suppressed` means "the renderer is stopped because the output is covered", `user_paused`
means "the user asked for a pause". They are separate so the UI can show the right thing
and so resuming after a fullscreen window closes never overrides a user pause.

For push updates the supervisor implements `subscribe`: after a one-line acknowledgment it
emits versioned event envelopes (`event_line` / `parse_event_header` / `event_data` in
`we-protocol`) on a dedicated writer thread per subscriber, so a slow client can never
block the main loop. The Hub subscribes to `status` events and feeds them through the same
`NativeStatus` path as the 3-second polling fallback; older kernels that reject
`subscribe` keep working via polling.

With the multi-screen supervisor, the top-level status fields summarize the primary /
playing screen for backward compatibility, while `screens` lists every connected output
(`name`, `assignment`: `"default"` or `"explicit"`, `kind`, `path`, `playing`,
`suppressed`, `frames`, `fps`, `eff_fps`). `set`, `set-prop`, `mouse`, `apply` and
`unassign` accept an optional `output` / `outputs` target; omitted means all screens.

`scripts/we-ctl` is a thin client for exactly this protocol, useful for scripting and for
verifying a build without the GUI:

```sh
we-ctl status
we-ctl apply-scene ~/Pictures/Wallpapers/<id>   # a bare <id> works too: same library-root lookup
we-ctl apply-scene <id> --output HDMI-A-1       # only this screen (--outputs A,B for several)
we-ctl unassign --output HDMI-A-1               # follow the default wallpaper again
we-ctl set-prop MyColor="1 0 0" --outputs HDMI-A-1,DP-1
we-ctl set fps=30
```

---

## 3. Renderer: from scene.json to draw calls

### 3.1 Parsing

`we-scene` is dependency-light and free of GL. Three layers:

* **`pkg`** — the PKGV container. The magic is not at offset 0 (there is a 4-byte length
  prefix), and each entry's `offset` is relative to the *end of the header*, not to the
  file. Both are easy to get wrong and both fail loudly if you do.
* **`tex`** — TEX containers: versioned header, image entries, embedded payloads (raw,
  DXT/BC, PNG/JPEG/MP4), plus the sampling flags the renderer needs: `clampUVs` selects
  `CLAMP_TO_EDGE` vs `REPEAT`, and `noInterpolation` selects `NEAREST` vs `LINEAR`.
* **`scene`** — the `scene.json` object graph: camera, general (clear colour,
  orthogonal projection, bloom/hdr flags), objects (image / particle / text / puppet /
  sound), and the effect list attached to each object.

### 3.2 Scene compilation

The renderer turns the object graph into a flat list of **passes**:

```rust
struct Pass {
    target: Option<usize>,      // None = screen, Some(i) = render target i
    layer:  DrawLayer,          // shader + geometry + texture bindings
    units:  Vec<(u32, Src)>,    // texture units: source = texture | RT
    blend:  Blend,              // WE blend mode
    mvp:    [f32; 16],
}
```

Each object contributes its texture quad (or its MDLV mesh), then one pass per effect in
its chain. Effects that write to an intermediate RT get an RT allocation; the RT table is
reference-counted and buffers are aliased when their lifetimes do not overlap, which is
what keeps a 40-pass scene inside a sane VRAM budget.

Render target names (`_rt_<something>`) matter: a layer can reference another layer's
output by name (a "linked layer"), so compilation builds a dependency graph first and
orders passes accordingly.

### 3.3 Per-frame work

```
draw_frame():
  advance clocks (scene time, animation phases, particle simulation, audio bands)
  for each pass in order:
      bind target FBO (or the screen FBO)
      bind shader, upload uniforms (frame scalars, object matrices, effect combos)
      bind textures / RT attachments
      draw
  resolve to the output surface (GL blit, or hand the dmabuf to Wayland)
```

Frame cost is dominated by full-screen effect passes: a scene with a 12-effect chain is
12 full-screen draws per layer that owns the chain. `WE_PROFILE_PASSES` reports per-pass
GPU time so this is measurable rather than guessed; scissoring and RT downscaling are
available but off by default because they change pixels.

### 3.4 Subsystems inside the renderer

| Module | Responsibility |
|---|---|
| `gl_ctx` | EGL/GLES context, FBOs, textures, program cache, draw calls, dmabuf import/export |
| `shader` | GLSL assembly for WE-style effects (combos → `#define`s), uniform plumbing |
| `fuse` | Merges consecutive compatible effect passes into one draw |
| `mdl` | MDLV mesh parsing and MDLSv2 skeletal animation (bone matrices per frame) |
| `text` | Text layout inside the scene's layout box, glyph rasterisation, tinting |
| `propscript` | Runs the author's embedded JavaScript property scripts in `boa` |
| `particles` | Particle systems: emitters, forces, sprite sheets, collision modes |
| `parallax` | Parallax layer offsets from pointer position |
| `audio` | Spectrum smoothing / feeding `g_AudioSpectrum*` style uniforms |
| `video` / `videotex` | Video-backed layers: VAAPI zero-copy screen import and `.tex`-embedded MP4 textures (VAAPI decode with software fallback, uploaded frame by frame) |
| `passtime` / `profcls` | Pass-level GPU timers and classification for profiling |
| `trace` | Opt-in tracing hooks (env-gated, zero cost when off) |

### 3.5 Determinism

The offline CLI pins the wall clock (`2025-01-01T00:00:00Z + t`), steps animation at a
fixed `1/30 s`, and can freeze time entirely (`--t`). Same scene + same flags ⇒ same
pixels, which is what makes "did my change alter the output?" a byte comparison instead of
an opinion. `--mouse` feeds the same pointer path the kernel uses, so mouse-driven effects
can be verified offline too.

---

## 4. Kernel internals

### 4.1 Surfaces

One `zwlr_layer_shell_v1` surface per output, `Layer::Background`, anchored to all four
edges, exclusive zone 0. With fractional scaling the surface is configured at the
output's physical pixel size and `wp_viewport.set_destination` is set to the logical
size, so the compositor does not scale our buffer — we render at native resolution.

Multi-screen is implemented by a supervisor process (`we-native --serve <socket>`)
that spawns one single-output worker per connected output
(`we-native --serve <private-socket> --surface-output <connector>`). Each worker owns
one `zwlr_layer_shell_v1` surface and its own renderer/video decoder, frame pacing,
occlusion sleep and pointer handling, so scene, video and image wallpapers all render
independently per output. The supervisor discovers outputs (`status.output_list` /
`--list-outputs`), handles hot-plug, persists `screen_assignments.json`
(`default` + per-screen overrides; old `last-applied` migrates to `default`) and proxies
the control plane with optional `output` / `outputs` targeting. Workers die with the
supervisor (`PR_SET_PDEATHSIG`); wallpaper audio (scene soundtracks and video audio
tracks) is single-route: the primary worker by default, or an output selected via
`sound_owner` (supervisor toggles worker `output_audio`). Video audio is decoded from the
video's first audio stream with ffmpeg and piped through `pw-cat`, looped with the video
and rate-matched to the video's effective frame pacing; pause/occlusion freezes it with
the video, and enabling sound/ownership later restarts it aligned to the video clock.
Audio spectrum capture is also centralized in the supervisor: it owns the single
`parec`/analyzer stream (or, in `own` mode, polls the audio-owner worker's analysis) and
broadcasts the 16-band average plus left/right channels to every worker via the internal
`audio_feed` command; workers run with `WE_AUDIO_REMOTE=1` so they never spawn their own
capture. Sink selection and top-level `status.audio` report the supervisor's state.

Surfaces are created lazily: before the first `apply` the kernel holds no background
surface at all, so it cannot fight another wallpaper daemon for the layer.

### 4.2 Input

Pointer position reaches the renderer two ways:

1. `wl_pointer` on our surface — works when the pointer is literally over the wallpaper
   (i.e. over the desktop, not over a window).
2. `ext_image_copy_capture`'s cursor session — gives the global pointer position without
   capturing frames, so it works while the pointer is over any window.

The control plane offers a third source (`{"cmd":"mouse"}`) for scripting, which also
overrides the other two for a short window so a script's synthetic position is not
immediately overwritten.

### 4.3 Sleep and occlusion

The kernel tracks whether a fullscreen (or, optionally, maximized) toplevel covers each
output, choosing one compositor protocol at startup (in priority order):

* **COSMIC** — `ext_foreign_toplevel_list_v1` for identity plus
  `zcosmic_toplevel_info_v1` for `state` and `geometry`.
* **wlroots** (sway, Hyprland, Wayfire, …) — `zwlr_foreign_toplevel_manager_v1`
  v1–3. Each handle's `state` array (maximized/minimized/activated/fullscreen) and
  `output_enter`/`output_leave` set are collected until `done`; multi-output workers
  ignore windows that are not on their output.
* **KDE Plasma** (KWin) — `org_kde_plasma_window_management` bound at v17–18
  (`get_window_by_uuid` + `state_changed` bitfield + `geometry` in absolute logical
  coordinates; `unmapped` closes). `window_with_uuid` enumerates existing windows on
  bind, and `get_stacking_order` / `stacking_order_changed_2` act as a UUID-deduplicated
  fallback. KWin 6.8+ allows this interface to non-sandboxed clients; KWin ≤ 6.7 only
  announces it to executables matching a `.desktop` `Exec` that lists
  `X-KDE-Wayland-Interfaces=org_kde_plasma_window_management`. The Debian package ships
  hidden `wallpaper-hub-kernel.desktop` (`Exec=/usr/bin/we-native`) for that case; for
  custom/source builds `we-native` detects a KDE session at startup and, when the
  packaged entry does not already match its canonical executable path, writes a
  user-level `$XDG_DATA_HOME/applications/wallpaper-hub-kernel.desktop` pointing at
  itself and refreshes KService (`kbuildsycoca6`/`kbuildsycoca5`) before connecting to
  Wayland. No user configuration is required.
  Multi-output workers match the window's absolute geometry against each output's
  `zxdg_output_v1` logical rectangle (falling back to `wl_output.geometry` + mode/scale).

When covered:

* the render loop stops scheduling frames,
* the ffmpeg child for video wallpapers gets `SIGSTOP` (so decoding truly stops, not just
  presentation),
* the control socket keeps answering — `status` must stay responsive even while sleeping.

On reveal, `SIGCONT` + one frame, and the scene clock resumes from where it was.

### 4.4 Failure handling

A wallpaper engine sits in the compositor's path; if it wedges, the desktop wedges. Three
guards exist for that, all in `we-native`:

| Guard | Protects against |
|---|---|
| `watchdog` | main loop stalls (a single lap taking far longer than a frame). Distinguishes a transient hiccup from a deadlock: transient stalls are tolerated up to a bound, repeated ones exit with a specific code so systemd restarts us. |
| `commit_guard` | a frame submit that never returns (driver/compositor not consuming buffers). Bounded pending commits + a deadline, then the surface is recreated rather than blocking forever. |
| `display_guard` | the Wayland connection or the EGL display dying (`EPIPE`, `EGL_CONTEXT_LOST`, would-block storms). Installs a panic hook, keeps the failure attributable, and exits in a way that the service manager can act on. |

`slowloop` is the attribution layer: it records which phase the loop was in, so a stall
report says "we were inside `eglSwapBuffers`" instead of "something took 8 seconds".

Fault injection flags (`--debug-stall-ms`, `--debug-stall-count`,
`--debug-kill-wayland-ms`, `--debug-drop-surface-ms`) exist so these paths can be
exercised on purpose. They are inert unless passed.

### 4.5 Kernel-owned runtime state

The kernel is the owner of runtime playback state; the UI is a client and no longer writes
kernel state files directly. State crosses the boundary only through control-plane APIs:

* **Last applied**: `screen_assignments.json` in the supervisor (migrated from the legacy
  `last-applied` record) remembers the default wallpaper and per-output bindings so a
  restarted service does not leave the desktop empty. Paths go through the same id fallback
  as `apply` (4.6), so a wallpaper moved to another library root is found again.
* **Library roots**: the UI sends effective roots with `{"cmd":"library","roots":[...]}`.
  The supervisor persists them to `library_dirs` and broadcasts them to workers; workers
  keep them in memory for id lookup and replay the latest command when spawning a new
  worker. Environment variables and the file itself remain supported as fallbacks/overrides.
* **Per-scene property overrides**: `set-prop` updates the renderer table and the kernel
  records the resulting full table for the current scene id in
  `kernel_scene_props.json` (advisory `flock` + temp-file/rename so multiple output workers
  cannot corrupt it). On kernel start and after each successful scene `apply`, the kernel
  restores that scene's snapshot before building the renderer. The legacy UI file
  `prop_overrides.json` is read only once to migrate when the kernel file does not exist.
* **Frame rate** is not restored from any kernel archive: it is applied only through the
  control-plane `set` command (the supervisor persists screen state separately). The legacy
  `scene_fps.json` is no longer read by the kernel; the UI re-sends per-scene fps on connect.
* **State queries and events**: `props` exposes the kernel snapshot for a scene without
  touching the live renderer table, and `subscribe` streams `status` event envelopes at
  about 1 Hz (with polling as the compatibility fallback). `hello` advertises the
  `scene-props` and `events` capabilities.

`WE_RESTORE_APP_STATE=0` still disables property-snapshot restoration at startup / apply.

### 4.6 Library roots (where the wallpapers come from)

Both the UI and the kernel resolve wallpapers through the same list of **library roots**,
implemented once in `we-core::library` and re-exported by both crates (so the rules can
never drift even though the kernel does not depend on cosmic-config):

| Source | Default |
|---|---|
| local library roots | `~/Pictures/Wallpapers` (`${XDG_PICTURES_DIR:-$HOME/Pictures}/Wallpapers`); an existing `~/Templates` is kept as a legacy secondary root |
| Steam workshop content (**optional**) | `~/.local/share/Steam/steamapps/workshop/content/431960`, plus `.steam/steam` and the Flatpak path, plus every `"path"` in `libraryfolders.vdf` — only those that exist |

A root contains one directory per wallpaper (`<root>/<id>/` with `project.json` +
`scene.pkg`, or `<root>/<any name>/` — the display name comes from `project.json`). A root
that is itself a project also counts as one wallpaper. Roots are resolved as:
`WPHUB_LIBRARY_DIRS` (env, colon-separated) → the legacy `WE_WORKSHOP_DIR` → the UI's
`library_dirs` config list → `$XDG_DATA_HOME/wallpaper-hub/library_dirs` → the default roots.
The UI computes the effective list (user roots *and* optional Steam roots) and sends it via
the `library` control command; the kernel supervisor persists `library_dirs`, keeps the list
as runtime roots, and broadcasts it to workers (replayed before `apply` on new workers), so
changing roots never needs a kernel restart. The kernel does not write that file from
workers; only the supervisor updates it on the API call.

The `library_dirs` file from older versions usually starts with `~/Templates`; on first
read the new default is prepended and the old root kept as a secondary entry, so upgrading
does not make existing wallpapers disappear. Downloads always target the first user root.

`apply` therefore accepts three things: an absolute directory, a file, or a bare
**wallpaper id** (= directory name). If the path does not exist the kernel retries by id
across the roots — which is what keeps a wallpaper working after it is moved out of the
Steam tree. The same fallback is applied to `~/.cache/wallpaper-hub/last-applied`.

---

## 5. Data on disk

| Path | Owner | Contents |
|---|---|---|
| `$XDG_CONFIG_HOME/cosmic/io.github.sunrise_valley.wallpaper_hub/v1/` | UI | settings, per-scene fps table, per-wallpaper colour |
| `$XDG_CACHE_HOME/wallpaper-hub/` (default `~/.cache/wallpaper-hub/`) | UI | workshop metadata cache, promo image cache, thumbnails |
| `$XDG_CACHE_HOME/wallpaper-hub/last-applied` | kernel | legacy single-screen "restore this after restart" record (migrated to `screen_assignments.json`'s `default`) |
| `$XDG_DATA_HOME/wallpaper-hub/screen_assignments.json` | supervisor | default wallpaper + per-output overrides (`screens` map keyed by connector name) |
| `$XDG_DATA_HOME/wallpaper-hub/library_dirs` (default `~/.local/share/wallpaper-hub/library_dirs`) | supervisor (via `library` API) | effective library roots persisted by the kernel, one per line |
| `$XDG_DATA_HOME/wallpaper-hub/kernel_scene_props.json` | kernel | kernel-owned per-scene property override snapshot (atomic writes + `flock`) |
| `$XDG_DATA_HOME/wallpaper-hub/prop_overrides.json` | UI (legacy) | old UI property archive; migrated once into `kernel_scene_props.json` when that file is missing |
| `$XDG_DATA_HOME/wallpaper-hub/scene_fps.json` | UI (legacy) | obsolete per-scene fps archive; no longer read by the kernel |
| `$XDG_RUNTIME_DIR/wallpaper-hub/kernel.sock` | kernel | control socket (legacy clients also recognize `$XDG_RUNTIME_DIR/we-native.sock`) |

On upgrade, known files from the old hardcoded `~/.local/share/wallpaper-hub` directory
(and the old cosmic config ID) are copied into the XDG locations when `XDG_DATA_HOME` /
the new app ID are in use; existing files are never overwritten.

Nothing is written into a Steam library, and no Steam account data is touched. Library
directories are opened read-only.

---

## 6. Threading

* **UI**: one iced event loop; all socket I/O happens on a background task, results arrive
  as messages.
* **Kernel**: one calloop loop owns the Wayland connection, the surfaces and the GL
  context. The control socket lives on its own thread and posts commands into the loop
  through an eventfd, so a slow client can never stall a frame.
* **Renderer**: called from the kernel loop thread (single-threaded GL). No GL object is
  touched from any other thread.
* **ffmpeg**: a child process per video wallpaper, `SIGSTOP`/`SIGCONT` managed by the
  kernel.

---

## 7. Where the format knowledge comes from

`scene.pkg` and `scene.json` are undocumented. The parsers here were written from the
data files and independently verified behaviour. No upstream implementation code is
vendored in this repository.

Where a behaviour could not be established, the code says so and puts the assumption
behind a named constant or an env switch, so it can be A/B tested against a reference
frame instead of quietly becoming "the way it works".
