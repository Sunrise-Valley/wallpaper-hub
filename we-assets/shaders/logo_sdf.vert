uniform mat4 g_ModelViewProjectionMatrix;
uniform float g_Time;

attribute vec3 a_Position;
attribute vec2 a_TexCoord;

varying vec2 v_TexCoord;
varying vec2 v_LogoRotation;

void main() {
	gl_Position = mul(vec4(a_Position, 1.0), g_ModelViewProjectionMatrix);
	v_TexCoord = a_TexCoord;

	// The Lottie loop advances one tooth (45 degrees) every half second.
	float angle = frac(g_Time * 2.0) * 0.78539816339;
	v_LogoRotation = vec2(cos(angle), sin(angle));
}
