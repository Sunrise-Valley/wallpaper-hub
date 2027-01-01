// Clean-room fallback implementation of a heat-haze distortion (MIT-NC).
#include "common.h"
#include "quickeffects_common.h"
uniform sampler2D g_Texture0; // {"material":"framebuffer","label":"ui_editor_properties_framebuffer","hidden":true}
uniform sampler2D g_Texture1; // {"label":"ui_editor_properties_opacity_mask","mode":"opacitymask","combo":"MASK","paintdefaultcolor":"0 0 0 1"}
uniform vec4 g_Texture0Resolution;
uniform float g_Time;
uniform float u_scale; // {"material":"scale","label":"ui_editor_properties_scale","default":2.0,"range":[0.5, 8.0]}
uniform float u_strength; // {"material":"strength","label":"ui_editor_properties_strength","default":0.15,"range":[0.01, 0.5]}
uniform float u_speed; // {"material":"animationspeed","label":"ui_editor_properties_animation_speed","default":0.15,"range":[0.02, 0.5]}
varying vec2 v_TexCoord;
#if MASK
varying vec2 v_TexCoordMask;
#endif
void main() {
    vec2 uv = v_TexCoord;
    float mask = 1.0;
#if MASK
    mask = texSample2D(g_Texture1, v_TexCoordMask).r;
#endif
    float aspect = qe_aspect(g_Texture0Resolution);
    float scale = max(u_scale, 0.1);
    float t = g_Time * max(u_speed, 0.001) * 6.2831853;
    vec2 p = vec2(uv.x * aspect, uv.y) * scale * 2.5;
    float n1 = qe_fbm(p + vec2(0.0, -t * 0.7));
    float n2 = qe_fbm(p + vec2(5.2, 1.3) + vec2(t * 0.5, 0.0));
    vec2 disp = (vec2(n1, n2) - vec2(0.5)) * 2.0;
    float amp = u_strength * 0.04 * clamp(mask, 0.0, 1.0) * qe_edge_settle(uv);
    vec2 offset = disp * amp * vec2(1.0 / max(aspect, 0.001), 1.0);
    gl_FragColor = texSample2D(g_Texture0, clamp(uv + offset, vec2(0.0), vec2(1.0)));
}
