// Clean-room fallback passthrough vertex shader (MIT-NC).
uniform mat4 g_ModelViewProjectionMatrix;
attribute vec3 a_Position;
attribute vec2 a_TexCoord;

varying vec2 v_TexCoord;

void main() {
    v_TexCoord = a_TexCoord;
#ifdef TRANSFORM
    gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix);
#else
    gl_Position = vec4(a_Position, 1.0);
#endif
}
