
uniform sampler2D g_Texture0; // {"material":"albedo"}
uniform vec4 g_Color4;

varying vec2 v_TexCoord;

#if MORPHING || SKINNING_ALPHA
varying float v_VertexAlpha;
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

	float opacity = texSample2D(g_Texture0, v_TexCoord).a * g_Color4.a;
#if MORPHING || SKINNING_ALPHA
	opacity *= v_VertexAlpha;
#endif

	if (opacity < 0.5)
		discard;
	gl_FragColor = CAST4(1.0);
}
