// Clean-room fallback vertex shader for Wallpaper Hub (MIT-NC).
uniform mat4 g_ModelViewProjectionMatrix;
uniform vec4 g_Texture1Resolution;

attribute vec3 a_Position;
attribute vec2 a_TexCoord;

varying vec2 v_TexCoord;
#if MASK
varying vec2 v_TexCoordMask;
#endif

void main() {
    gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix);
    v_TexCoord = a_TexCoord.xy;
#if MASK
    v_TexCoordMask = vec2(
        a_TexCoord.x * g_Texture1Resolution.z / max(g_Texture1Resolution.x, 1.0),
        a_TexCoord.y * g_Texture1Resolution.w / max(g_Texture1Resolution.y, 1.0));
#endif
}
