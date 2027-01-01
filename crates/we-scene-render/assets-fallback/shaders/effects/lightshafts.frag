// Clean-room fallback implementation of Light Shafts (MIT-NC).
#include "common.h"
#include "common_blending.h"
#include "quickeffects_common.h"
// [COMBO] {"material":"ui_editor_properties_blend_mode","combo":"BLENDMODE","type":"imageblending","default":31}
// [COMBO] {"material":"ui_editor_properties_direction","combo":"RAYMODE","type":"options","default":0,"options":{"ui_editor_properties_linear":0,"ui_editor_properties_radial":1,"ui_editor_properties_corner":2}}
// [COMBO] {"material":"ui_editor_properties_rendering","combo":"RENDERING","type":"options","default":0,"options":{"ui_editor_properties_color":0,"ui_editor_properties_gradient":1}}
// [COMBO] {"material":"ui_editor_properties_corner","combo":"RAYCORNER","type":"options","default":0,"options":{"ui_editor_properties_top_left":0,"ui_editor_properties_top_right":1,"ui_editor_properties_bottom_left":2,"ui_editor_properties_bottom_right":3},"require":{"RAYMODE":2}}
uniform sampler2D g_Texture0; // {"material":"framebuffer","label":"ui_editor_properties_framebuffer","hidden":true}
uniform sampler2D g_Texture1; // {"label":"ui_editor_properties_noise","default":"util/noise"}
uniform sampler2D g_Texture2; // {"label":"ui_editor_properties_gradient_map","default":"gradient/gradient_iridescent"}
uniform sampler2D g_Texture3; // {"label":"ui_editor_properties_opacity_mask","mode":"opacitymask","combo":"MASK","paintdefaultcolor":"0 0 0 1"}
uniform vec4 g_Texture0Resolution;
uniform float g_Time;
uniform float u_rayspeed; // {"material":"rayspeed","label":"ui_editor_properties_speed","default":0.2,"range":[0.05, 1.0]}
uniform vec2 u_rayscale; // {"material":"rayscale","label":"ui_editor_properties_scale","default":"0.5 0.1","linked":true,"range":[0.1, 2.0]}
uniform float u_radius; // {"material":"rayradius","label":"ui_editor_properties_radius","default":0.2,"range":[0.05, 1.0]}
uniform float u_noisescale; // {"material":"noisescale","label":"ui_editor_properties_noise_scale","default":1.0,"range":[0.1, 5.0]}
uniform float u_noiseamount; // {"material":"noiseamount","label":"ui_editor_properties_noise_amount","default":0.33,"range":[0.0, 1.0]}
uniform float u_intensity; // {"material":"colorwintensity","label":"ui_editor_properties_intensity","default":1.0,"range":[0.05, 10.0]}
uniform float u_exponent; // {"material":"colorwexponent","label":"ui_editor_properties_exponent","default":1.0,"range":[0.2, 2.0]}
uniform vec3 u_colorstart; // {"material":"colorastart","label":"ui_editor_properties_color_start","default":"1 1 1","type":"color"}
uniform vec3 u_colorend; // {"material":"colorend","label":"ui_editor_properties_color_end","default":"0.5 0.8 1","type":"color"}
varying vec2 v_TexCoord;
#if MASK
varying vec2 v_TexCoordMask;
#endif
void main() {
    vec2 uv = v_TexCoord;
    vec4 base = texSample2D(g_Texture0, uv);
    float mask = 1.0;
#if MASK
    mask = texSample2D(g_Texture3, v_TexCoordMask).r;
#endif
    float aspect = qe_aspect(g_Texture0Resolution);
    vec2 center = vec2(0.5, 0.5);
#if RAYMODE == 2
  #if RAYCORNER == 0
    center = vec2(0.0, 0.0);
  #elif RAYCORNER == 1
    center = vec2(1.0, 0.0);
  #elif RAYCORNER == 2
    center = vec2(0.0, 1.0);
  #else
    center = vec2(1.0, 1.0);
  #endif
#endif
    vec2 d = (uv - center) * vec2(aspect, 1.0);
    float r = length(d);
    float angle = atan(d.y, d.x);
    float noiseScale = max(u_noisescale, 0.05);
    vec2 rayScale = u_rayscale;
    if (abs(rayScale.x) + abs(rayScale.y) < 0.0001) {
        rayScale = vec2(0.5, 0.1);
    }
    noiseScale *= max(rayScale.x, 0.05) / max(rayScale.y, 0.05) * 0.35 + 0.65;
    float time = g_Time * max(u_rayspeed, 0.001);
    float rayPattern;
#if RAYMODE == 0
    float n = texSample2D(g_Texture1, vec2(uv.x * noiseScale * 1.5, time * 0.15 + uv.y * 0.4)).r;
    rayPattern = n;
    r = 1.0 - abs(uv.y - 0.35);
#else
    float n = texSample2D(g_Texture1, vec2(angle * 1.25 * noiseScale, time * 0.15 + r * 0.35)).r;
    rayPattern = n;
#endif
    float radial = 1.0 - smoothstep(max(u_radius, 0.05), 1.0, r);
    float shape = mix(1.0, rayPattern, clamp(u_noiseamount, 0.0, 1.0)) * radial;
    shape = pow(max(shape, 0.0), max(u_exponent, 0.05)) * max(u_intensity, 0.0) * 0.45;
    vec3 c0 = u_colorstart;
    if (dot(c0, c0) < 0.0001) c0 = vec3(1.0, 1.0, 1.0);
    vec3 c1 = u_colorend;
    if (dot(c1, c1) < 0.0001) c1 = vec3(0.5, 0.8, 1.0);
#if RENDERING == 1
    vec3 grad = texSample2D(g_Texture2, vec2(0.5, clamp(r, 0.0, 1.0))).rgb;
    vec3 rayColor = grad;
#else
    vec3 rayColor = mix(c0, c1, clamp(r, 0.0, 1.0));
#endif
    rayColor *= shape;
    vec3 outColor = ApplyBlending(BLENDMODE, base.rgb, rayColor, clamp(mask, 0.0, 1.0));
    gl_FragColor = vec4(outColor, base.a);
}
