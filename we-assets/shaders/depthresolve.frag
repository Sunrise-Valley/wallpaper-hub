
varying vec2 v_TexCoord;

uniform sampler2DBackBuffer g_Texture0;
uniform vec4 g_Texture0Resolution;

void main() {
	gl_FragColor = vec4(texSample2DBackBuffer(g_Texture0, v_TexCoord, g_Texture0Resolution.xy).r, 0.0, 0.0, 1.0);
}
