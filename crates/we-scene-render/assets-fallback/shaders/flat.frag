// Clean-room fallback solid-colour layer fragment shader (MIT-NC).
uniform vec3 g_Color;
uniform float g_Alpha;

varying vec2 v_TexCoord;

void main() {
    gl_FragColor = vec4(g_Color, g_Alpha);
}
