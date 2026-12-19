
#include "common.h"

#if SHADOW_PCSS_ENABLED && !defined(GRADIENT_SAMPLER)
#define SHADOW_PCSS_ACTIVE 1
#else
#define SHADOW_PCSS_ACTIVE 0
#endif

#define SHADOW_CASCADE_LAST_FADE_FRACTION 0.10

float CalculateLastShadowCascadeFade(vec2 projectedCoords)
{
	float cascadeEdge = max(abs(projectedCoords.x * 2.0 - 1.0), abs(projectedCoords.y * 2.0 - 1.0));
	float fadeFraction = max(SHADOW_CASCADE_LAST_FADE_FRACTION, 0.0);
	float fadeStart = 0.99 - fadeFraction;
	float fadeEnd = max(0.99, fadeStart + 0.0001);
	return smoothstep(fadeStart, fadeEnd, cascadeEdge);
}

vec3 FresnelSchlick(float lightTheta, vec3 baseReflectance)
{
	return baseReflectance + (1.0 - baseReflectance) * pow(max(1.0 - lightTheta, 0.001), 5.0);
}

vec3 PointSegmentDelta(vec3 pos, vec3 segmentA, vec3 segmentB)
{
	vec3 delta = segmentB - segmentA;
	float v = dot(delta, delta);
	if (v == 0.0)
		return segmentA - pos;
	return segmentA + saturate(dot(pos - segmentA, segmentB - segmentA) / v) * (segmentB - segmentA) - pos;
}

float Distribution_GGX(vec3 N, vec3 H, float roughness)
{
	float rSqr = roughness * roughness;
	float rSqr2 = rSqr * rSqr;
	float NH = max(dot(N, H), 0.0);
	float denominator = (NH * NH * (rSqr2 - 1.0) + 1.0);
	return rSqr2 / (M_PI * denominator * denominator);
}

float Schlick_GGX(float NV, float roughness)
{
	float roughnessBase = roughness + 1.0;
	float roughnessScaled = (roughnessBase * roughnessBase) / 8.0;
	return NV / (NV * (1.0 - roughnessScaled) + roughnessScaled);
}

float GeoSmith(vec3 N, vec3 V, vec3 L, float roughness)
{
	return Schlick_GGX(max(dot(N, V), 0.001), roughness) * Schlick_GGX(max(dot(N, L), 0.001), roughness);
}

#if LIGHTING
#if SHADERVERSION >= 70
uniform sampler2D g_TextureLightCookie;
#else
#define g_TextureLightCookie COOKIE_SAMPLER
#endif
#endif

#if LIGHTING && LIGHTS_SHADOW_MAPPING_QUALITY
#if SHADERVERSION >= 70
uniform sampler2DComparison g_TextureShadowAtlas;
uniform vec4 g_TextureShadowAtlasTexel;
#else
#define g_TextureShadowAtlas SHADOW_ATLAS_SAMPLER
#define g_TextureShadowAtlasTexel SHADOW_ATLAS_TEXEL
#endif

#if SHADOW_PCSS_ACTIVE
uniform sampler2D g_TextureShadowAtlasRaw;
#endif

float PerformFixedShadowMapping(vec3 projectedCoords)
{
	vec2 offsets = g_TextureShadowAtlasTexel.xy;

#if LIGHTS_SHADOW_MAPPING_QUALITY == 1
	return texSample2DCompare(g_TextureShadowAtlas, projectedCoords.xy, projectedCoords.z).r;
#else
	vec2 roundOffset = offsets * CAST2(0.81616);
	offsets *= CAST2(1.02323);
	return (
			texSample2DCompare(g_TextureShadowAtlas, projectedCoords.xy - roundOffset, projectedCoords.z).r +
			texSample2DCompare(g_TextureShadowAtlas, projectedCoords.xy + vec2(0, -offsets.y), projectedCoords.z).r +
			texSample2DCompare(g_TextureShadowAtlas, projectedCoords.xy + vec2(roundOffset.x, -roundOffset.y), projectedCoords.z).r +
			texSample2DCompare(g_TextureShadowAtlas, projectedCoords.xy + vec2(-offsets.x, 0), projectedCoords.z).r +
			texSample2DCompare(g_TextureShadowAtlas, projectedCoords.xy, projectedCoords.z).r +
			texSample2DCompare(g_TextureShadowAtlas, projectedCoords.xy + vec2(offsets.x, 0), projectedCoords.z).r +
			texSample2DCompare(g_TextureShadowAtlas, projectedCoords.xy + vec2(-roundOffset.x, roundOffset.y), projectedCoords.z).r +
			texSample2DCompare(g_TextureShadowAtlas, projectedCoords.xy + vec2(0, offsets.y), projectedCoords.z).r +
			texSample2DCompare(g_TextureShadowAtlas, projectedCoords.xy + roundOffset, projectedCoords.z).r
			)
			/ 9.0;
#endif
}

#if SHADOW_PCSS_ACTIVE
// DXShaderCompiler redirects only its temporary stage-one source to the Initial variants.
#define SHADOW_PCSS_STAGE(name) name

#if LIGHTS_SHADOW_MAPPING_QUALITY == 3
#define SHADOW_PCSS_MAX_RADIUS 12.0
#else
#define SHADOW_PCSS_MAX_RADIUS 24.0
#endif
#define SHADOW_PCSS_BASELINE_FILTER_RADIUS 1.0

// Adaptive eight-sample filter threshold in shadow-atlas texels.
#define SHADOW_PCSS_FILTER_8_MAX_RADIUS 4.0

// Keep the self-depth rejection close to floating point precision instead of using a fixed depth-space gap.
#define SHADOW_PCSS_BLOCKER_DEPTH_EPSILON_SCALE 0.00000025
#define SHADOW_PCSS_BLOCKER_DEPTH_EPSILON_MIN 0.0000000001

vec4 GetShadowAtlasBounds(vec4 atlasTransform)
{
	vec2 inset = g_TextureShadowAtlasTexel.xy;
	return vec4(atlasTransform.xy + inset, atlasTransform.xy + atlasTransform.zw - inset);
}

vec4 GetPointShadowAtlasBounds(vec2 atlasCoords, vec4 atlasTransform)
{
	vec2 faceSize = atlasTransform.zw * vec2(0.5, 0.3333);
	vec2 faceIndex = floor((atlasCoords - atlasTransform.xy) / faceSize);
	faceIndex = clamp(faceIndex, CAST2(0.0), vec2(1.0, 2.0));
	vec2 inset = g_TextureShadowAtlasTexel.xy;
	vec2 boundsMin = atlasTransform.xy + faceIndex * faceSize + inset;
	return vec4(boundsMin, boundsMin + faceSize - inset * CAST2(2.0));
}

vec2 GetPcssRadius(vec4 atlasBounds, float radiusScale)
{
	return min(g_TextureShadowAtlasTexel.xy * CAST2(SHADOW_PCSS_MAX_RADIUS * radiusScale),
		(atlasBounds.zw - atlasBounds.xy) * CAST2(0.25));
}

vec2 GetPcssFilterRadius(vec4 atlasBounds, float radiusScale)
{
	return GetPcssRadius(atlasBounds, radiusScale);
}

bool UsePcssBaselineShadowMapping(float radiusScale)
{
	return radiusScale * SHADOW_PCSS_MAX_RADIUS <= SHADOW_PCSS_BASELINE_FILTER_RADIUS;
}

float PerformPcssBaselineShadowMapping(vec3 projectedCoords, vec4 atlasBounds)
{
	vec2 offset = g_TextureShadowAtlasTexel.xy * CAST2(0.5);
	return (
		texSample2DCompare(g_TextureShadowAtlas, clamp(projectedCoords.xy - offset, atlasBounds.xy, atlasBounds.zw), projectedCoords.z).r +
		texSample2DCompare(g_TextureShadowAtlas, clamp(projectedCoords.xy + vec2(offset.x, -offset.y), atlasBounds.xy, atlasBounds.zw), projectedCoords.z).r +
		texSample2DCompare(g_TextureShadowAtlas, clamp(projectedCoords.xy + vec2(-offset.x, offset.y), atlasBounds.xy, atlasBounds.zw), projectedCoords.z).r +
		texSample2DCompare(g_TextureShadowAtlas, clamp(projectedCoords.xy + offset, atlasBounds.xy, atlasBounds.zw), projectedCoords.z).r
		) / 4.0;
}

vec2 CalculateShadowReceiverDepthGradient(vec3 projectedCoordsDx, vec3 projectedCoordsDy)
{
	float determinant = projectedCoordsDx.x * projectedCoordsDy.y - projectedCoordsDx.y * projectedCoordsDy.x;
	float inverseDeterminant = sign(determinant) / max(abs(determinant), 0.000000000001);
	return vec2(
		(projectedCoordsDx.z * projectedCoordsDy.y - projectedCoordsDy.z * projectedCoordsDx.y) * inverseDeterminant,
		(projectedCoordsDy.z * projectedCoordsDx.x - projectedCoordsDx.z * projectedCoordsDy.x) * inverseDeterminant);
}

float GetPcssTapReceiverDepth(float receiverDepth, vec2 receiverDepthGradient, vec2 offset)
{
	return receiverDepth + dot(receiverDepthGradient, offset);
}

float ShadowFilterHash(vec2 position)
{
	return frac(52.9829189 * frac(dot(position, vec2(0.06711056, 0.00583715))));
}

vec2 GetShadowFilterRotation(vec2 noisePosition)
{
	float angle = ShadowFilterHash(noisePosition) * M_PI * 2.0;
	return vec2(cos(angle), sin(angle));
}

vec2 SampleShadowBlocker(vec2 uv, vec2 offset, vec4 offsetBounds, float receiverDepth, vec2 receiverDepthGradient,
	bool clampSamples)
{
	if (clampSamples)
		offset = clamp(offset, offsetBounds.xy, offsetBounds.zw);

	vec2 sampleUv = uv + offset;
	receiverDepth = GetPcssTapReceiverDepth(receiverDepth, receiverDepthGradient, offset);
	float sampleDepth = texSample2DLod(g_TextureShadowAtlasRaw, sampleUv, 0.0).r;
	float blockerDepthEpsilon = max(abs(receiverDepth) * SHADOW_PCSS_BLOCKER_DEPTH_EPSILON_SCALE,
		SHADOW_PCSS_BLOCKER_DEPTH_EPSILON_MIN);
#if REVERSEDEPTH
	float blocker = step(receiverDepth + blockerDepthEpsilon, sampleDepth);
#else
	float blocker = step(sampleDepth, receiverDepth - blockerDepthEpsilon);
#endif
	return vec2(sampleDepth * blocker, blocker);
}

vec2 SamplePcssBlocker(vec2 uv, vec2 diskOffset, vec2 basisX, vec2 basisY, vec4 offsetBounds, float receiverDepth,
	vec2 receiverDepthGradient, bool clampSamples)
{
	return SampleShadowBlocker(uv, diskOffset.x * basisX + diskOffset.y * basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
}

vec2 FindShadowBlockers(vec2 uv, vec2 searchRadius, vec4 atlasBounds, float receiverDepth, vec2 rotation,
	vec2 receiverDepthGradient, out vec2 centerBlocker, bool clampSamples)
{
	vec4 offsetBounds = atlasBounds - uv.xyxy;
	vec2 basisX = rotation * searchRadius;
	vec2 basisY = vec2(-rotation.y, rotation.x) * searchRadius;

	// Keep the existing 16-tap blocker pattern and its exact-center depth safeguard.
	vec2 blockers = SamplePcssBlocker(uv, vec2(0.28633652, 0.46523051), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(-0.73589962, 0.30979003), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(0.62471055, 0.13122610), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(-0.10233273, 0.73196253), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(0.51415288, -0.69888179), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(-0.65340773, -0.56339701), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(-0.13427741, -0.55000956), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);

	// Keep the center blocker independent of receiver-plane extrapolation, including at atlas edges.
	centerBlocker = SamplePcssBlocker(uv, CAST2(0.0), basisX, basisY, offsetBounds, receiverDepth, CAST2(0.0), clampSamples);
	blockers += centerBlocker;

	blockers += SamplePcssBlocker(uv, vec2(0.22542458, -0.28203983), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(-0.37492577, 0.56106628), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(-0.41580619, -0.15951794), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(0.95594422, -0.13834484), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(-0.01110325, -0.85195403), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(-0.01168979, 0.33651771), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(-0.83326254, -0.13466218), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	blockers += SamplePcssBlocker(uv, vec2(0.53822193, 0.83174591), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	return blockers;
}

float SampleShadowFilter(vec2 uv, vec2 offset, vec4 offsetBounds, float receiverDepth, vec2 receiverDepthGradient,
	bool clampSamples)
{
	if (clampSamples)
		offset = clamp(offset, offsetBounds.xy, offsetBounds.zw);

	vec2 sampleUv = uv + offset;
	receiverDepth = GetPcssTapReceiverDepth(receiverDepth, receiverDepthGradient, offset);
	return texSample2DCompare(g_TextureShadowAtlas, sampleUv, receiverDepth).r;
}

float SamplePcssFilter(vec2 uv, vec2 diskOffset, vec2 basisX, vec2 basisY, vec4 offsetBounds, float receiverDepth,
	vec2 receiverDepthGradient, bool clampSamples)
{
	return SampleShadowFilter(uv, diskOffset.x * basisX + diskOffset.y * basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
}

float FilterPcssShadow(vec2 uv, vec2 filterRadius, vec4 atlasBounds, float receiverDepth, vec2 rotation,
	vec2 receiverDepthGradient, vec2 centerBlocker, bool clampSamples)
{
	vec4 offsetBounds = atlasBounds - uv.xyxy;
	vec2 basisX = rotation * filterRadius;
	vec2 basisY = vec2(-rotation.y, rotation.x) * filterRadius;

	// Use the small filter when plane extrapolation can cross the measured center blocker.
	if (centerBlocker.y > 0.5)
	{
#if REVERSEDEPTH
		float centerBlockerGap = centerBlocker.x - receiverDepth;
		vec2 lightDepthGradient = receiverDepthGradient;
#else
		float centerBlockerGap = receiverDepth - centerBlocker.x;
		vec2 lightDepthGradient = -receiverDepthGradient;
#endif

		// Conservatively bound the rotated sample pattern, including clamping at atlas edges.
		vec2 filterExtent = abs(basisX) + abs(basisY);
		float receiverDepthExcursion;
		if (clampSamples)
		{
			vec2 minOffset = clamp(-filterExtent, offsetBounds.xy, offsetBounds.zw);
			vec2 maxOffset = clamp(filterExtent, offsetBounds.xy, offsetBounds.zw);
			receiverDepthExcursion = dot(max(lightDepthGradient * minOffset, lightDepthGradient * maxOffset), CAST2(1.0));
		}
		else
		{
			receiverDepthExcursion = dot(abs(lightDepthGradient), filterExtent);
		}

		if (centerBlockerGap > 0.0 && receiverDepthExcursion >= centerBlockerGap)
			return PerformPcssBaselineShadowMapping(vec3(uv, receiverDepth), atlasBounds);
	}

	// Nested equal-weight disc offsets: patches/pcss-equal-v3.json.
	float shadow = SamplePcssFilter(uv, vec2(-0.32164269, -0.35554341), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(0.14229741, -0.80541915), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(0.44650256, -0.30404738), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(0.97716871, -0.14497676), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(0.39966290, 0.50836998), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(-0.46307404, 0.75782780), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(-0.14016273, 0.16868643), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(-0.77763429, 0.04540837), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);

	// Use the larger clamped radius in atlas texels, including anisotropic point faces.
	vec2 filterRadiusTexels = filterRadius * g_TextureShadowAtlasTexel.zw;
	float maxFilterRadius = max(filterRadiusTexels.x, filterRadiusTexels.y);
	if (maxFilterRadius <= SHADOW_PCSS_FILTER_8_MAX_RADIUS)
		return shadow / 8.0;

	shadow += SamplePcssFilter(uv, vec2(-0.72364875, -0.57113181), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(-0.23283128, -0.69954008), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(0.11958125, -0.39372167), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(0.68885031, 0.07787164), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(0.31590799, 0.08959840), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(0.29272225, 0.90806967), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(-0.02973319, 0.59508741), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);
	shadow += SamplePcssFilter(uv, vec2(-0.73531838, 0.43371221), basisX, basisY, offsetBounds, receiverDepth,
		receiverDepthGradient, clampSamples);

	return shadow / 16.0;
}

float LinearizeShadowDepth(float depth, vec4 projectionInfo)
{
	return abs((projectionInfo.y - depth * projectionInfo.w) / (depth * projectionInfo.z - projectionInfo.x));
}

// All taps lie within the unit disc, so rotation cannot exceed the axis radii, including anisotropic faces.
// The filter radius cannot exceed the search radius.
bool IsPcssFootprintInsideAtlas(vec2 uv, vec2 searchRadius, vec4 atlasBounds)
{
	vec2 margin = min(uv - atlasBounds.xy, atlasBounds.zw - uv);
	return margin.x >= searchRadius.x && margin.y >= searchRadius.y;
}

// Literal clamp choices at the dispatch below specialize every tap in the selected path.
float PerformPerspectivePcss(vec3 projectedCoords, vec4 atlasBounds, vec4 projectionInfo, float penumbra,
	vec2 receiverDepthGradient, vec2 rotation, vec2 searchRadius, bool clampSamples)
{
	vec2 centerBlocker;
	vec2 blockers = FindShadowBlockers(projectedCoords.xy, searchRadius, atlasBounds, projectedCoords.z,
		rotation, receiverDepthGradient, centerBlocker, clampSamples);
	if (blockers.y < 0.5)
		return 1.0;

	float receiverDistance = LinearizeShadowDepth(projectedCoords.z, projectionInfo);
	float blockerDistance = LinearizeShadowDepth(blockers.x / blockers.y, projectionInfo);
	float penumbraScale = saturate((receiverDistance - blockerDistance) / max(blockerDistance, 0.000001));
	float filterRadiusScale = penumbra * penumbraScale;
	if (UsePcssBaselineShadowMapping(filterRadiusScale))
		return PerformPcssBaselineShadowMapping(projectedCoords, atlasBounds);

	return FilterPcssShadow(projectedCoords.xy, GetPcssFilterRadius(atlasBounds, filterRadiusScale), atlasBounds,
		projectedCoords.z, rotation, receiverDepthGradient, centerBlocker, clampSamples);
}

float PerformPerspectivePcss(vec3 projectedCoords, vec4 atlasBounds, vec4 projectionInfo, float penumbra, vec2 screenNoisePosition,
	vec2 receiverDepthGradient)
{
	if (penumbra <= 0.0001)
		return PerformPcssBaselineShadowMapping(projectedCoords, atlasBounds);

	vec2 noisePosition = screenNoisePosition;
	vec2 rotation = GetShadowFilterRotation(noisePosition);
	vec2 searchRadius = GetPcssRadius(atlasBounds, penumbra);
	if (IsPcssFootprintInsideAtlas(projectedCoords.xy, searchRadius, atlasBounds))
		return PerformPerspectivePcss(projectedCoords, atlasBounds, projectionInfo, penumbra,
			receiverDepthGradient, rotation, searchRadius, false);

	return PerformPerspectivePcss(projectedCoords, atlasBounds, projectionInfo, penumbra,
		receiverDepthGradient, rotation, searchRadius, true);
}

float PerformDirectionalPcss(vec3 projectedCoords, vec4 atlasBounds, vec4 shadowParams,
	vec2 receiverDepthGradient, vec2 rotation, vec2 searchRadius, bool clampSamples)
{
	vec2 centerBlocker;
	vec2 blockers = FindShadowBlockers(projectedCoords.xy, searchRadius, atlasBounds, projectedCoords.z, rotation,
		receiverDepthGradient, centerBlocker, clampSamples);
	if (blockers.y < 0.5)
		return 1.0;

	float blockerDepth = blockers.x / blockers.y;
	float penumbraScale = saturate(abs(projectedCoords.z - blockerDepth) * shadowParams.y);
	float filterRadiusScale = shadowParams.x * penumbraScale;
	if (UsePcssBaselineShadowMapping(filterRadiusScale))
		return PerformPcssBaselineShadowMapping(projectedCoords, atlasBounds);

	return FilterPcssShadow(projectedCoords.xy, GetPcssFilterRadius(atlasBounds, filterRadiusScale), atlasBounds,
		projectedCoords.z, rotation, receiverDepthGradient, centerBlocker, clampSamples);
}

float PerformDirectionalPcss(vec3 projectedCoords, vec4 atlasBounds, vec4 shadowParams, vec2 screenNoisePosition,
	vec2 receiverDepthGradient)
{
	if (shadowParams.x <= 0.0001)
		return PerformPcssBaselineShadowMapping(projectedCoords, atlasBounds);

	vec2 noisePosition = screenNoisePosition;
	vec2 rotation = GetShadowFilterRotation(noisePosition);
	vec2 searchRadius = GetPcssRadius(atlasBounds, shadowParams.x);
	if (IsPcssFootprintInsideAtlas(projectedCoords.xy, searchRadius, atlasBounds))
		return PerformDirectionalPcss(projectedCoords, atlasBounds, shadowParams,
			receiverDepthGradient, rotation, searchRadius, false);

	return PerformDirectionalPcss(projectedCoords, atlasBounds, shadowParams,
		receiverDepthGradient, rotation, searchRadius, true);
}

// Keep PCSS inputs live for the stage-two swap with a bounded, visually negligible contribution.
#define SHADOW_PCSS_INITIAL_INPUT_WEIGHT 0.000001

float PerformPerspectivePcssInitial(vec3 projectedCoords, vec4 atlasBounds, vec4 projectionInfo, float penumbra,
	vec2 screenNoisePosition, vec2 receiverDepthGradient)
{
	float retainedInputs = texSample2DLod(g_TextureShadowAtlasRaw, screenNoisePosition + receiverDepthGradient + projectionInfo.xy,
		projectionInfo.z + projectionInfo.w + penumbra).r;
	return mix(PerformPcssBaselineShadowMapping(projectedCoords, atlasBounds), saturate(retainedInputs), SHADOW_PCSS_INITIAL_INPUT_WEIGHT);
}

float PerformDirectionalPcssInitial(vec3 projectedCoords, vec4 atlasBounds, vec4 shadowParams, vec2 screenNoisePosition,
	vec2 receiverDepthGradient)
{
	float retainedInputs = texSample2DLod(g_TextureShadowAtlasRaw, screenNoisePosition + receiverDepthGradient + shadowParams.xy,
		shadowParams.z + shadowParams.w).r;
	return mix(PerformPcssBaselineShadowMapping(projectedCoords, atlasBounds), saturate(retainedInputs), SHADOW_PCSS_INITIAL_INPUT_WEIGHT);
}
#endif

float PerformShadowMapping(vec3 projectedCoords, vec4 atlasTransform, vec4 projectionInfo, float penumbra, vec2 noisePosition,
	vec3 projectedCoordsDx, vec3 projectedCoordsDy)
{
	projectedCoords.xy *= atlasTransform.zw;
	projectedCoords.xy += atlasTransform.xy;
#if SHADOW_PCSS_ACTIVE
	projectedCoordsDx.xy *= atlasTransform.zw;
	projectedCoordsDy.xy *= atlasTransform.zw;
	vec2 receiverDepthGradient = CalculateShadowReceiverDepthGradient(projectedCoordsDx, projectedCoordsDy);
	return SHADOW_PCSS_STAGE(PerformPerspectivePcss)(projectedCoords, GetShadowAtlasBounds(atlasTransform), projectionInfo, penumbra, noisePosition,
		receiverDepthGradient);
#else
	return PerformFixedShadowMapping(projectedCoords);
#endif
}

float PerformDirectionalShadowMapping(vec3 projectedCoords, vec4 atlasTransform, vec4 shadowParams, vec2 noisePosition,
	vec3 projectedCoordsDx, vec3 projectedCoordsDy)
{
	projectedCoords.xy *= atlasTransform.zw;
	projectedCoords.xy += atlasTransform.xy;
#if SHADOW_PCSS_ACTIVE
	projectedCoordsDx.xy *= atlasTransform.zw;
	projectedCoordsDy.xy *= atlasTransform.zw;
	vec2 receiverDepthGradient = CalculateShadowReceiverDepthGradient(projectedCoordsDx, projectedCoordsDy);
	return SHADOW_PCSS_STAGE(PerformDirectionalPcss)(projectedCoords, GetShadowAtlasBounds(atlasTransform), shadowParams, noisePosition,
		receiverDepthGradient);
#else
	return PerformFixedShadowMapping(projectedCoords);
#endif
}

float PerformPointShadowMapping(vec4 shadowMapCoords, vec4 atlasTransform, vec4 projectionInfo, float penumbra, vec2 noisePosition,
	vec3 projectedCoordsDx, vec3 projectedCoordsDy)
{
#if SHADOW_PCSS_ACTIVE
	vec2 receiverDepthGradient = CalculateShadowReceiverDepthGradient(projectedCoordsDx, projectedCoordsDy);
	return SHADOW_PCSS_STAGE(PerformPerspectivePcss)(shadowMapCoords.xyz, GetPointShadowAtlasBounds(shadowMapCoords.xy, atlasTransform), projectionInfo,
		penumbra, noisePosition, receiverDepthGradient);
#else
	return PerformFixedShadowMapping(shadowMapCoords.xyz);
#endif
}
#endif

vec3 CalculateProjectedCoords(vec3 worldPos, mat4 shadowViewProjection)
{
	vec4 proj = mul(vec4(worldPos, 1.0), shadowViewProjection);
	proj.xyz /= proj.w;

	proj.xy = proj.xy * vec2(0.5, -0.5) + CAST2(0.5);

	// step(proj.w, 0.0) to identify behind projection
	proj.y = mix(proj.y, 2.0, step(proj.w, 0.0));

	return proj.xyz;
}

// Directional shadow projections are affine; transform derivatives without translation or perspective division.
vec3 CalculateDirectionalShadowProjectedDelta(vec3 worldDelta, mat4 shadowViewProjection)
{
	vec3 proj = mul(vec4(worldDelta, 0.0), shadowViewProjection).xyz;
	proj.xy *= vec2(0.5, -0.5);
	return proj;
}

// Directional cascade projections are affine; homogeneous W is 1 and is replaced by the coverage flag below.
vec4 CalculateProjectedCoordsCascades(vec3 worldPos, mat4 shadowViewProjection)
{
	vec4 proj = mul(vec4(worldPos, 1.0), shadowViewProjection);

	// Disable shadow outside bounds
#if REVERSEDEPTH
	proj.w = (abs(proj.x) >= 0.99 || abs(proj.y) >= 0.99 || proj.z <= 0.01) ? 1.0 : 0.0;
#else
	proj.w = (abs(proj.x) >= 0.99 || abs(proj.y) >= 0.99 || proj.z >= 0.99) ? 1.0 : 0.0;
#endif

	proj.xy = proj.xy * CAST2(0.5) + CAST2(0.5);
	proj.y = 1.0 - proj.y;

	return proj;
}

vec4 CalculateProjectedCoordsPoint(vec3 worldPos, vec3 lightOrigin, vec2 projectionScale, vec4 projectionInfo, vec4 atlasTransform)
{
	vec3 lightDelta = worldPos - lightOrigin;
	vec3 lightDeltaAbs = abs(lightDelta);
	vec2 viewportScale = vec2(0.5, 0.3333);
	vec2 viewportPointCompensation = projectionScale * vec2(0.5, -0.5);

	vec2 viewportOffset;
	vec2 viewportOffsetSteps = atlasTransform.zw * viewportScale;
	vec3 viewCoords;

	if (lightDeltaAbs.x >= lightDeltaAbs.y && lightDeltaAbs.x >= lightDeltaAbs.z)
	{
		if (lightDelta.x >= 0.0)
		{
			viewCoords = vec3(lightDelta.z, lightDelta.y, -lightDelta.x);
			viewportOffset = vec2(0.0, 0.0);
		}
		else
		{
			viewCoords = vec3(-lightDelta.z, lightDelta.y, lightDelta.x);
			viewportOffset = vec2(viewportOffsetSteps.x, 0.0);
		}
	}
	else if (lightDeltaAbs.y >= lightDeltaAbs.x && lightDeltaAbs.y >= lightDeltaAbs.z)
	{
		if (lightDelta.y >= 0.0)
		{
			viewCoords = vec3(lightDelta.x, lightDelta.z, -lightDelta.y);
			viewportOffset = vec2(0.0, viewportOffsetSteps.y);
		}
		else
		{
			viewCoords = vec3(lightDelta.x, -lightDelta.z, lightDelta.y);
			viewportOffset = vec2(viewportOffsetSteps.x, viewportOffsetSteps.y);
		}
	}
	else
	{
		if (lightDelta.z >= 0.0)
		{
			viewCoords = vec3(-lightDelta.x, lightDelta.y, -lightDelta.z);
			viewportOffset = vec2(0.0, viewportOffsetSteps.y * 2);
		}
		else
		{
			viewCoords = lightDelta;
			viewportOffset = vec2(viewportOffsetSteps.x, viewportOffsetSteps.y * 2);
		}
	}

	mat4 project = mat4(
		1, 0, 0, 0,
		0, 1, 0, 0,
		0, 0, projectionInfo.x, projectionInfo.z,
		0, 0, projectionInfo.y, projectionInfo.w
	);

	vec4 projectedCoords = mul(vec4(viewCoords, 1.0), project);
	projectedCoords.xyz /= projectedCoords.w;

	projectedCoords.xy = projectedCoords.xy	* viewportPointCompensation + CAST2(0.5);
	projectedCoords.y = mix(projectedCoords.y, 2.0, step(projectedCoords.w, 0.0));

	projectedCoords.xy *= atlasTransform.zw * viewportScale;
	projectedCoords.xy += atlasTransform.xy + viewportOffset;
	return projectedCoords;
}

// Share the material-adjusted normal factor between shadow eligibility and light evaluation.
float GetShadowLightNormalFactor(vec3 N, vec3 L)
{
	float dNL = dot(N, L);

#if DOUBLESIDEDLIGHTING
	dNL = abs(dNL);
#endif

#ifdef LIGHTING_NORMAL_FACTOR
	dNL = mix(dNL, 1.0, LIGHTING_NORMAL_FACTOR);
#endif

	return dNL;
}

// This overload receives a normalized light direction and the distance/factor already used for shadow eligibility.
vec3 ComputePBRLightShadow(vec3 N, vec3 L, vec3 V, vec3 albedo, vec3 lightColor,
	float radius, float exponent, vec3 specularTint, vec3 baseReflectance, float roughness, float metallic, float shadowFactor,
	float distance, float dNL)
{
	vec3 H = normalize(V + L);

	float falloff = saturate(1.0 - distance / radius);
	// Ensure x > 0 && y >= 0 to avoid undefined behavior
#if HLSL
	vec3 radiance = lightColor * pow(falloff + 1.17549435e-38, exponent);
#else
	float flt_min = 6.103515625e-5;
	vec3 radiance = lightColor * mix(0.0, pow(falloff + flt_min, exponent), step(0.0, falloff - flt_min));
#endif

	float NDF = shadowFactor * Distribution_GGX(N, H, roughness);
	float G = GeoSmith(N, V, L, roughness);
	vec3 F = FresnelSchlick(max(dot(H, V), 0.0), baseReflectance);
	vec3 numerator = NDF * G * F;

	vec3 diffuse = (1.0 - metallic) * (CAST3(1.0) - F);

#ifdef GRADIENT_SAMPLER
	vec3 NL = CAST3(max(min(shadowFactor, dNL) * 0.5 + 0.5, 0.0));
#if TEX4FORMAT == FORMAT_R8 || TEX4FORMAT == FORMAT_RG88
	NL = texSample2DLod(GRADIENT_SAMPLER, vec2(NL.x, 0.0), 0.0).rrr;
#else
	NL = texSample2DLod(GRADIENT_SAMPLER, vec2(NL.x, 0.0), 0.0).rgb;
#endif

#if RIMLIGHTING
	float rimTerm = 1.0 - max(dot(N, V), 0.0);
	rimTerm = shadowFactor * pow(rimTerm, RIM_LIGHTING_EXPONENT) * RIM_LIGHTING_AMOUNT * NL.x * step(0.001, lightColor.x + lightColor.y + lightColor.z);
	NL = max(NL, CAST3(rimTerm));
	metallic -= saturate(rimTerm);
#endif
	vec3 denominator = 4.0 * max(dot(N, V), 0.0) * NL;
	vec3 specular = numerator / max(denominator, CAST3(0.001));
#else
	float NL = max(dNL * shadowFactor, 0.0);

#if RIMLIGHTING
	float rimTerm = 1.0 - max(dot(N, V), 0.0);
	rimTerm = shadowFactor * pow(rimTerm, RIM_LIGHTING_EXPONENT) * RIM_LIGHTING_AMOUNT * NL * step(0.001, lightColor.x + lightColor.y + lightColor.z);
	NL = max(NL, rimTerm);
	metallic -= saturate(rimTerm);
#endif
	float denominator = 4.0 * max(dot(N, V), 0.0) * NL;
	vec3 specular = numerator / max(denominator, 0.001);
#endif

	return (diffuse * albedo / M_PI + specular * specularTint) * radiance * NL;
}

// L = worldToLightVector, N = normalVector, V = worldToViewVector
vec3 ComputePBRLightShadow(vec3 N, vec3 L, vec3 V, vec3 albedo, vec3 lightColor,
	float radius, float exponent, vec3 specularTint, vec3 baseReflectance, float roughness, float metallic, float shadowFactor)
{
	float distance = length(L);
	L = L / distance;
	float dNL = GetShadowLightNormalFactor(N, L);
	return ComputePBRLightShadow(N, L, V, albedo, lightColor, radius, exponent, specularTint, baseReflectance,
		roughness, metallic, shadowFactor, distance, dNL);
}

// L = worldToLightVector, N = normalVector, V = worldToViewVector
vec3 ComputePBRLightShadowInfinite(vec3 N, vec3 L, vec3 V, vec3 albedo, vec3 lightColor,
	vec3 specularTint, vec3 baseReflectance, float roughness, float metallic, float shadowFactor, float dNL)
{
	vec3 H = normalize(V + L);
	float NDF = shadowFactor * Distribution_GGX(N, H, roughness);
	float G = GeoSmith(N, V, L, roughness);
	vec3 F = FresnelSchlick(max(dot(H, V), 0.0), baseReflectance);
	vec3 numerator = NDF * G * F;

#ifdef GRADIENT_SAMPLER
	vec3 NL = CAST3(max(min(shadowFactor, dNL) * 0.5 + 0.5, 0.0));
#if TEX4FORMAT == FORMAT_R8 || TEX4FORMAT == FORMAT_RG88
	NL = texSample2DLod(GRADIENT_SAMPLER, vec2(NL.x, 0.0), 0.0).rrr;
#else
	NL = texSample2DLod(GRADIENT_SAMPLER, vec2(NL.x, 0.0), 0.0).rgb;
#endif

#if RIMLIGHTING
	float rimTerm = 1.0 - max(dot(N, V), 0.0);
	rimTerm = shadowFactor * pow(rimTerm, RIM_LIGHTING_EXPONENT) * RIM_LIGHTING_AMOUNT * NL.x * step(0.001, lightColor.x + lightColor.y + lightColor.z);
	NL = max(NL, CAST3(rimTerm));
	metallic -= saturate(rimTerm);
#endif
	vec3 denominator = 4.0 * max(dot(N, V), 0.0) * NL;
	vec3 specular = numerator / max(denominator, CAST3(0.001));
#else
	float NL = max(dNL * shadowFactor, 0.0);

#if RIMLIGHTING
	float rimTerm = 1.0 - max(dot(N, V), 0.0);
	rimTerm = shadowFactor * pow(rimTerm, RIM_LIGHTING_EXPONENT) * RIM_LIGHTING_AMOUNT * NL * step(0.001, lightColor.x + lightColor.y + lightColor.z);
	NL = max(NL, rimTerm);
	metallic -= saturate(rimTerm);
#endif
	float denominator = 4.0 * max(dot(N, V), 0.0) * NL;
	vec3 specular = numerator / max(denominator, 0.001);
#endif

	vec3 diffuse = (1.0 - metallic) * (CAST3(1.0) - F);
	return (diffuse * albedo / M_PI + specular * specularTint) * lightColor * NL;
}

vec3 ComputePBRLightShadowInfinite(vec3 N, vec3 L, vec3 V, vec3 albedo, vec3 lightColor,
	vec3 specularTint, vec3 baseReflectance, float roughness, float metallic, float shadowFactor)
{
	float dNL = GetShadowLightNormalFactor(N, L);
	return ComputePBRLightShadowInfinite(N, L, V, albedo, lightColor, specularTint, baseReflectance,
		roughness, metallic, shadowFactor, dNL);
}

vec3 CombineLighting(vec3 light, vec3 ambient)
{
#if HDR
	float lightLen = length(light);
	float overbright = (saturate(lightLen - 2.0) * 0.5) / max(0.01, lightLen);
	return saturate(ambient + light) + (light * overbright);
#else
	return ambient + light;
#endif
}

vec3 CombineLighting(vec3 light, vec3 baseAmbient, vec3 ambient)
{
#if HDR
	float lightLen = length(light);
	float overbright = (saturate(lightLen - 2.0) * 0.5) / max(0.01, lightLen);
	return max(baseAmbient, saturate(ambient + light)) + (light * overbright);
#else
	return max(baseAmbient, ambient + light);
#endif
}
