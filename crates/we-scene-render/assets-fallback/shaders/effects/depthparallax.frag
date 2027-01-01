// Clean-room fallback implementation of the Depth Parallax preset (MIT-NC).
// Depth map brightness = closer to viewer; pointer/parallax position shifts the
// sampled image proportionally to depth.
#include "common.h"
uniform sampler2D g_Texture0; // {"material":"framebuffer","label":"ui_editor_properties_framebuffer","hidden":true}
uniform sampler2D g_Texture1; // {"label":"ui_editor_properties_depth_map","mode":"depth","format":"r8","default":"util/black","paintdefaultcolor":"0 0 0 1"}
uniform sampler2D g_Texture2; // {"label":"ui_editor_properties_opacity_mask","mode":"opacitymask","combo":"MASK","paintdefaultcolor":"0 0 0 1"}
uniform vec4 g_Texture0Resolution;
uniform vec2 u_scale; // {"material":"scale","label":"ui_editor_properties_depth","default":"1 1","linked":true,"range":[0.01, 2.0]}
uniform float u_sens; // {"material":"sens","label":"ui_editor_properties_perspective","default":1.0,"range":[1.0, 5.0]}
uniform float u_center; // {"material":"center","label":"ui_editor_properties_center","default":0.3,"range":[0.3, 1.0]}
uniform vec2 g_PointerPosition;
uniform mat4 g_EffectTextureProjectionMatrixInverse; // 触发指针兜底位：无输入时 g_PointerPosition=(0.5,0.5)
varying vec2 v_TexCoord;
#if MASK
varying vec2 v_TexCoordMask;
#endif
void main() {
    vec2 uv = v_TexCoord;
    float mask = 1.0;
#if MASK
    mask = texSample2D(g_Texture2, v_TexCoordMask).r;
#endif
    vec2 scale = u_scale;
    if (abs(scale.x) + abs(scale.y) < 0.0001) {
        scale = vec2(1.0, 1.0);
    }
    float depth = texSample2D(g_Texture1, uv).r;
    vec2 parallax = (g_PointerPosition - vec2(0.5)) * 2.0;
    float depthFactor = clamp(depth, 0.0, 1.0) * u_sens * max(u_center, 0.05) * 1.5;
    vec2 offset = -parallax * depthFactor * scale * 0.045 * clamp(mask, 0.0, 1.0);
    gl_FragColor = texSample2D(g_Texture0, clamp(uv + offset, vec2(0.0), vec2(1.0)));
}
