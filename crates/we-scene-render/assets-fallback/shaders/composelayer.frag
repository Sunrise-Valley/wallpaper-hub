// Clean-room fallback compositing/passthrough layer fragment shader (MIT-NC).
uniform sampler2D g_Texture0;

#ifndef CLEARALPHA
#define CLEARALPHA 0
#endif

varying vec2 v_TexCoord;
varying vec3 v_ScreenCoord;

void main() {
    vec2 screenUv = v_ScreenCoord.xy / max(v_ScreenCoord.z, 1.0e-6) * 0.5 + 0.5;
    gl_FragColor = texSample2D(g_Texture0, screenUv);
#if CLEARALPHA == 1
    gl_FragColor.a = 0.0;
#endif
}
