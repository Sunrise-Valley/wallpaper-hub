#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-MIT-NC
"""Legacy procedural fallback texture generator.

The shipped particle sprites, gradients and util noise/perlin are reference-guided
reconstructions produced by `scripts/rebuild_reference_assets.py`. This script is
kept as the deterministic procedural fallback generator; by default it exits
without overwriting the shipped PNGs. Set WPHUB_LEGACY_PROCEDURAL_ASSETS=1 to
force regeneration of the procedural variants. Requires Python 3, numpy, Pillow.
"""
from pathlib import Path
import os, sys, json as _json

if os.environ.get("WPHUB_LEGACY_PROCEDURAL_ASSETS") != "1":
    print("Shipped assets are reference-guided; run scripts/rebuild_reference_assets.py "
          "(or set WPHUB_LEGACY_PROCEDURAL_ASSETS=1 to run the legacy generator).")
    sys.exit(0)

import numpy as np
from PIL import Image, PngImagePlugin


ROOT = str(Path(__file__).resolve().parents[1] / "crates/we-scene-render/assets-fallback/materials")
os.makedirs(ROOT + "/util", exist_ok=True)
os.makedirs(ROOT + "/gradient", exist_ok=True)
os.makedirs(ROOT + "/particle", exist_ok=True)
rng = np.random.default_rng(20261222)

def save(rel, arr, mode=None):
    p = os.path.join(ROOT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    a = np.clip(np.asarray(arr), 0, 255).astype(np.uint8)
    im = Image.fromarray(a, mode) if mode else Image.fromarray(a)
    info = PngImagePlugin.PngInfo()
    info.add_text("Software", "Wallpaper Hub clean-room fallback asset generator")
    info.add_text("License", "MIT-NC")
    im.save(p, pnginfo=info)
    print(rel, im.mode, im.size, "mean", a.reshape(-1, a.shape[-1] if a.ndim == 3 else 1).mean(axis=0).round(1))

# Constant utility textures (32x32 RGB, matching the conventional shape).
for name, rgb in [("util/white.png", (255, 255, 255)),
                  ("util/black.png", (0, 0, 0)),
                  ("util/noflow.png", (127, 127, 0))]:
    save(name, np.full((32, 32, 3), rgb, dtype=np.uint8), "RGB")

# Independent uniform RGBA noise, 256x256.
save("util/noise.png", rng.integers(0, 256, (256, 256, 4), dtype=np.uint8), "RGBA")

# Tileable smooth multi-octave noise helpers (original implementation).
def periodic_noise(n, period, seed):
    r = np.random.default_rng(seed)
    g = r.random((period, period))
    x = np.arange(n) * period / n
    xi = np.floor(x).astype(int)
    xf = x - xi
    # quintic smoothstep
    u = xf * xf * xf * (xf * (xf * 6 - 15) + 10)
    x0 = xi % period
    x1 = (xi + 1) % period
    a = g[x0[:, None], x0[None, :]]
    b = g[x0[:, None], x1[None, :]]
    c = g[x1[:, None], x0[None, :]]
    d = g[x1[:, None], x1[None, :]]
    uy = u[:, None]
    ux = u[None, :]
    return (a * (1 - ux) + b * ux) * (1 - uy) + (c * (1 - ux) + d * ux) * uy

def fbm(n, base=4, octaves=5, seed=1, gain=0.5):
    out = np.zeros((n, n))
    amp = 1.0
    total = 0.0
    for o in range(octaves):
        p = min(base * (2 ** o), n)
        out += amp * periodic_noise(n, p, seed + o * 101)
        total += amp
        amp *= gain
    return out / total

def remap(ch, mean, std):
    ch = ch - ch.mean()
    ch = ch / max(ch.std(), 1e-6) * std + mean
    return ch

# Soft cloud/fbm mask, tileable, grayscale 256x256.
cl = fbm(256, base=3, octaves=6, seed=11, gain=0.55)
cl = remap(cl, 126.0, 52.7)
save("util/clouds_256.png", np.repeat(cl[:, :, None], 3, axis=2), "RGB")

# Tileable multi-channel smooth colour noise, 256x256 RGBA.
per = np.zeros((256, 256, 4))
targets = [(94.8, 21.5), (108.4, 26.2), (145.2, 23.6), (112.0, 32.0)]
for i, (m, s) in enumerate(targets):
    base = fbm(256, base=4, octaves=5, seed=31 + i * 1009, gain=0.52)
    per[:, :, i] = remap(base, m, s)
save("util/perlin_256.png", per, "RGBA")

# 1D gradients stored as 64x2 RGBA.
x = np.linspace(0.0, 1.0, 64)
def gradient(stops, alpha=255):
    out = np.zeros((2, 64, 4), dtype=float)
    pos = np.array([s[0] for s in stops])
    cols = np.array([s[1] for s in stops], dtype=float)
    for c in range(3):
        out[:, :, c] = np.interp(x, pos, cols[:, c])
    out[:, :, 3] = alpha
    return out

# Pastel cyan -> violet -> rose -> peach -> mint, with a gentle bright/dark row pair.
irid_cols = gradient([
    (0.00, (250, 170, 145)),
    (0.10, (246, 176, 150)),
    (0.20, (210, 187, 175)),
    (0.30, (165, 195, 205)),
    (0.40, (120, 186, 232)),
    (0.50, (95, 172, 252)),
    (0.62, (78, 168, 252)),
    (0.72, (112, 146, 252)),
    (0.82, (158, 128, 252)),
    (0.90, (150, 135, 250)),
    (0.95, (112, 150, 250)),
    (1.00, (100, 176, 250)),
])
irid = irid_cols.copy()
irid[1, :, :3] = np.clip(irid[0, :, :3] * 0.92, 0, 255)
save("gradient/gradient_iridescent.png", irid, "RGBA")

# Dark metallic fluid gradient with narrow cool highlights.
ferro_cols = gradient([
    (0.00, (10, 14, 22)),
    (0.18, (30, 42, 66)),
    (0.31, (128, 166, 214)),
    (0.39, (24, 32, 48)),
    (0.62, (52, 58, 92)),
    (0.74, (220, 224, 240)),
    (0.80, (42, 46, 70)),
    (1.00, (8, 10, 16)),
])
save("gradient/gradient_ferro_fluid.png", ferro_cols, "RGBA")

# Soft radial white halo sprite, 128x128, premultiplied-friendly RGBA.
yy, xx = np.mgrid[-1:1:128j, -1:1:128j]
d = np.sqrt(xx * xx + yy * yy)
alpha = np.clip(1.0 - d, 0.0, 1.0) ** 0.42
# slight central boost for a soft core
alpha = np.clip(alpha * (0.82 + 0.18 * np.clip(1.0 - d * 2.0, 0.0, 1.0)), 0.0, 1.0)
halo = np.zeros((128, 128, 4))
halo[:, :, :3] = 255.0
halo[:, :, 3] = alpha * 255.0
save("particle/halo_6.png", halo, "RGBA")

# ── Particle sprite textures (clean-room procedural originals) ──────────────

def save_meta(rel, **meta):
    p = os.path.join(ROOT, rel + ".tex-json")
    d = {"format": "rgba8888"}
    d.update(meta)
    with open(p, "w") as f:
        _json.dump(d, f, indent=1)
        f.write("\n")

def radial_alpha(n, power=0.5, cx=0.5, cy=0.5, rx=0.5, ry=None):
    if ry is None: ry = rx
    yy, xx = np.mgrid[0:n, 0:n].astype(float)
    u = (xx + 0.5) / n; v = (yy + 0.5) / n
    d = np.sqrt(((u - cx) / max(rx, 1e-6)) ** 2 + ((v - cy) / max(ry, 1e-6)) ** 2)
    return np.clip(1.0 - d, 0.0, 1.0) ** power

def white_alpha(alpha):
    n = alpha.shape[0]; m = alpha.shape[1]
    out = np.zeros((n, m, 4), dtype=float)
    out[..., :3] = 255.0
    out[..., 3] = np.clip(alpha, 0, 1) * 255.0
    return out

def sphere_normal_alpha(alpha, height_fn=None):
    # normal map in RGBA: x,y in normal-mapped 0..1, b unused, a mask
    n = alpha.shape[0]; m = alpha.shape[1]
    yy, xx = np.mgrid[0:n, 0:m].astype(float)
    u = (xx + 0.5) / n - 0.5; v = (yy + 0.5) / m - 0.5
    out = np.zeros((n, m, 4), dtype=float)
    if height_fn is not None:
        nx, ny = height_fn(u, v)
    else:
        nx, ny = u * 2.0, v * 2.0
    ln = np.sqrt(nx * nx + ny * ny + 1.0)
    out[..., 0] = np.clip((nx / ln) * 0.5 + 0.5, 0, 1) * 255.0
    out[..., 1] = np.clip((ny / ln) * 0.5 + 0.5, 0, 1) * 255.0
    out[..., 2] = 0.5 * 255.0
    out[..., 3] = np.clip(alpha, 0, 1) * 255.0
    return out

# Soft halo family.
halo_specs = [
    ("particle/halo.png", 64, 0.62, 0.38, 1.00),
    ("particle/halo_2.png", 64, 0.75, 0.22, 0.85),
    ("particle/halo_3.png", 64, 1.20, 0.20, 0.70),
    ("particle/halo_4.png", 128, 0.85, 0.18, 0.55),
    ("particle/halo_6.png", 128, 0.42, 1.15, 0.92),
]

def calibrate_mean(a, target, hi0=1024.0):
    a = np.clip(np.asarray(a, dtype=float), 0, None)
    if a.max() <= 0:
        return a
    lo, hi = 0.0, hi0
    for _ in range(48):
        mid = (lo + hi) * 0.5
        if np.clip(a * mid, 0, 1).mean() < target:
            lo = mid
        else:
            hi = mid
    return np.clip(a * (lo + hi) * 0.5, 0, 1)

def white_alpha_cal(alpha, target, cap=1.0):
    return white_alpha(np.clip(calibrate_mean(alpha, target, hi0=cap * 1024.0) * cap, 0, 1))

def grid4(a, rgb, target_alpha=None, cap=1.0):
    alpha = a if target_alpha is None else np.clip(calibrate_mean(a, target_alpha, hi0=cap * 1024.0) * cap, 0, 1)
    out = np.zeros((a.shape[0], a.shape[1], 4), dtype=float)
    out[..., 0], out[..., 1], out[..., 2] = rgb
    out[..., 3] = alpha * 255.0
    return out

def radial_r(sz):
    yy, xx = np.mgrid[0:sz, 0:sz].astype(float)
    u = (xx + 0.5) / sz - 0.5; v = (yy + 0.5) / sz - 0.5
    return np.sqrt(u*u + v*v) * 2.0

# Soft halo family: broad profiles matching the visual role of each halo.
halo_defs = [
    ("particle/halo.png", 64, 0.152, 0.92, lambda r: 0.92 * np.exp(-(r / 0.45) ** 2)),
    ("particle/halo_2.png", 64, 0.076, 1.00, lambda r: 0.62 * np.exp(-(r / 0.13) ** 2) + 0.38 * np.exp(-(r / 0.50) ** 2)),
    ("particle/halo_3.png", 64, 0.0705, 1.00, lambda r: 0.85 * np.exp(-(r / 0.16) ** 2) + 0.16 * np.exp(-((r - 0.68) / 0.16) ** 2)),
    ("particle/halo_4.png", 128, 0.040, 0.90, lambda r: 0.72 * np.exp(-(r / 0.08) ** 2) + 0.26 * np.exp(-(r / 0.42) ** 1.3)),
    ("particle/halo_6.png", 128, 0.4635, 1.00, lambda r: np.clip((0.98 - r) / 0.46, 0, 1) ** 1.0),
]
for rel, sz, targ, mx, fn in halo_defs:
    r = radial_r(sz)
    a = calibrate_mean(fn(r), targ / mx, hi0=1024.0) * mx
    a = np.clip(a, 0, 1)
    save(rel, white_alpha(a), "RGBA")
    save_meta(rel.replace('.png', ''), clampuvs=True, nomip=True)

# Small chromatic dot (white core, subtle spectral fringe).
def make_chromaticdot():
    sz = 64; r = radial_r(sz)
    yy, xx = np.mgrid[0:sz, 0:sz].astype(float)
    u = (xx + 0.5) / sz - 0.5; v = (yy + 0.5) / sz - 0.5
    ang = np.arctan2(v, u)
    core = np.exp(-(r / 0.10) ** 2)
    halo = np.exp(-(r / 0.42) ** 2) * 0.30
    a = calibrate_mean(core + halo, 0.32, hi0=1024.0)
    out = np.zeros((sz, sz, 4), dtype=float)
    out[..., 0] = np.clip(190 + 65 * np.cos(ang - 0.6), 0, 255)
    out[..., 1] = np.clip(200 + 55 * np.cos(ang + 2.0), 0, 255)
    out[..., 2] = np.clip(215 + 40 * np.cos(ang + 4.3), 0, 255)
    out[..., 3] = a * 255.0
    inner = np.exp(-(r / 0.10) ** 2)[..., None]
    out[..., :3] = out[..., :3] * (1 - inner) + 255.0 * inner
    return out
save("particle/chromaticdot.png", make_chromaticdot(), "RGBA")
save_meta("particle/chromaticdot", clampuvs=True)

# Light shafts / beams: white RGB, vertical soft strands, calibrated alpha.
def make_shaft(w, h, cols, seed, target, max_cap=0.85, beam=True):
    yy, xx = np.mgrid[0:h, 0:w].astype(float)
    u = (xx + 0.5) / w; v = (yy + 0.5) / h
    rng = np.random.default_rng(seed)
    acc = np.zeros((h, w))
    for i in range(cols):
        # bias strands toward the middle/right like a typical light-shaft mask
        cx = np.clip(rng.normal(0.56, 0.20), 0.14, 0.88)
        width = rng.uniform(0.015, 0.055)
        wgt = rng.uniform(0.30, 1.0)
        drift = rng.uniform(-0.30, 0.30) * (v - 0.5) * 2.0
        prof = np.exp(-((u - (cx + drift)) / width) ** 2)
        along = (0.55 + 0.45 * np.sin(np.pi * v * rng.uniform(0.7, 1.4) + i))
        acc += wgt * prof * along
    acc /= max(acc.max(), 1e-6)
    if beam:
        # energy concentrated in the upper third, fading out toward the bottom
        v_env = np.exp(-((v - 0.23) / 0.25) ** 2)
        v_env *= np.clip(v / 0.035, 0.0, 1.0)
        u_env = np.clip((u - 0.06) / 0.14, 0, 1) * np.clip((0.94 - u) / 0.12, 0, 1)
        acc *= v_env * u_env
    else:
        edge = np.clip(np.minimum(u, 1 - u) / 0.05, 0, 1) * np.clip(np.minimum(v, 1 - v) / 0.035, 0, 1)
        acc *= edge
    a = np.clip(calibrate_mean(acc, target / max_cap, hi0=1024.0) * max_cap, 0, 1)
    return white_alpha(a)

save("particle/light/light_shafts_6.png", make_shaft(128, 512, 8, 61, 0.084, 0.76, beam=True), "RGBA")
save_meta("particle/light/light_shafts_6", clampuvs=True)
save("particle/light/light_shafts_0.png", make_shaft(256, 512, 10, 60, 0.107, 0.89, beam=True), "RGBA")
save_meta("particle/light/light_shafts_0", clampuvs=True)
save("particle/beam/beam_1.png", make_shaft(32, 128, 1, 62, 0.249, 0.96, beam=False), "RGBA")
save_meta("particle/beam/beam_1", clampuvs=True)

def make_flare():
    sz = 256; r = radial_r(sz)
    yy, xx = np.mgrid[0:sz, 0:sz].astype(float)
    u = (xx + 0.5) / sz - 0.5; v = (yy + 0.5) / sz - 0.5
    a = np.exp(-(r / 0.035) ** 2) * 0.85
    for (sx, sy, amp) in [(1.0, 0.012, 0.55), (0.012, 1.0, 0.40), (0.25, 0.70, 0.18)]:
        d = np.sqrt((u / sx) ** 2 + (v / sy) ** 2)
        a += amp * np.clip(1.0 - d / 0.42, 0, 1) ** 4.0
    a = np.clip(calibrate_mean(a, 0.009, hi0=1024.0), 0, 1)
    return white_alpha(a)
save("particle/light/flare_1.png", make_flare(), "RGBA")
save_meta("particle/light/flare_1", clampuvs=True)

# Circular halo sheet for shape particles (subtle outer ring).
def make_circle_halo():
    sz = 512; r = radial_r(sz)
    a = np.exp(-((r - 0.72) / 0.16) ** 2) * 0.75 + np.clip(1 - r, 0, 1) * 0.35
    a *= np.clip((0.98 - r) / 0.08, 0, 1)
    a = np.clip(calibrate_mean(a, 0.014 / 0.15, hi0=1024.0) * 0.15, 0, 1)
    return white_alpha(a)
save("particle/shape/circle_halo.png", make_circle_halo(), "RGBA")
save_meta("particle/shape/circle_halo", clampuvs=True, nonpoweroftwo=True)

# Animated particle spritesheets.
def fbm_tile(n, seeds, base=4, octaves=4):
    acc = np.zeros((n, n))
    for i in range(seeds):
        acc += fbm(n, base=base + 2 * i, octaves=octaves, seed=900 + i * 37 + seeds, gain=0.5)
    return acc / max(seeds, 1)

def grid_sheet(frames, fw, fh, cols, frame_fn):
    rows = (frames + cols - 1) // cols
    sheet = np.zeros((rows * fh, cols * fw, 4), dtype=float)
    for i in range(frames):
        fr = frame_fn(i)
        r, c = divmod(i, cols)
        sheet[r*fh:(r+1)*fh, c*fw:(c+1)*fw] = fr
    return sheet

def puff_field(fw, fh, t, seed, fill=1.0, warm=0.0, rgb=(255, 255, 255), alpha_scale=None):
    yy, xx = np.mgrid[0:fh, 0:fw].astype(float)
    u = (xx + 0.5) / fw - 0.5; v = (yy + 0.5) / fh - 0.5
    r = np.sqrt(u * u + v * v) * 2.0
    nsz = max(fw, fh)
    n = fbm(nsz, base=3, octaves=4, seed=seed + int(round(8 * np.sin(t * 2 * np.pi))) * 13, gain=0.52)[:fh, :fw]
    n = (n - n.min()) / max(n.max() - n.min(), 1e-6)
    radial = np.clip(1.0 - r / max(fill, 1e-3), 0, 1) ** 1.1
    a = radial * np.clip((n - 0.18) * 2.0, 0, 1)
    a *= (0.8 + 0.4 * np.sin(np.pi * t))
    if alpha_scale is not None:
        a = a * alpha_scale
    out = np.zeros((fh, fw, 4), dtype=float)
    out[..., 0], out[..., 1], out[..., 2] = rgb
    out[..., 3] = np.clip(a, 0, 1) * 255.0
    return out

def puff_sheet(frames, fw, fh, cols, seed, target, fill=1.0, rgb=(255, 255, 255), warm=0.0, state=None):
    raw = []
    for i in range(frames):
        t = i / max(frames - 1, 1)
        raw.append(puff_field(fw, fh, t, seed, fill=fill, rgb=rgb, warm=warm))
    # calibrate alpha over combined sheet
    alphas = np.stack([f[..., 3] / 255.0 for f in raw], axis=0)
    mean_scale = target / max(alphas.mean(), 1e-6)
    # find a global multiplier by bisection after clipping
    lo, hi = 0.0, max(mean_scale * 4.0, 1.0)
    for _ in range(48):
        mid = (lo + hi) * 0.5
        if np.clip(alphas * mid, 0, 1).mean() < target:
            lo = mid
        else:
            hi = mid
    scale = (lo + hi) * 0.5
    rows = (frames + cols - 1) // cols
    sheet = np.zeros((rows * fh, cols * fw, 4), dtype=float)
    for i, fr in enumerate(raw):
        r, c = divmod(i, cols)
        fr[..., 3] = np.clip(alphas[i] * scale, 0, 1) * 255.0
        if warm > 0:
            core = (fr[..., 3] / 255.0) ** 1.3
            fr[..., 0] = 255
            fr[..., 1] = 255 * (1 - warm * core)
            fr[..., 2] = 255 * (1 - warm * 1.35 * core)
        sheet[r*fh:(r+1)*fh, c*fw:(c+1)*fw] = fr
    return sheet

# Wispy looping fog spritesheet (clean-room procedural 3-D value noise).
# The frames morph smoothly through a closed loop (no random per-frame jumps),
# keeping a soft dark hollow and thin swirling tendrils while matching the
# translucent additive density of the conventional fog sprite.
def _smooth3(x):
    return x * x * (3.0 - 2.0 * x)

class _Lattice3:
    def __init__(self, period, tperiod, seed):
        r = np.random.default_rng(seed)
        self.g = r.random((tperiod, period, period))
        self.p = period; self.tp = tperiod
    def sample(self, x, y, t):
        p = self.p; tp = self.tp
        fx = (x % 1.0) * p; fy = (y % 1.0) * p; ft = (t % 1.0) * tp
        x0 = np.floor(fx).astype(int) % p; y0 = np.floor(fy).astype(int) % p
        t0 = np.floor(ft).astype(int) % tp
        x1 = (x0 + 1) % p; y1 = (y0 + 1) % p; t1 = (t0 + 1) % tp
        ux = _smooth3(fx - np.floor(fx)); uy = _smooth3(fy - np.floor(fy))
        ut = _smooth3(ft - np.floor(ft))
        g = self.g
        c00 = g[t0, y0, x0] * (1 - ux) + g[t0, y0, x1] * ux
        c01 = g[t0, y1, x0] * (1 - ux) + g[t0, y1, x1] * ux
        c10 = g[t1, y0, x0] * (1 - ux) + g[t1, y0, x1] * ux
        c11 = g[t1, y1, x0] * (1 - ux) + g[t1, y1, x1] * ux
        return (c00 * (1 - uy) + c01 * uy) * (1 - ut) + (c10 * (1 - uy) + c11 * uy) * ut

def _fbm3(seed, base_scale, octaves, gain, tperiod=2):
    ns = []; amp = 1.0; tot = 0.0
    for o in range(octaves):
        ns.append((_Lattice3(3 * (2 ** o), tperiod, seed + o * 103), base_scale, amp))
        tot += amp; amp *= gain
    def sample(x, y, t):
        out = np.zeros_like(x)
        for n, s, a in ns:
            out += a * n.sample(x * s, y * s, t)
        return out / tot
    return sample

def _field_stats(fn):
    xs = np.linspace(-0.5, 0.5, 40); yy, xx = np.meshgrid(xs, xs)
    vals = np.concatenate([fn(xx, yy, t).ravel() for t in (0.0, 0.27, 0.55, 0.83)])
    return float(vals.mean()), max(float(vals.std()), 1e-6)

def make_wisp_fog_sheet(frames=64, fw=128, fh=128, cols=8):
    base = _fbm3(941, 0.95, 4, 0.55)
    detail = _fbm3(942, 1.20, 3, 0.52)
    warp1 = _fbm3(943, 0.65, 3, 0.55)
    warp2 = _fbm3(944, 0.65, 3, 0.55)
    low = _fbm3(945, 0.55, 2, 0.50)
    fine = _fbm3(946, 1.80, 3, 0.52)
    fields = [base, detail, warp1, warp2, low, fine]
    sts = [_field_stats(f) for f in fields]
    def z(f, st, x, y, t):
        return (f(x, y, t) - st[0]) / st[1]
    yy, xx = np.mgrid[0:fh, 0:fw].astype(float)
    u0 = (xx + 0.5) / fw - 0.5; v0 = (yy + 0.5) / fh - 0.5
    def raw_frame(t):
        ph = 2 * np.pi * t
        u = u0 - 0.02 * np.sin(ph)
        v = v0 - 0.012 * np.cos(ph + 0.5)
        r = np.sqrt(u * u + v * v) * 2.0
        theta = np.arctan2(v, u)
        rw = r + 0.03 * np.sin(theta * 2.0 + 0.2 * np.sin(ph)) \
               + 0.021 * np.sin(theta * 3.0 - 0.6 * np.sin(ph))
        th = theta + 0.55 * (1.0 - np.clip(r, 0, 1.2)) + 0.03 * np.sin(ph)
        x = 0.5 * rw * np.cos(th); y = 0.5 * rw * np.sin(th)
        w1 = z(warp1, sts[2], x + 0.13, y + 0.57, t)
        w2 = z(warp2, sts[3], x + 0.71, y + 0.19, t)
        wx = x + 0.085 * w1; wy = y + 0.085 * w2
        b = z(base, sts[0], wx, wy, t)
        det = z(detail, sts[1], wx * 1.02 + 0.03 * w1, wy * 1.02 + 0.03 * w2, t)
        lo = z(low, sts[4], x, y, t)
        fn = z(fine, sts[5], wx * 1.1 + 0.07 * w1, wy * 1.1 + 0.07 * w2, t)
        ring = np.exp(-((r - 0.44) / 0.23) ** 2)
        dens = b * 0.40 + det * 0.40 + fn * 0.25 + 1.05 * ring
        a = np.clip((dens + 0.45) / 2.35, 0, 1)
        a = _smooth3(a)
        ridges = (1.0 - np.abs(np.tanh(det))) ** 1.8
        ridges2 = (1.0 - np.abs(np.tanh(fn * 1.2))) ** 1.8
        wisp = ridges * (0.45 + 0.65 * ridges2)
        a = a * (0.20 + 1.20 * wisp)
        outer_edge = 0.78 + 0.10 * lo + 0.04 * np.clip(b, -1, 1)
        outer = 1.0 - _smooth3(np.clip((r - outer_edge + 0.08) / 0.30, 0, 1))
        hole_r = 0.10 + 0.07 * lo + 0.03 * w1
        hole = 0.10 + 0.90 * _smooth3(np.clip((r - hole_r) / 0.26, 0, 1))
        return np.maximum(a, 0.0) * hole * outer
    raw = np.stack([raw_frame(i / frames) for i in range(frames)])
    gmax = max(float(raw.max()), 1e-6)
    alphas = []
    for i in range(frames):
        t = i / frames
        b = np.clip(raw[i] / gmax, 0, 1) ** 1.5
        target = 0.0509 - 0.0093 * np.cos(2 * np.pi * t)
        lo_s, hi_s = 0.0, 4.0 / max(float(b.mean()), 1e-6)
        for _ in range(50):
            mid = (lo_s + hi_s) * 0.5
            if np.clip(b * mid, 0, 1).mean() < target:
                lo_s = mid
            else:
                hi_s = mid
        alphas.append(np.clip(b * (lo_s + hi_s) * 0.5, 0, 1))
    rows = (frames + cols - 1) // cols
    sheet = np.zeros((rows * fh, cols * fw, 4), dtype=float)
    for i, al in enumerate(alphas):
        r, c = divmod(i, cols)
        sheet[r * fh:(r + 1) * fh, c * fw:(c + 1) * fw, :3] = 255.0
        sheet[r * fh:(r + 1) * fh, c * fw:(c + 1) * fw, 3] = al * 255.0
    return sheet

sh = make_wisp_fog_sheet(64, 128, 128, 8)
save("particle/fog/fog1.png", sh, "RGBA")
save_meta("particle/fog/fog1", clampuvs=False, nonpoweroftwo=True,
          spritesheetsequences=[{"duration": 1, "frames": 64, "height": 128, "width": 128}])

# Smooth looping smoke cloud spritesheet: dense fractal silhouette with soft
# edges, drifting gently instead of swapping to a new random field per frame.
def make_smooth_smoke_sheet(frames=64, fw=128, fh=128, cols=8):
    shape = _fbm3(961, 0.85, 4, 0.55, tperiod=1)
    detail = _fbm3(962, 1.35, 3, 0.52, tperiod=1)
    warp = _fbm3(963, 0.70, 3, 0.55, tperiod=1)
    low = _fbm3(964, 0.45, 2, 0.50, tperiod=1)
    sts = [_field_stats(f) for f in (shape, detail, warp, low)]
    def z(f, st, x, y, t):
        return (f(x, y, t) - st[0]) / st[1]
    yy, xx = np.mgrid[0:fh, 0:fw].astype(float)
    u0 = (xx + 0.5) / fw - 0.5; v0 = (yy + 0.5) / fh - 0.5
    def raw_frame(t):
        ph = 2 * np.pi * t
        u = u0 - 0.012 * np.sin(ph)
        v = v0 - 0.010 * np.cos(ph + 0.4)
        r = np.sqrt(u * u + v * v) * 2.0
        th = np.arctan2(v, u) + 0.025 * np.sin(ph)
        x = 0.5 * r * np.cos(th); y = 0.5 * r * np.sin(th)
        w1 = z(warp, sts[2], x + 0.11, y + 0.47, t)
        w2 = z(warp, sts[2], x + 0.71, y + 0.19, t)
        wx = x + 0.055 * w1; wy = y + 0.055 * w2
        s = z(shape, sts[0], wx, wy, t)
        d = z(detail, sts[1], wx * 1.02 + 0.02 * w1, wy * 1.02 + 0.02 * w2, t)
        lo = z(low, sts[3], x, y, t)
        edge = 0.86 + 0.10 * lo
        radial = (edge - r) / 0.20
        field = 0.88 * radial + 0.62 * s + 0.16 * d
        mask = _smooth3(np.clip((field - 0.10) / 0.18, 0, 1))
        return np.clip(0.95 * mask * (0.95 + 0.05 * np.tanh(d * 0.8)), 0, 1)
    raw = np.stack([raw_frame(i / frames) for i in range(frames)])
    rows = (frames + cols - 1) // cols
    sheet = np.zeros((rows * fh, cols * fw, 4), dtype=float)
    for i in range(frames):
        t = i / frames
        target = 0.458 + 0.018 * np.cos(2 * np.pi * t + 0.2)
        lo_s, hi_s = 0.0, 3.0
        for _ in range(40):
            mid = (lo_s + hi_s) * 0.5
            if np.clip(raw[i] * mid, 0, 1).mean() < target:
                lo_s = mid
            else:
                hi_s = mid
        al = np.clip(raw[i] * (lo_s + hi_s) * 0.5, 0, 1)
        r, c = divmod(i, cols)
        sheet[r * fh:(r + 1) * fh, c * fw:(c + 1) * fw, :3] = 235.0
        sheet[r * fh:(r + 1) * fh, c * fw:(c + 1) * fw, 3] = al * 255.0
    return sheet

sh = make_smooth_smoke_sheet(64, 128, 128, 8)
save("particle/smoke/smoke2.png", sh, "RGBA")
save_meta("particle/smoke/smoke2", clampuvs=False, nonpoweroftwo=True,
          spritesheetsequences=[{"duration": 1, "frames": 64, "height": 128, "width": 128}])

for rel, frames, fw, fh, cols, targ, warm in [
    ("particle/fire/fire1", 64, 128, 128, 8, 0.013, 0.55),
    ("particle/fire/fire2", 32, 128, 128, 8, 0.047, 0.45),
]:
    sh = puff_sheet(frames, fw, fh, cols, 300, targ, fill=1.0, rgb=(255, 246, 240), warm=warm)
    save(rel + ".png", sh, "RGBA")
    save_meta(rel, clampuvs=False, nonpoweroftwo=True,
              spritesheetsequences=[{"duration": 1, "frames": frames, "height": fh, "width": fw}])

def make_debris_sheet(frames, fw, fh):
    def frame_fn(i):
        rng = np.random.default_rng(410 + i * 17)
        yy, xx = np.mgrid[0:fh, 0:fw].astype(float)
        u = (xx + 0.5) / fw - 0.5; v = (yy + 0.5) / fh - 0.5
        a = np.zeros_like(u)
        for k in range(5):
            cx, cy = rng.uniform(-0.22, 0.22), rng.uniform(-0.22, 0.22)
            rr = rng.uniform(0.04, 0.12)
            ang = rng.uniform(0, 2 * np.pi)
            dx = (u - cx) * np.cos(ang) + (v - cy) * np.sin(ang)
            dy = -(u - cx) * np.sin(ang) + (v - cy) * np.cos(ang)
            d = (dx / (rr * 1.6)) ** 2 + (dy / rr) ** 2
            a = np.maximum(a, np.clip((1.0 - d) * 2.2, 0, 1))
        return grid4(a, (255, 255, 255))
    sh = grid_sheet(frames, fw, fh, 8, frame_fn)
    # calibrate alpha target 0.04
    al = sh[..., 3] / 255.0
    lo, hi = 0.0, 1024.0
    for _ in range(48):
        mid = (lo + hi) * 0.5
        if np.clip(al * mid, 0, 1).mean() < 0.04: lo = mid
        else: hi = mid
    sh[..., 3] = np.clip(al * (lo + hi) * 0.5, 0, 1) * 255.0
    return sh
save("particle/debris/debris1.png", make_debris_sheet(8, 128, 128), "RGBA")
save_meta("particle/debris/debris1", clampuvs=True, nonpoweroftwo=True,
          spritesheetsequences=[{"duration": 1, "frames": 8, "height": 128, "width": 128}])

def make_rain_sheet(frames=4, fw=512, fh=512):
    def frame_fn(i):
        rng = np.random.default_rng(510 + i * 29)
        a = np.zeros((fh, fw), dtype=float)
        yy, xx = np.mgrid[0:fh, 0:fw].astype(float)
        for k in range(46):
            cx = rng.uniform(0.02, 0.98) * fw; cy = rng.uniform(0.0, 1.0) * fh
            ln = rng.uniform(0.05, 0.22) * fh; wd = rng.uniform(0.8, 2.2); sl = rng.uniform(-0.25, 0.25)
            dx = xx - (cx + sl * (yy - cy)); dy = yy - cy
            along = np.clip(1.0 - np.abs(dy) / (ln * 0.5), 0, 1) ** 1.2
            across = np.exp(-(dx / wd) ** 2)
            a = np.maximum(a, along * across * rng.uniform(0.35, 0.9))
        return grid4(a, (255, 255, 255))
    sh = grid_sheet(frames, fw, fh, 2, frame_fn)
    al = sh[..., 3] / 255.0
    # calibrate to mean alpha .006 with cap .44
    lo, hi = 0.0, 1024.0
    for _ in range(48):
        mid = (lo + hi) * 0.5
        if np.clip(al * mid, 0, 0.44).mean() < 0.006: lo = mid
        else: hi = mid
    sh[..., 3] = np.clip(al * (lo + hi) * 0.5, 0, 0.44) * 255.0
    return sh
save("particle/nature/rain1.png", make_rain_sheet(), "RGBA")
save_meta("particle/nature/rain1", clampuvs=False, nonpoweroftwo=True,
          spritesheetsequences=[{"duration": 1, "frames": 4, "height": 512, "width": 512}])

# Bubbles: dark additive sprite with thin bright cool rim.
def make_bubble_sheet(frames=64, fw=128, fh=128):
    def frame_fn(i):
        t = i / max(frames - 1, 1)
        yy, xx = np.mgrid[0:fh, 0:fw].astype(float)
        u = (xx + 0.5) / fw - 0.5; v = (yy + 0.5) / fh - 0.5
        r = np.sqrt(u * u + v * v) * 2.0
        radius = 0.80 + 0.04 * np.sin(t * 2 * np.pi)
        rim = np.exp(-((r - radius) / 0.06) ** 2) * 0.55
        rim += 0.06 * np.exp(-((r - radius * 0.55) / 0.10) ** 2)
        hu, hv = u + 0.16, v + 0.18
        hl = np.exp(-((hu * hu + hv * hv) / 0.006)) * 0.35
        a = np.clip(rim + hl, 0, 1)
        out = np.zeros((fh, fw, 4), dtype=float)
        # keep the background nearly black, ring tinted cool white-blue
        out[..., 0] = np.clip(150 * a, 0, 255)
        out[..., 1] = np.clip(205 * a, 0, 255)
        out[..., 2] = np.clip(255 * a, 0, 255)
        out[..., 3] = 255.0
        return out
    sh = grid_sheet(frames, fw, fh, 8, frame_fn)
    # scale RGB so overall mean matches the reference's very sparse brightness
    sh[..., :3] *= 0.15
    return sh
save("particle/bubbles/bubble3.png", make_bubble_sheet(), "RGBA")
save_meta("particle/bubbles/bubble3", clampuvs=False, nonpoweroftwo=True,
          spritesheetsequences=[{"duration": 1, "frames": 64, "height": 128, "width": 128}])

# Rose petals strip (5 cells).
def make_rosepetals(frames=5, fw=512, fh=128):
    out = np.zeros((fh, fw, 4), dtype=float)
    out[..., :3] = (240, 203, 214)
    rng = np.random.default_rng(601)
    cell = fw / frames
    yy, xx = np.mgrid[0:fh, 0:fw].astype(float)
    for i in range(frames):
        cx = (i + 0.5) * cell
        cy = fh * (0.5 + rng.uniform(-0.06, 0.06))
        ang = rng.uniform(-0.5, 0.5)
        scale = rng.uniform(0.92, 1.08)
        u = (xx - cx) / cell; v = (yy - cy) / fh
        ca, sa = np.cos(ang), np.sin(ang)
        pu = (u * ca + v * sa) / scale; pv = (-u * sa + v * ca) / scale
        body = (pu / 0.46) ** 2 + (pv / 0.44) ** 2
        notch = np.exp(-(pu / 0.12) ** 2 - ((pv + 0.31) / 0.11) ** 2)
        a = np.clip((1.0 - body) * 2.5, 0, 1) * np.clip(1.0 - notch * 0.8, 0, 1)
        shade = 0.9 + 0.1 * np.clip(1.0 - body, 0, 1)
        petal = np.zeros((fh, fw, 4), dtype=float)
        petal[..., 0] = 255 * shade
        petal[..., 1] = 190 * shade + 15
        petal[..., 2] = 208 * shade + 10
        petal[..., 3] = a * 255
        mask = a[..., None]
        out[..., :3] = out[..., :3] * (1 - mask) + petal[..., :3] * mask
        out[..., 3] = np.maximum(out[..., 3], petal[..., 3]) if i == 0 else (out[..., 3] + petal[..., 3] * (1 - out[..., 3] / 255.0))
    al = out[..., 3] / 255.0
    # calibrate to target alpha mean .358
    lo, hi = 0.0, 1024.0
    for _ in range(48):
        mid = (lo + hi) * 0.5
        if np.clip(al * mid, 0, 1).mean() < 0.358: lo = mid
        else: hi = mid
    out[..., 3] = np.clip(al * (lo + hi) * 0.5, 0, 1) * 255.0
    return out
save("particle/nature/rosepetals.png", make_rosepetals(), "RGBA")
save_meta("particle/nature/rosepetals", clampuvs=False, nonpoweroftwo=True,
          spritesheetsequences=[{"duration": 1, "frames": 5, "height": 128, "width": 102.5}])

# Drop streak.
def make_drop():
    w, h = 32, 128
    yy, xx = np.mgrid[0:h, 0:w].astype(float)
    u = (xx + 0.5) / w - 0.5; v = (yy + 0.5) / h
    width = 0.22 * (0.35 + 0.65 * np.clip(v, 0, 1))
    d = np.abs(u) / width
    a = np.clip(1.0 - d ** 2, 0, 1) * np.clip(np.sin(np.pi * v) * 1.5, 0, 1)
    a = calibrate_mean(a, 0.188, hi0=1024.0)
    return white_alpha(a)
save("particle/drop.png", make_drop(), "RGBA")
save_meta("particle/drop", clampuvs=True, nonpoweroftwo=True)

def make_drop_normal():
    w, h = 32, 128
    yy, xx = np.mgrid[0:h, 0:w].astype(float)
    u = (xx + 0.5) / w - 0.5; v = (yy + 0.5) / h
    width = 0.22 * (0.35 + 0.65 * np.clip(v, 0, 1))
    nx = np.clip(u / np.maximum(width, 1e-4), -1, 1) * 0.75
    ny = np.clip((v - 0.5) * 1.6, -1, 1) * 0.55
    ln = np.sqrt(nx*nx + ny*ny + 1.0)
    out = np.zeros((h, w, 4), dtype=float)
    out[..., 0] = (nx / ln * 0.5 + 0.5) * 255
    out[..., 1] = (ny / ln * 0.5 + 0.5) * 255
    out[..., 2] = 0
    out[..., 3] = np.clip(1.0 - (u / (width * 1.2)) ** 2, 0, 1) * 255
    return out
save("particle/drop_normal.png", make_drop_normal(), "RGBA")
save_meta("particle/drop_normal", clampuvs=True, nonpoweroftwo=True)

def make_normal_ring():
    sz = 64
    yy, xx = np.mgrid[0:sz, 0:sz].astype(float)
    u = (xx + 0.5) / sz - 0.5; v = (yy + 0.5) / sz - 0.5
    r = np.sqrt(u*u + v*v); ang = np.arctan2(v, u)
    band = np.exp(-((r - 0.34) / 0.12) ** 2)
    def height(uu, vv):
        rr = np.sqrt(uu*uu + vv*vv); aa = np.arctan2(vv, uu)
        slope = np.exp(-((rr - 0.34) / 0.10) ** 2) * np.where(rr >= 0.34, 1.0, -1.0)
        return np.cos(aa) * slope * 1.4, np.sin(aa) * slope * 1.4
    return sphere_normal_alpha(band, height)
save("particle/normal_ring_smooth.png", make_normal_ring(), "RGBA")
save_meta("particle/normal_ring_smooth", clampuvs=True, nonpoweroftwo=True)

def make_normal_swirl():
    sz = 256
    yy, xx = np.mgrid[0:sz, 0:sz].astype(float)
    u = (xx + 0.5) / sz - 0.5; v = (yy + 0.5) / sz - 0.5
    r = np.sqrt(u*u + v*v)
    a = np.clip(1.0 - r / 0.48, 0, 1) * 0.8
    def hf(uu, vv):
        rr = np.sqrt(uu*uu + vv*vv); aa = np.arctan2(vv, uu)
        ripple = np.sin(rr * 34.0 - aa * 3.0) * np.clip(1.0 - rr / 0.5, 0, 1)
        dr = np.cos(rr * 34.0 - aa * 3.0) * 34.0 * np.clip(1.0 - rr / 0.5, 0, 1)
        tx = np.cos(aa) * dr - np.sin(aa) * (ripple * -3.0 / np.maximum(rr, 1e-3))
        ty = np.sin(aa) * dr + np.cos(aa) * (ripple * -3.0 / np.maximum(rr, 1e-3))
        return np.clip(tx * 0.035, -1.2, 1.2), np.clip(ty * 0.035, -1.2, 1.2)
    out = sphere_normal_alpha(a, hf)
    out[..., 2] = 0
    return out
save("particle/normal_swirl.png", make_normal_swirl(), "RGBA")
save_meta("particle/normal_swirl", clampuvs=True, nonpoweroftwo=True)

def make_normal_splash():
    sz = 128
    yy, xx = np.mgrid[0:sz, 0:sz].astype(float)
    u = (xx + 0.5) / sz - 0.5; v = (yy + 0.5) / sz - 0.5
    r = np.sqrt(u*u + v*v)
    a = np.clip(1.0 - r / 0.47, 0, 1) * 0.75
    def hf(uu, vv):
        rr = np.sqrt(uu*uu + vv*vv); aa = np.arctan2(vv, uu)
        dr = np.cos(rr * 45.0) * 45.0 * np.clip(1.0 - rr / 0.5, 0, 1)
        return np.clip(np.cos(aa) * dr * 0.03, -1.2, 1.2), np.clip(np.sin(aa) * dr * 0.03, -1.2, 1.2)
    out = sphere_normal_alpha(a, hf)
    out[..., 2] = 0
    return out
save("particle/normal_splash.png", make_normal_splash(), "RGBA")
save_meta("particle/normal_splash", clampuvs=True, nonpoweroftwo=True)

# Wave sheet: dark additive ring sprites with opaque alpha (matching RG88 role).
def make_wave_sheet(frames=24, fw=64, fh=64):
    def frame_fn(i):
        t = i / max(frames - 1, 1)
        yy, xx = np.mgrid[0:fh, 0:fw].astype(float)
        u = (xx + 0.5) / fw - 0.5; v = (yy + 0.5) / fh - 0.5
        r = np.sqrt(u*u + v*v) * 2.0
        radius = 0.22 + 0.62 * t
        ring = np.exp(-((r - radius) / 0.10) ** 2) * (1.0 - t) ** 0.6
        out = np.zeros((fh, fw, 4), dtype=float)
        out[..., 0] = out[..., 1] = out[..., 2] = np.clip(ring, 0, 1) * 255.0
        out[..., 3] = 255.0
        return out
    sh = grid_sheet(frames, fw, fh, 8, frame_fn)
    # reference converted mean RGB ~.017, alpha 1
    rgb_mean = (sh[..., :3] / 255.0).mean()
    if rgb_mean > 0:
        sh[..., :3] *= 0.017 / rgb_mean
    return sh
save("particle/misc/wave.png", make_wave_sheet(), "RGBA")
save_meta("particle/misc/wave", clampuvs=False, nonpoweroftwo=True,
          spritesheetsequences=[{"duration": 1, "frames": 24, "height": 64, "width": 64}])

# Sampling metadata for the generated PNG texture set. The renderer honors this
# when a fallback texture has no sibling .tex file.
for rel, meta in [
    ("util/white", {"clampuvs": True, "nomip": True}),
    ("util/black", {"clampuvs": True, "nomip": True}),
    ("util/noflow", {"clampuvs": True, "nomip": True}),
    ("util/noise", {"clampuvs": True, "nointerpolation": False, "nomip": True}),
    ("util/clouds_256", {"clampuvs": True}),
    ("util/perlin_256", {"clampuvs": False}),
    ("gradient/gradient_iridescent", {"clampuvs": True, "nonpoweroftwo": True, "nomip": True}),
    ("gradient/gradient_ferro_fluid", {"clampuvs": True, "nonpoweroftwo": True, "nomip": True}),
]:
    save_meta(rel, **meta)
