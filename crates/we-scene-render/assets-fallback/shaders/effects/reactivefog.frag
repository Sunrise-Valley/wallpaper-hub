// Clean-room fallback implementation of the Reactive Fog preset (MIT-NC).
#include "common.h"
#include "quickeffects_common.h"
uniform sampler2D g_Texture0; // {"material":"framebuffer","label":"ui_editor_properties_framebuffer","hidden":true}
uniform sampler2D g_Texture1; // {"label":"ui_editor_properties_opacity_mask","mode":"opacitymask","combo":"MASK","paintdefaultcolor":"0 0 0 1"}
uniform sampler2D g_Texture2; // {"label":"ui_editor_properties_perlin_noise","default":"util/perlin_256"}
uniform vec4 g_Texture0Resolution;
uniform float g_Time;
uniform float u_scale; // {"material":"scale","label":"ui_editor_properties_scale","default":1.5,"range":[0.5, 8.0]}
uniform float u_strength; // {"material":"strength","label":"ui_editor_properties_strength","default":0.5,"range":[0.0, 1.0]}
uniform float u_density; // {"material":"density","label":"ui_editor_properties_density","default":0.5,"range":[0.0, 1.0]}
uniform float u_speed; // {"material":"animationspeed","label":"ui_editor_properties_animation_speed","default":0.15,"range":[0.05, 0.5]}
varying vec2 v_TexCoord;
#if MASK
varying vec2 v_TexCoordMask;
#endif
void main() {
    vec2 uv = v_TexCoord;
    vec4 base = texSample2D(g_Texture0, uv);
    float mask = 1.0;
#if MASK
    mask = texSample2D(g_Texture1, v_TexCoordMask).r;
#endif
    float aspect = qe_aspect(g_Texture0Resolution);
    float scale = max(u_scale, 0.1);
    float t = g_Time * max(u_speed, 0.001);
    vec2 p = vec2(uv.x * aspect, uv.y) * scale * 0.4;
    float n1 = texSample2D(g_Texture2, p + vec2(t * 0.08, -t * 0.05)).r;
    float n2 = texSample2D(g_Texture2, p * 2.1 + vec2(-t * 0.12, t * 0.07) + vec2(0.3, 0.6)).g;
    float fogShape = smoothstep(0.25, 0.85, n1 * 0.65 + n2 * 0.35);
    float density = max(u_strength, u_density);
    if (density <= 0.0001) density = 0.5;
    float fog = fogShape * density * clamp(mask, 0.0, 1.0) * 0.55;
    vec3 fogColor = vec3(0.78, 0.84, 0.92);
    gl_FragColor = vec4(base.rgb + fogColor * fog * (1.0 - base.rgb * 0.5), base.a);
}
