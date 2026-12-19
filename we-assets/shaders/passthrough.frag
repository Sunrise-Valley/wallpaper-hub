
varying vec2 v_TexCoord;

uniform sampler2D g_Texture0;

#if UNPREMULTIPLY
uniform vec4 g_Color4;
#endif

void main() {
	gl_FragColor = texSample2D(g_Texture0, v_TexCoord);

#if UNPREMULTIPLY
	gl_FragColor.rgb /= max(gl_FragColor.a, 0.000001);
	gl_FragColor.a *= g_Color4.a;
#endif
}
