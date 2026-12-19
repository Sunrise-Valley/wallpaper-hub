#if NATIVEBLENDPREP == 2
uniform sampler2D g_Texture0; // {"material":"albedo"}

varying vec2 v_TexCoord;
#endif

#if GLSL
varying vec4 v_ShadowRect;
#endif

void main() {
#if GLSL
	if (gl_FragCoord.x < v_ShadowRect.x || gl_FragCoord.y < v_ShadowRect.y ||
		gl_FragCoord.x > v_ShadowRect.z || gl_FragCoord.y > v_ShadowRect.w)
		discard;
#endif
#if NATIVEBLENDPREP == 2
	vec4 albedo = texSample2D(g_Texture0, v_TexCoord.xy);
	albedo.a = (albedo.a - 0.5) / max(fwidth(albedo.a - 0.9), 0.0001) + 0.5;
	gl_FragColor = albedo;
#if GLSL
	if (gl_FragColor.a < 0.5) discard;
#endif
#endif
}
