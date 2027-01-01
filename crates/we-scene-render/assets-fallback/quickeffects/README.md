# Quick Effects fallback assets

Clean-room compatibility implementations for the Wallpaper Engine 2.9 Quick Effects
presets documented in the 2.9 release announcement:

| Preset | Fallback asset |
|---|---|
| Depth parallax | `effects/depthparallax/effect.json` |
| Heat Haze | `effects/heathaze/effect.json` |
| Water Ripple | `effects/waterripple/effect.json` |
| Cloud Motion | `effects/cloudmotion/effect.json` |
| Reactive fog | `effects/reactivefog/effect.json` |
| Light Shafts | `effects/lightshafts/effect.json` |
| Snow | `particles/quickeffects/snowperspective.json` |
| Rain | `particles/quickeffects/rainperspective.json` |
| Screen drops | `particles/quickeffects/screendrops.json` |
| Dust motes | `particles/quickeffects/dustmotes.json` |
| Light sparkle | `particles/quickeffects/lightsparkle.json` |
| Underwater | `effects/wateroverlay/effect.json` (`quickeffects/underwater/effect.json` alias) |

`quickeffects/<preset>/effect.json` wrappers are also provided for the effect-based
presets. Material and particle resources are resolved from `scene.pkg` first and then
from these fallback assets (`materials/effects/...`, `materials/quickeffects/...`,
`particles/quickeffects/...`), including the legacy `materials/presets/...` and
`particles/presets/...` aliases.

The controller schema (`preset.json`) and SceneScript based fog/weather controllers
are intentionally not guessed here; they will be aligned against a real 2.9 sample.
