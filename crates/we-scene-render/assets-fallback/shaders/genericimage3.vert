// Clean-room fallback vertex shader for Wallpaper Hub (MIT-NC).
// API-compatible subset of the Wallpaper Engine generic image shaders.
uniform mat4 g_ModelViewProjectionMatrix;
uniform vec4 g_Texture0Rotation;
uniform vec2 g_Texture0Translation;

attribute vec3 a_Position;
attribute vec2 a_TexCoord;

varying vec2 v_TexCoord;

void main() {
#if SPRITESHEET
    v_TexCoord = g_Texture0Translation + a_TexCoord.x * g_Texture0Rotation.xy + a_TexCoord.y * g_Texture0Rotation.zw;
#else
    v_TexCoord = a_TexCoord;
#endif
    gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix);
}
