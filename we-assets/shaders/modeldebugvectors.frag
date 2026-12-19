uniform mediump float g_Alpha;
uniform mediump vec3 g_Color;

void main() {
	gl_FragColor = vec4(g_Color, g_Alpha);
}
