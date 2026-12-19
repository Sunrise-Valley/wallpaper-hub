// [COMBO] {"combo":"SSAOQUALITY","default":2}

varying vec2 v_TexCoord;
uniform sampler2D g_Texture0;
uniform vec4 g_Texture0Resolution;

#if SSAOBLUR

// Use the shallower consistent slope. A depth step on one side should not tilt the filter across a silhouette.
float EstimateDepthSlope(float minusDepth, float centerDepth, float plusDepth)
{
	float left = centerDepth - minusDepth;
	float right = plusDepth - centerDepth;
	if (minusDepth <= 0.0 || plusDepth <= 0.0 || left * right <= 0.0)
		return 0.0;

	return sign(left) * min(abs(left), abs(right));
}

vec2 WeightedVisibility(vec2 tap, float expectedDepth, float inverseTolerance)
{
	// G contains sqrt(view depth) in FP16. Allow one rounding step before fading the weight to zero.
	float weight = tap.y > 0.0 ? saturate(2.0 - abs(tap.y - expectedDepth) * inverseTolerance) : 0.0;
	return vec2(tap.x * weight, weight);
}

vec2 FilterCardinalTaps(vec2 innerTap, vec2 outerUV, float centerDepth, float depthStep, float inverseTolerance)
{
	vec2 inner = WeightedVisibility(innerTap, centerDepth + depthStep, inverseTolerance);
	vec2 outerTap = texSample2DLod(g_Texture0, outerUV, 0.0).rg;
	vec2 outer = WeightedVisibility(outerTap, centerDepth + 2.0 * depthStep, inverseTolerance);

	// Reject the outer tap if the intervening depth crosses a silhouette.
	return 3.0 * inner + inner.y * outer;
}

vec2 FilterAmbientVisibility(vec2 uv)
{
	vec2 center = texSample2DLod(g_Texture0, uv, 0.0).rg;
	if (center.y <= 0.0)
		return center;

	vec2 texel = 1.0 / g_Texture0Resolution.xy;
	vec2 left = texSample2DLod(g_Texture0, uv - vec2(texel.x, 0.0), 0.0).rg;
	vec2 right = texSample2DLod(g_Texture0, uv + vec2(texel.x, 0.0), 0.0).rg;
	vec2 up = texSample2DLod(g_Texture0, uv - vec2(0.0, texel.y), 0.0).rg;
	vec2 down = texSample2DLod(g_Texture0, uv + vec2(0.0, texel.y), 0.0).rg;
	vec2 slope = vec2(EstimateDepthSlope(left.y, center.y, right.y), EstimateDepthSlope(up.y, center.y, down.y));
	float inverseTolerance = 1000.0 / center.y;

	// A 13-tap diamond. Normalize only the visibility, keeping the center depth for upsampling.
	vec2 outerStep = 2.0 * texel;
	vec2 sum = vec2(center.x, 1.0) * 4.0;
	sum += FilterCardinalTaps(left, uv - vec2(outerStep.x, 0.0), center.y, -slope.x, inverseTolerance);
	sum += FilterCardinalTaps(right, uv + vec2(outerStep.x, 0.0), center.y, slope.x, inverseTolerance);
	sum += FilterCardinalTaps(up, uv - vec2(0.0, outerStep.y), center.y, -slope.y, inverseTolerance);
	sum += FilterCardinalTaps(down, uv + vec2(0.0, outerStep.y), center.y, slope.y, inverseTolerance);
	for (int y = -1; y <= 1; y += 2)
	{
		for (int x = -1; x <= 1; x += 2)
		{
			vec2 offset = vec2(float(x), float(y));
			vec2 tap = texSample2DLod(g_Texture0, uv + offset * texel, 0.0).rg;
			sum += 2.0 * WeightedVisibility(tap, center.y + dot(slope, offset), inverseTolerance);
		}
	}

	return vec2(sum.x / sum.y, center.y);
}

#else

#include "common_depth.h"

uniform vec4 g_RenderVar0; // Projection scale (P00, P11) and offset (P20, P21).
uniform vec4 g_RenderVar1; // AO dimensions and stride in full-resolution depth pixels.
uniform float g_Radius; // {"material":"radius","default":1}

#if SSAOQUALITY >= 4
#if HLSL
uniform sampler2DBackBuffer g_Texture1;
#else
uniform sampler2D g_Texture1;
#endif
uniform vec3 g_ViewRight;
uniform vec3 g_ViewUp;
uniform vec3 g_ViewForward;
#endif

#if SSAOQUALITY >= 4
#define SSAO_SLICES 6
#define SSAO_STEPS 6
#elif SSAOQUALITY == 3
#define SSAO_SLICES 4
#define SSAO_STEPS 5
#else
#define SSAO_SLICES 3
#define SSAO_STEPS 4
#endif

float ReadEyeDepth(vec2 uv)
{
	if (uv.x < 0.0 || uv.y < 0.0 || uv.x > 1.0 || uv.y > 1.0)
		return 0.0;

	float rawDepth = texSample2DLod(g_Texture0, uv, 0.0).r;
#if REVERSEDEPTH
	if (rawDepth <= 0.0)
#else
	if (rawDepth >= 1.0)
#endif
		return 0.0;

	return LinearizeSceneDepth(rawDepth);
}

// Use the closer neighbor on each axis to avoid taking normals across depth edges.
vec3 SurfaceDerivative(vec2 uv, vec2 uvStep, vec2 rayStep, vec3 ray, float depth)
{
	float positive = ReadEyeDepth(uv + uvStep);
	float negative = ReadEyeDepth(uv - uvStep);
	bool useNegative = negative > 0.0 && (positive <= 0.0 || abs(negative - depth) < abs(positive - depth));
	float neighbor = useNegative ? negative : positive;
	if (neighbor <= 0.0)
		neighbor = depth;

	return ray * ((neighbor - depth) * (useNegative ? -1.0 : 1.0)) + vec3(rayStep * neighbor, 0.0);
}

// Raise the horizon above the surface tangent only for geometry inside the world-space radius.
float SampleHorizon(vec2 uv, vec2 offset, vec2 texel, vec2 rayStep, vec3 ray, vec3 viewDirection, vec3 normal,
	float depth, float inverseRadiusSquared, float tangentCosine)
{
	float tapDepth = ReadEyeDepth(uv + offset * texel);
	if (tapDepth <= 0.0)
		return tangentCosine;

	vec3 delta = ray * (tapDepth - depth) + vec3(offset * rayStep * tapDepth, 0.0);
	float distanceSquared = dot(delta, delta);
	float tapDistance = sqrt(max(distanceSquared, 0.00000001));
	if (dot(delta, normal) <= 0.02 * tapDistance)
		return tangentCosine;

	float weight = saturate(1.0 - distanceSquared * inverseRadiusSquared);
	float cosine = dot(delta, viewDirection) / tapDistance;
	return mix(tangentCosine, cosine - 0.03, weight);
}

vec2 CalculateAmbientVisibility(vec2 texCoord)
{
	vec2 texel = 1.0 / g_Texture0Resolution.xy;
	// Snap each AO sample to a full-resolution depth pixel, also used by the forward upsampler.
	vec2 aoPixel = floor(texCoord * g_RenderVar1.xy);
	vec2 pixel = floor(aoPixel * g_RenderVar1.zw + 0.5);
	vec2 uv = (pixel + 0.5) * texel;
	float depth = ReadEyeDepth(uv);
	if (depth <= 0.0)
		return vec2(1.0, 0.0);

	vec2 uvToView = 2.0 / g_RenderVar0.xy;
#if HLSL
	uvToView.y = -uvToView.y;
#endif
	vec2 rayStep = texel * uvToView;
	vec3 ray = vec3((uv - 0.5) * uvToView + g_RenderVar0.zw / g_RenderVar0.xy, -1.0);
	float rayLength = length(ray);
	float minPixelStep = min(abs(rayStep.x), abs(rayStep.y));

	// Fade out as the world-space radius becomes too small to resolve in the depth buffer.
	float footprint = g_Radius * (rayLength + minPixelStep) / (depth * minPixelStep);
	if (footprint <= 1.0)
		return vec2(1.0, sqrt(depth));

	vec3 viewDirection = -ray / rayLength;

	// Reject occluders against the actual depth surface, so smooth normals cannot shadow their own polygon.
	vec3 dx = SurfaceDerivative(uv, vec2(texel.x, 0.0), vec2(rayStep.x, 0.0), ray, depth);
	vec3 dy = SurfaceDerivative(uv, vec2(0.0, texel.y), vec2(0.0, rayStep.y), ray, depth);
	vec3 geometricNormal = cross(dx, dy);
	geometricNormal *= (dot(geometricNormal, viewDirection) < 0.0 ? -1.0 : 1.0) / max(length(geometricNormal), 0.00000001);

	vec3 normal = geometricNormal;
#if SSAOQUALITY >= 4
#if HLSL
	vec2 encodedNormal = texSample2DBackBuffer(g_Texture1, uv, g_Texture0Resolution.xy).rg;
#else
	vec2 encodedNormal = texSample2DLod(g_Texture1, uv, 0.0).rg;
#endif
	if (encodedNormal.x > 0.0 && encodedNormal.y > 0.0)
	{
		// Decode the world-space octahedral normal; RG8 zero is reserved for depth-only occluders.
		vec2 oct = encodedNormal * (255.0 / 127.0) - (128.0 / 127.0);
		vec3 worldNormal = vec3(oct, 1.0 - abs(oct.x) - abs(oct.y));
		worldNormal.xy -= (step(CAST2(0.0), worldNormal.xy) * 2.0 - 1.0) * saturate(-worldNormal.z);
		normal = vec3(dot(worldNormal, g_ViewRight), dot(worldNormal, g_ViewUp), -dot(worldNormal, g_ViewForward));

		// Match the visible face, then keep the smooth tangent continuous as it crosses a grazing view.
		normal *= dot(normal, geometricNormal) < 0.0 ? -1.0 : 1.0;
		normal -= viewDirection * min(dot(normal, viewDirection), 0.0);
		normal /= max(length(normal), 0.00000001);
	}
#endif

	// Interleave slice angles and tap distances across neighboring AO texels so the blur combines different samples.
	vec2 samplePhase = frac(52.9829189 * frac(aoPixel * 0.06711056 + vec2(aoPixel.y, -aoPixel.x) * 0.00583715));
	float viewportDiagonal = length(g_Texture0Resolution.xy);
	float sliceAngle = 3.14159265 / float(SSAO_SLICES);
	float inverseRadiusSquared = 1.0 / max(g_Radius * g_Radius, 0.00000001);
	float visible = 0.0;
	float unoccluded = 0.0;
	for (int slice = 0; slice < SSAO_SLICES; ++slice)
	{
		float angle = (float(slice) + samplePhase.x) * sliceAngle;
		vec2 direction = vec2(cos(angle), sin(angle));
		vec3 viewStep = vec3(direction * rayStep, 0.0);
		float radiusPixels = min(g_Radius / (depth * length(viewStep)), viewportDiagonal);
		vec3 tangent = normalize(viewStep - viewDirection * dot(viewStep, viewDirection));
		vec2 projectedNormal = vec2(dot(normal, viewDirection), dot(normal, tangent));
		float normalAngle = atan2(projectedNormal.y, max(projectedNormal.x, 0.000001));
		float tangentCosine = projectedNormal.y / max(length(projectedNormal), 0.000001);
		vec2 horizons = vec2(-tangentCosine, tangentCosine);
		float phase = frac(samplePhase.y + float(slice) * 0.618034);
		for (int tap = 0; tap < SSAO_STEPS; ++tap)
		{
			float fraction = (float(tap) + phase) / float(SSAO_STEPS);
			vec2 offset = floor(direction * max(1.0, radiusPixels * fraction * fraction) + 0.5);
			horizons.x = max(horizons.x, SampleHorizon(uv, offset, texel, rayStep, ray, viewDirection, geometricNormal,
				depth, inverseRadiusSquared, -tangentCosine));
			horizons.y = max(horizons.y, SampleHorizon(uv, -offset, texel, rayStep, ray, viewDirection, geometricNormal,
				depth, inverseRadiusSquared, tangentCosine));
		}

		// Integrate the cosine-weighted visible arc on both sides of the view ray.
		horizons = clamp(horizons, -1.0, 1.0);
		vec2 sineSquared = 1.0 - horizons * horizons;
		vec2 arcs = acos(horizons) - horizons * sqrt(sineSquared);
		visible += 0.5 * (projectedNormal.x * (sineSquared.x + sineSquared.y) + projectedNormal.y * (arcs.x - arcs.y));
		unoccluded += projectedNormal.x + normalAngle * projectedNormal.y;
	}

	float visibility = unoccluded > 0.000001 ? saturate(visible / unoccluded) : 1.0;
	return vec2(mix(1.0, visibility, smoothstep(1.0, 2.0, footprint)), sqrt(depth));
}

#endif

void main()
{
#if SSAOBLUR
	vec2 ao = FilterAmbientVisibility(v_TexCoord);
#else
	vec2 ao = CalculateAmbientVisibility(v_TexCoord);
#endif
	gl_FragColor = vec4(ao, 0.0, 1.0);
}
