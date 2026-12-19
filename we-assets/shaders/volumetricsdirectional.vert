attribute vec3 a_Position;

varying vec4 v_ScreenPos;

void main() {
#if REVERSEDEPTH
	gl_Position = vec4(a_Position.xy, 1.0, 1.0);
#else
	gl_Position = vec4(a_Position.xy, 0.0, 1.0);
#endif
	v_ScreenPos = gl_Position;
}
