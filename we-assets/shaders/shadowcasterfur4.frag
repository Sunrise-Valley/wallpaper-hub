
#if GLSL
varying vec4 v_ShadowRect;
#endif

void main() {
#if GLSL
	if (gl_FragCoord.x < v_ShadowRect.x || gl_FragCoord.y < v_ShadowRect.y ||
		gl_FragCoord.x > v_ShadowRect.z || gl_FragCoord.y > v_ShadowRect.w)
		discard;
#endif
}
