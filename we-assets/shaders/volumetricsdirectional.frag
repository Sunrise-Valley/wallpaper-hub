// [COMBO] {"material":"ui_editor_properties_fog","combo":"FOG","default":1}
// [COMBO] {"combo":"LIGHTING","default":1}

#define VOLUMETRICS_DIRECTIONAL_EXTINCTION_PER_UNIT 0.03
#define VOLUMETRICS_DIRECTIONAL_SHADOW_CONTRAST 1.5

#include "common_fog.h"
#include "common_volumetrics.h"

uniform mat4 g_EffectModelMatrix;
uniform sampler2D g_Texture1; // {"hidden":true,"default":"_rt_volumetricsBack"}
uniform vec4 g_RenderVar0;
uniform vec4 g_RenderVar1;

#if SHADOW
uniform sampler2DComparison g_Texture0; // {"hidden":true,"default":"_rt_shadowAtlas"}
uniform mat4 g_LFeature_ShadowProjection[3];
uniform vec4 g_LFeature_ShadowProjectionTransform[3];
#endif

#define VAR_COLOR (g_RenderVar0.xyz)
#define VAR_THICKNESS (g_RenderVar0.w)
#define VAR_DISTANCE (g_RenderVar1.x)
#define VAR_SHADOW_ENABLED (g_RenderVar1.y)

varying vec4 v_ScreenPos;

#if FOG_DIST || FOG_HEIGHT
uniform vec3 g_EyePosition;
#endif

float hash12(vec2 p)
{
	vec3 p3 = frac(vec3(p.xyx) * 43758.5453);
	p3 += CAST3(dot(p3, p3.yzx + 19.19));
	return frac((p3.x + p3.y) * p3.z);
}

#if SHADOW
vec4 CalculateDirectionalShadowCoords(vec3 worldPos, mat4 shadowViewProjection)
{
	vec4 proj = mul(vec4(worldPos, 1.0), shadowViewProjection);
	proj.xyz /= proj.w;

#if REVERSEDEPTH
	proj.w = step(1.0, dot(CAST3(1.0), vec3(step(0.99, abs(proj.xy)), step(proj.z, 0.01))));
#else
	proj.w = step(1.0, dot(CAST3(1.0), vec3(step(0.99, abs(proj.xy)), step(0.99, proj.z))));
#endif

	proj.xy = proj.xy * CAST2(0.5) + CAST2(0.5);
	proj.y = 1.0 - proj.y;
	return proj;
}

float SampleDirectionalShadow(vec4 projectedCoords, vec4 atlasTransform)
{
	projectedCoords.xy *= atlasTransform.zw;
	projectedCoords.xy += atlasTransform.xy;
	return texSample2DCompare(g_Texture0, projectedCoords.xy, projectedCoords.z).r;
}

float CalculateDirectionalShadow(vec3 worldPos)
{
	vec4 projected0 = CalculateDirectionalShadowCoords(worldPos, g_LFeature_ShadowProjection[0]);
	if (projected0.w < 0.5)
	{
		float shadow = SampleDirectionalShadow(projected0, g_LFeature_ShadowProjectionTransform[0]);
		float cascadeEdge = max(abs(projected0.x * 2.0 - 1.0), abs(projected0.y * 2.0 - 1.0));
		if (cascadeEdge > 0.8)
		{
			vec4 projected1 = CalculateDirectionalShadowCoords(worldPos, g_LFeature_ShadowProjection[1]);
			if (projected1.w < 0.5)
			{
				float nextShadow = SampleDirectionalShadow(projected1, g_LFeature_ShadowProjectionTransform[1]);
				shadow = mix(shadow, nextShadow, smoothstep(0.8, 0.99, cascadeEdge));
			}
		}

		return shadow;
	}

	vec4 projected1 = CalculateDirectionalShadowCoords(worldPos, g_LFeature_ShadowProjection[1]);
	if (projected1.w < 0.5)
	{
		float shadow = SampleDirectionalShadow(projected1, g_LFeature_ShadowProjectionTransform[1]);
		float cascadeEdge = max(abs(projected1.x * 2.0 - 1.0), abs(projected1.y * 2.0 - 1.0));
		if (cascadeEdge > 0.8)
		{
			vec4 projected2 = CalculateDirectionalShadowCoords(worldPos, g_LFeature_ShadowProjection[2]);
			if (projected2.w < 0.5)
			{
				float nextShadow = SampleDirectionalShadow(projected2, g_LFeature_ShadowProjectionTransform[2]);
				shadow = mix(shadow, nextShadow, smoothstep(0.8, 0.99, cascadeEdge));
			}
		}

		return shadow;
	}

	vec4 projected2 = CalculateDirectionalShadowCoords(worldPos, g_LFeature_ShadowProjection[2]);
	if (projected2.w < 0.5)
		return SampleDirectionalShadow(projected2, g_LFeature_ShadowProjectionTransform[2]);

	return 1.0;
}
#endif

void main() {
	vec3 screenUVDepth = v_ScreenPos.xyz / v_ScreenPos.w;
	vec2 screenUV = screenUVDepth.xy * vec2(0.5, -0.5) + vec2(0.5, 0.5);
	float backDepth = texSample2D(g_Texture1, screenUV).r;

	vec4 worldStart4 = mul(vec4(screenUVDepth, 1.0), g_EffectModelMatrix);
	vec4 worldEnd4 = mul(vec4(screenUVDepth.xy, backDepth, 1.0), g_EffectModelMatrix);
	vec3 worldStart = worldStart4.xyz / worldStart4.w;
	vec3 worldEnd = worldEnd4.xyz / worldEnd4.w;
	vec3 worldRay = worldEnd - worldStart;
	float worldRayLength = length(worldRay);
	float maxDistance = max(VAR_DISTANCE, 0.0001);
	float rayLength = min(worldRayLength, maxDistance);
	vec3 rayDirection = worldRay / max(worldRayLength, 0.0001);

#if SHADOW
#if QUALITY == 4
	const float sampleCount = 48.0;
#elif QUALITY == 3
	const float sampleCount = 32.0;
#elif QUALITY == 2
	const float sampleCount = 24.0;
#else
	const float sampleCount = 12.0;
#endif
#else
#if QUALITY == 4
	const float sampleCount = 4.0;
#elif QUALITY == 3
	const float sampleCount = 3.0;
#elif QUALITY == 2
	const float sampleCount = 2.0;
#else
	const float sampleCount = 2.0;
#endif
#endif

	vec3 worldStep = rayDirection * (rayLength / (sampleCount + 1.0));
	worldStart += worldStep * hash12(screenUV);
	float lightFactor = 0.0;
	float unshadowedFactor = 0.0;

#if SHADOW
	HINT_LOOP
#endif
	for (uint s = 0u; s < sampleCount; ++s)
	{
		worldStart += worldStep;
#if SHADOW
		float lightSample = 1.0;
		if (VAR_SHADOW_ENABLED > 0.5)
			lightSample = CalculateDirectionalShadow(worldStart);
#else
		float lightSample = 1.0;
#endif

		float mediumVisibility = 1.0;
#if FOG_HEIGHT || FOG_DIST
		vec3 viewDir = g_EyePosition - worldStart;
		vec2 fogPixelState = CalculateFogPixelState(length(viewDir), worldStart.y);
		mediumVisibility = ApplyFogAlpha(1.0, fogPixelState);
#endif
		lightFactor += lightSample * mediumVisibility;
		unshadowedFactor += mediumVisibility;
	}

	float shadowVisibility = lightFactor / max(unshadowedFactor, 0.0001);
	shadowVisibility = pow(saturate(shadowVisibility), VOLUMETRICS_DIRECTIONAL_SHADOW_CONTRAST);
	lightFactor = shadowVisibility * (unshadowedFactor / sampleCount);

	float opticalDistance = rayLength * VOLUMETRICS_DIRECTIONAL_EXTINCTION_PER_UNIT;
	float scattering = CalculateVolumetricsScattering(VAR_THICKNESS, opticalDistance);
	gl_FragColor.rgb = scattering * lightFactor * VAR_COLOR;
	gl_FragColor.a = 1.0;
}
