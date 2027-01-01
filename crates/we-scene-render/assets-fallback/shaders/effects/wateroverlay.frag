// Clean-room fallback implementation of the Water Overlay effect (MIT-NC).
// Parameters and behavior follow the public Wallpaper Engine documentation:
// gentle overlapping waves, waves settle at the edges, optional painted mask.
#include "common.h"
#include "quickeffects_common.h"

uniform sampler2D g_Texture0; // {"material":"framebuffer","label":"ui_editor_properties_framebuffer","hidden":true}
uniform sampler2D g_Texture1; // {"label":"ui_editor_properties_opacity_mask","mode":"opacitymask","combo":"MASK","paintdefaultcolor":"0 0 0 1"}
uniform vec4 g_Texture0Resolution;
uniform float g_Time;
uniform float u_scale; // {"material":"scale","label":"ui_editor_properties_scale","default":2.0,"range":[1.0, 10.0]}
uniform float u_strength; // {"material":"strength","label":"ui_editor_properties_strength","default":0.15,"range":[0.05, 1.0]}
uniform float u_speed; // {"material":"animationspeed","label":"ui_editor_properties_animation_speed","default":0.15,"range":[0.05, 0.5]}

varying vec2 v_TexCoord;
#if MASK
varying vec2 v_TexCoordMask;
#endif

void main() {
    vec2 uv = v_TexCoord;
    vec4 source = texSample2D(g_Texture0, uv);

    float mask = 1.0;
#if MASK
    mask = texSample2D(g_Texture1, v_TexCoordMask).r;
#endif

    float aspect = qe_aspect(g_Texture0Resolution);
    vec2 p = vec2(uv.x * aspect, uv.y);
    float scale = max(u_scale, 0.05);
    float t = g_Time * max(u_speed, 0.001) * 6.28318530718;

    // Multiple gently overlapping directional waves.
    float w1 = sin(p.x * 6.2831853 * scale * 0.55 + t
                   + sin(p.y * 6.2831853 * scale * 0.42 - t * 0.7) * 1.1);
    float w2 = sin(p.y * 6.2831853 * scale * 0.70 - t * 1.15
                   + sin(p.x * 6.2831853 * scale * 0.33 + t * 0.85) * 0.9);
    float w3 = sin((p.x + p.y) * 6.2831853 * scale * 0.37 + t * 0.6);

    vec2 displacement = vec2(w1 + 0.35 * w3, w2 + 0.35 * w3);
    float settle = qe_edge_settle(uv);
    float amplitude = u_strength * 0.06 * clamp(mask, 0.0, 1.0) * settle;
    vec2 offset = displacement * amplitude * vec2(1.0 / max(aspect, 0.001), 1.0);
    vec2 sampleUv = clamp(uv + offset, vec2(0.0), vec2(1.0));
    gl_FragColor = texSample2D(g_Texture0, sampleUv);
    // Keep source alpha untouched where the mask/wave settles.
    gl_FragColor.a = mix(source.a, gl_FragColor.a, clamp(mask * settle, 0.0, 1.0));
}
