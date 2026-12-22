// Clean-room fallback particle fragment shader (MIT).
#include "common_fragment.h"

uniform sampler2D g_Texture0;
uniform float g_Overbright;
uniform float g_CutoutStart;
uniform float g_CutoutEnd;
uniform float g_CutoutOpacity;

varying vec4 v_Color;
#if SPRITESHEET
varying vec4 v_TexCoord;
varying float v_TexCoordBlend;
#else
varying vec2 v_TexCoord;
#endif

void main() {
#if SPRITESHEET && SPRITESHEETBLEND
    vec4 tex = mix(ConvertTexture0Format(texSample2D(g_Texture0, v_TexCoord.xy)),
                   ConvertTexture0Format(texSample2D(g_Texture0, v_TexCoord.zw)),
                   v_TexCoordBlend);
#else
    vec4 tex = ConvertTexture0Format(texSample2D(g_Texture0, v_TexCoord.xy));
#endif
    vec4 color = v_Color * tex;
    color.rgb *= g_Overbright;
#if CUTOUT
    color.a = smoothstep(g_CutoutStart, max(g_CutoutEnd, g_CutoutStart + 1.0e-5), color.a) * g_CutoutOpacity;
#endif
    gl_FragColor = color;
    PrepareNativeBlending(gl_FragColor);
}
