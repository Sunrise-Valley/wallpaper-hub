
// [COMBO] {"combo":"TINTMASKALPHA"}

#if NATIVEBLENDPREP == 2
uniform sampler2D g_Texture0; // {"material":"albedo"}
uniform float g_TintAlpha; // {"material":"alpha","default":1}

varying vec2 v_TexCoord;
#if VERTEXCOLOR
varying vec4 v_VertexColor;
#endif
#endif

#if GLSL
varying vec4 v_ShadowRect;
#endif

void main()
{
#if GLSL
	if (gl_FragCoord.x < v_ShadowRect.x || gl_FragCoord.y < v_ShadowRect.y ||
		gl_FragCoord.x > v_ShadowRect.z || gl_FragCoord.y > v_ShadowRect.w)
		discard;
#endif

#if NATIVEBLENDPREP == 2
	float alpha = texSample2D(g_Texture0, v_TexCoord).a;
#if VERTEXCOLOR
	alpha *= v_VertexColor.a;
#endif
#if TINTMASKALPHA
	alpha = 1.0;
#endif
	alpha *= g_TintAlpha;
	alpha = saturate((alpha - 0.5) / max(fwidth(alpha), 0.0001) + 0.5);
	gl_FragColor = vec4(1.0, 1.0, 1.0, alpha);
#if GLSL
	if (alpha < 0.5) discard;
#endif
#endif
}
