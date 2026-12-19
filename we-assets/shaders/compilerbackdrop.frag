
uniform float g_Alpha;

varying vec2 v_TexCoord;

void main() {
	// Measure the rectangle in pixels to keep circular corners and a one-pixel edge.
	vec2 halfSize = CAST2(0.5) / fwidth(v_TexCoord);
	float radius = halfSize.y * 0.25;
	vec2 delta = abs((v_TexCoord * 2.0 - 1.0) * halfSize) - halfSize + radius;
	float distance = length(max(delta, CAST2(0.0))) + min(max(delta.x, delta.y), 0.0) - radius;
	gl_FragColor = vec4(0, 0, 0, saturate(0.5 - distance) * g_Alpha);
}
