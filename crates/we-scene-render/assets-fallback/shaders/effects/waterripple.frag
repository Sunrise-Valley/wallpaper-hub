// Clean-room fallback implementation of the Water Ripple preset (MIT-NC).
#include "common.h"
#include "quickeffects_common.h"
uniform sampler2D g_Texture0; // {"material":"framebuffer","label":"ui_editor_properties_framebuffer","hidden":true}
uniform sampler2D g_Texture1; // {"label":"ui_editor_properties_opacity_mask","mode":"opacitymask","combo":"MASK","paintdefaultcolor":"0 0 0 1"}
uniform vec4 g_Texture0Resolution;
uniform float g_Time;
uniform float u_scale; // {"material":"scale","label":"ui_editor_properties_ripple_scale","default":1.0,"range":[0.5, 10.0]}
uniform float u_strength; // {"material":"ripplestrength","label":"ui_editor_properties_ripple_strength","default":0.1,"range":[0.01, 1.0]}
uniform float u_speed; // {"material":"animationspeed","label":"ui_editor_properties_animation_speed","default":0.15,"range":[0.02, 0.5]}
uniform float u_scrollspeed; // {"material":"scrollspeed","label":"ui_editor_properties_scroll_speed","default":0.0,"range":[0.0, 0.5]}
uniform float u_scrolldirection; // {"material":"scrolldirection","label":"ui_editor_properties_scroll_direction","default":0.0,"range":[0.0, 6.2831853]}
uniform float u_ratio; // {"material":"ratio","label":"ui_editor_properties_ratio","default":1.0,"range":[1.0, 10.0]}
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
    float aspect = qe_aspect(g_Texture0Resolution) * max(u_ratio, 0.05);
    vec2 p = vec2(uv.x * aspect, uv.y);
    float scale = max(u_scale, 0.1);
    float t = g_Time * max(u_speed, 0.001) * 6.2831853;
    float a = cos(u_scrolldirection);
    float b = sin(u_scrolldirection);
    float scroll = u_scrollspeed * 0.25;
    vec2 flow = vec2(a, b) * scroll;
    float r1 = sin((p.x * 7.0 + p.y * 2.5) * scale * 0.6 + t + flow.x * 6.2831853
                   + sin(p.y * 5.0 * scale * 0.5 + t * 0.6) * 0.8);
    float r2 = sin((p.y * 8.0 - p.x * 2.0) * scale * 0.55 - t * 0.87 + flow.y * 6.2831853
                   + sin(p.x * 4.0 * scale * 0.45 - t * 0.4) * 0.7);
    vec2 disp = vec2(r1 * 0.7 + r2 * 0.3, r2 * 0.8 - r1 * 0.2);
    float amp = u_strength * 0.07 * clamp(mask, 0.0, 1.0) * qe_edge_settle(uv);
    vec2 offset = disp * amp * vec2(1.0 / max(aspect, 0.001), 1.0);
    gl_FragColor = texSample2D(g_Texture0, clamp(uv + offset, vec2(0.0), vec2(1.0)));
}
