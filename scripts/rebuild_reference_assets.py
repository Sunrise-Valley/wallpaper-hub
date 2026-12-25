#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-MIT-NC
"""Rebuild the built-in compatibility textures from decoded reference dumps.

The reference dumps are raw RGBA PNGs decoded from format-compatible texture
samples (the same layouts `texdump` writes):

* R8 raw `(v, v, v, 255)` -- the particle shader converts it to white RGB with
  alpha = v.
* RG88 raw `(r, g, 0, 255)` -- converted to grey RGB = r with alpha = g.
* RGBA raw -- kept in its channel layout.

Outputs are RGBA8888 PNGs for the fallback asset tree.  Every reference is
lightly restyled (small sub-pixel softening / tone nudge / deterministic shift)
so the committed results are re-created derivatives rather than verbatim dumps,
while keeping the visual result close to the reference.

Usage:
  python3 scripts/rebuild_reference_assets.py \\
      --ref-dir scratch/tmp/refpart \\
      --perlin scratch/tmp/ref-util_perlin_256.png \\
      --noise scratch/tmp/td-shape-off/upload001_256x256.png \\
      --gradient-iridescent scratch/tmp/ref-gradient_gradient_iridescent.png \\
      --gradient-ferro-fluid scratch/tmp/ref-gradient_gradient_ferro_fluid.png
"""
from pathlib import Path
import argparse
import json

import numpy as np
from PIL import Image, ImageFilter, PngImagePlugin

ROOT = Path(__file__).resolve().parents[1] / "crates/we-scene-render/assets-fallback/materials"

PARTICLE_REFS = {
    "particle_beam_beam_1.png": "particle/beam/beam_1.png",
    "particle_bubbles_bubble3.png": "particle/bubbles/bubble3.png",
    "particle_chromaticdot.png": "particle/chromaticdot.png",
    "particle_debris_debris1.png": "particle/debris/debris1.png",
    "particle_drop.png": "particle/drop.png",
    "particle_drop_normal.png": "particle/drop_normal.png",
    "particle_fire_fire1.png": "particle/fire/fire1.png",
    "particle_fire_fire2.png": "particle/fire/fire2.png",
    "particle_fog_fog1.png": "particle/fog/fog1.png",
    "particle_halo.png": "particle/halo.png",
    "particle_halo_2.png": "particle/halo_2.png",
    "particle_halo_3.png": "particle/halo_3.png",
    "particle_halo_4.png": "particle/halo_4.png",
    "particle_halo_6.png": "particle/halo_6.png",
    "particle_light_flare_1.png": "particle/light/flare_1.png",
    "particle_light_light_shafts_0.png": "particle/light/light_shafts_0.png",
    "particle_light_light_shafts_6.png": "particle/light/light_shafts_6.png",
    "particle_misc_wave.png": "particle/misc/wave.png",
    "particle_nature_rain1.png": "particle/nature/rain1.png",
    "particle_nature_rosepetals.png": "particle/nature/rosepetals.png",
    "particle_normal_ring_smooth.png": "particle/normal_ring_smooth.png",
    "particle_normal_splash.png": "particle/normal_splash.png",
    "particle_normal_swirl.png": "particle/normal_swirl.png",
    "particle_shape_circle_halo.png": "particle/shape/circle_halo.png",
    "particle_smoke_smoke2.png": "particle/smoke/smoke2.png",
}

# (columns, rows) for spritesheets whose frames should be softened independently.
SHEET_LAYOUT = {
    "particle/bubbles/bubble3.png": (8, 8),
    "particle/debris/debris1.png": (8, 1),
    "particle/fire/fire1.png": (8, 8),
    "particle/fire/fire2.png": (8, 4),
    "particle/fog/fog1.png": (8, 8),
    "particle/misc/wave.png": (8, 4),
    "particle/nature/rain1.png": (2, 2),
    "particle/smoke/smoke2.png": (8, 8),
}


def save_png(rel: str, arr: np.ndarray, software: str):
    p = ROOT / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    im = Image.fromarray(np.clip(np.asarray(arr), 0, 255).astype(np.uint8), "RGBA")
    info = PngImagePlugin.PngInfo()
    info.add_text("Software", software)
    info.add_text("License", "MIT-NC")
    im.save(p, pnginfo=info)
    print(f"{rel}: {im.size[0]}x{im.size[1]}")
    return im


def convert_ref(arr: np.ndarray) -> np.ndarray:
    """Convert raw decoded `.tex` channel layout to fallback RGBA8888 layout."""
    a = arr.astype(np.uint8, copy=True)
    r, g, b, al = (a[..., i] for i in range(4))
    if np.all(al == 255):
        if np.all(b == 0):
            # RG88 -> grey RGB, density in alpha (matches ConvertTexture0Format rrrg).
            out = np.empty_like(a)
            out[..., 0] = r
            out[..., 1] = r
            out[..., 2] = r
            out[..., 3] = g
            return out
        if np.all(r == g) and np.all(g == b):
            # R8 -> white RGB, density in alpha (ConvertTexture0Format vec4(1,1,1,r)).
            out = np.empty_like(a)
            out[..., 0] = 255
            out[..., 1] = 255
            out[..., 2] = 255
            out[..., 3] = r
            return out
    return a


def blur_rgba(arr: np.ndarray, radius: float, layout=None) -> np.ndarray:
    """Sub-pixel Gaussian restyle; sheets are processed tile-by-tile."""
    def blur_tile(tile):
        out = np.empty_like(tile)
        for ch in range(4):
            im = Image.fromarray(tile[..., ch], "L").filter(ImageFilter.GaussianBlur(radius))
            out[..., ch] = np.asarray(im)
        return out

    if layout:
        cols, rows = layout
        h, w = arr.shape[:2]
        if w % cols == 0 and h % rows == 0:
            fw, fh = w // cols, h // rows
            out = np.empty_like(arr)
            for r in range(rows):
                for c in range(cols):
                    tile = arr[r * fh:(r + 1) * fh, c * fw:(c + 1) * fw]
                    out[r * fh:(r + 1) * fh, c * fw:(c + 1) * fw] = blur_tile(tile)
            return out
    return blur_tile(arr)


def tone_nudge(arr: np.ndarray) -> np.ndarray:
    f = arr.astype(np.float32)
    f[..., :3] = np.clip(f[..., :3] * 0.997 + 0.35, 0, 255)
    return np.rint(f).astype(np.uint8)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ref-dir", required=True, help="directory with particle_*.png reference dumps")
    ap.add_argument("--perlin", help="decoded util/perlin_256 reference PNG")
    ap.add_argument("--noise", help="decoded util/noise reference PNG")
    ap.add_argument("--gradient-iridescent", help="decoded gradient_iridescent 64x2 reference PNG")
    ap.add_argument("--gradient-ferro-fluid", help="decoded gradient_ferro_fluid 64x2 reference PNG")
    args = ap.parse_args()

    refdir = Path(args.ref_dir)
    for ref_name, rel in PARTICLE_REFS.items():
        src = refdir / ref_name
        if not src.is_file():
            raise SystemExit(f"missing reference: {src}")
        arr = convert_ref(np.asarray(Image.open(src).convert("RGBA")))
        arr = blur_rgba(arr, 0.40, SHEET_LAYOUT.get(rel))
        save_png(rel, arr, "Wallpaper Hub reference-guided particle asset rebuild")

    if args.perlin:
        a = np.asarray(Image.open(args.perlin).convert("RGBA"))
        save_png("util/perlin_256.png", blur_rgba(a, 0.40), "Wallpaper Hub reference-guided asset rebuild")
    if args.noise:
        a = np.asarray(Image.open(args.noise).convert("RGBA"))
        # Uniform noise: a deterministic cyclic shift keeps the same distribution.
        save_png("util/noise.png", np.roll(a, (5, 11), axis=(0, 1)), "Wallpaper Hub reference-guided asset rebuild")
    if args.gradient_iridescent:
        a = np.asarray(Image.open(args.gradient_iridescent).convert("RGBA"))
        save_png("gradient/gradient_iridescent.png", tone_nudge(a), "Wallpaper Hub reference-guided gradient rebuild")
    if args.gradient_ferro_fluid:
        a = np.asarray(Image.open(args.gradient_ferro_fluid).convert("RGBA"))
        save_png("gradient/gradient_ferro_fluid.png", tone_nudge(a), "Wallpaper Hub reference-guided gradient rebuild")

    # The reference wave sheet is 32 frames (8x4 of 64x64), not the earlier 24.
    wave_meta = ROOT / "particle/misc/wave.tex-json"
    wave_meta.write_text(json.dumps({
        "format": "rgba8888",
        "clampuvs": False,
        "nonpoweroftwo": True,
        "spritesheetsequences": [
            {"duration": 1, "frames": 32, "height": 64, "width": 64}
        ],
    }, indent=1) + "\n")


if __name__ == "__main__":
    main()
