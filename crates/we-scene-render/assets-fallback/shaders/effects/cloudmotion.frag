// Clean-room fallback implementation of the Cloud Motion preset (MIT-NC).
#include "common.h"
#include "quickeffects_common.h"
uniform sampler2D g_Texture0; // {"material":"framebuffer","label":"ui_editor_properties_framebuffer","hidden":true}
uniform sampler2D g_Texture1; // {"label":"ui_editor_properties_opacity_mask","mode":"opacitymask","combo":"MASK","paintdefaultcolor":"0 0 0 1"}
uniform sampler2D g_Texture2; // {"label":"ui_editor_properties_perlin_noise","default":"util/perlin_256"}
uniform vec4 g_Texture0Resolution;
uniform float g_Time;
uniform float u_speed; // {"material":"ui_editor_properties_speed","label":"ui_editor_properties_speed","default":0.02,"range":[0.005, 0.1]}
uniform float u_granularity; // {"material":"ui_editor_properties_granularity","label":"ui_editor_properties_granularity","default":2.0,"range":[0.5, 4.0]}
uniform float u_amount; // {"material":"ui_editor_properties_amount","label":"ui_editor_properties_amount","default":0.1,"range":[0.01, 0.2]}
uniform float u_direction; // {"material":"ui_editor_properties_direction","label":"ui_editor_properties_direction","default":1.5707963,"range":[0.0, 6.2831853]}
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
    float scale = max(u_granularity, 0.25);
    vec2 p = vec2(uv.x * aspect, uv.y) * scale * 0.35;
    vec2 dir = vec2(cos(u_direction), sin(u_direction));
    float t = g_Time * max(u_speed, 0.001);
    float n1 = texSample2D(g_Texture2, p + dir * t).r;
    float n2 = texSample2D(g_Texture2, p + vec2(0.37, 0.61) - dir * t * 0.85).g;
    vec2 disp = (vec2(n1, n2) - vec2(0.5)) * 2.0;
    float amp = u_amount * 0.35 * clamp(mask, 0.0, 1.0) * qe_edge_settle(uv);
    vec2 offset = disp * amp * vec2(1.0 / max(aspect, 0.001), 1.0);
    gl_FragColor = texSample2D(g_Texture0, clamp(uv + offset, vec2(0.0), vec2(1.0)));
}
