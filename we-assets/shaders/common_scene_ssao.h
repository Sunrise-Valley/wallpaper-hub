#if SCENESSAO && LIGHTING

uniform sampler2D g_TextureSSAO;
uniform vec4 g_TextureSSAOTexel; // AO dimensions and stride in full-resolution depth pixels.
uniform vec2 g_TexelSize;

float SampleSceneAmbientVisibility(vec3 screenPos)
{
	if (g_TextureSSAOTexel.x == 0.0)
		return 1.0;

	// Reconstruct the same snapped depth pixels used by the AO pass, including fractional strides.
	vec2 uv = ClipSpaceToScreenSpace(screenPos);
	vec2 pixel = uv / g_TexelSize - 0.5;
	vec2 stride = g_TextureSSAOTexel.zw;
	vec2 aoSize = g_TextureSSAOTexel.xy;
	// Last grid point whose rounded depth pixel is at or before this fragment.
	vec2 base = clamp(ceil((floor(pixel) + 0.5) / stride) - 1.0, CAST2(0.0), aoSize - 2.0);
	vec2 basePixel = floor(base * stride + 0.5);
	vec2 nextPixel = floor((base + 1.0) * stride + 0.5);
	vec2 offset = pixel - basePixel;
	vec2 fraction = saturate(offset / (nextPixel - basePixel));
	vec2 texel = 1.0 / aoSize;
	vec2 baseUV = (base + 0.5) * texel;
	vec2 s00 = texSample2DLod(g_TextureSSAO, baseUV, 0.0).rg;
	vec2 s10 = texSample2DLod(g_TextureSSAO, baseUV + vec2(texel.x, 0.0), 0.0).rg;
	vec2 s01 = texSample2DLod(g_TextureSSAO, baseUV + vec2(0.0, texel.y), 0.0).rg;
	vec2 s11 = texSample2DLod(g_TextureSSAO, baseUV + texel, 0.0).rg;

	// Reciprocal clip W varies linearly across a triangle. Predict it at each AO sample.
	float inverseDepth = 1.0 / screenPos.z;
	vec2 slope = vec2(ddx(inverseDepth), ddy(inverseDepth));
#if GLSL
	slope.y = -slope.y; // ddy uses top-down coordinates, but the GL framebuffer UV is bottom-up.
#endif

	// A resolved MSAA depth can come from anywhere within the full-resolution pixel.
	float subpixelTolerance = 0.5 * (abs(slope.x) + abs(slope.y));
	float baseInverseDepth = inverseDepth - dot(slope, offset);
	slope *= nextPixel - basePixel;
	vec4 expectedInverseDepth = baseInverseDepth + vec4(0.0, slope.x, slope.y, slope.x + slope.y);
	vec4 depth = vec4(s00.y, s10.y, s01.y, s11.y);
	depth *= depth;

	// One part in a thousand covers FP16 rounding of sqrt(depth). Empty samples have unit error.
	vec4 depthError = abs(depth * expectedInverseDepth - 1.0) - depth * subpixelTolerance;
	vec4 weights = vec4(1.0 - fraction.x, fraction.x, 1.0 - fraction.x, fraction.x) *
		vec4(1.0 - fraction.y, 1.0 - fraction.y, fraction.y, fraction.y);
	weights *= saturate(2.0 - 1000.0 * depthError);
	float weightSum = dot(weights, CAST4(1.0));
	return weightSum > 0.0 ? dot(vec4(s00.x, s10.x, s01.x, s11.x), weights) / weightSum : 1.0;
}

// Keep reflection and the stock HDR emissive boost based on their original lighting.
vec3 SceneAmbientLightLoss(vec3 screenPos, vec3 light, vec3 ambient, float brightness)
{
	float visibility = SampleSceneAmbientVisibility(screenPos);
#if HDR
	return (saturate(light + ambient) - saturate(light + ambient * visibility)) * brightness;
#else
	return ambient * (1.0 - visibility);
#endif
}
#endif
