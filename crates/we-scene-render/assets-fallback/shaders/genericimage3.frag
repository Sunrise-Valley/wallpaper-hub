// Clean-room fallback fragment shader for Wallpaper Hub (MIT-NC).
uniform sampler2D g_Texture0;

#ifndef VERSION
uniform float g_Brightness;
uniform float g_UserAlpha;
#else
uniform vec4 g_Color4;
#endif

varying vec2 v_TexCoord;

void main() {
    vec4 color = texSample2D(g_Texture0, v_TexCoord.xy);
#ifndef VERSION
    color.rgb *= g_Brightness;
    color.a *= g_UserAlpha;
#else
    color *= g_Color4;
#endif
    gl_FragColor = color;
}
