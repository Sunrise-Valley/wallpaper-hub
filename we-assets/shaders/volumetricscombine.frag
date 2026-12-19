// [COMBO] {"combo":"DEPTHAWARE","default":1}

#define VOLUMETRICS_DEPTH_AWARE_UPSCALE DEPTHAWARE
#define VOLUMETRICS_COMBINE_OPACITY_SCALE 1.0

#if VOLUMETRICS_DEPTH_AWARE_UPSCALE
#include "common_depth.h"
#endif

varying vec2 v_TexCoord;

uniform sampler2D g_Texture0;
#if VOLUMETRICS_DEPTH_AWARE_UPSCALE
uniform sampler2D g_Texture1;
uniform vec4 g_Texture0Resolution;

float GetVolumetricsDepthWeight(float targetDepth, vec2 sampleUv)
{
	float sampleDepth = LinearizeSceneDepth(texSample2D(g_Texture1, sampleUv).r);
	return CalculateVolumetricsDepthWeight(targetDepth, sampleDepth);
}
#endif

vec4 ComposeVolumetrics(vec3 color)
{
	float energy = max(color.r, max(color.g, color.b));
	float opacity = 1.0 - exp(-energy * VOLUMETRICS_COMBINE_OPACITY_SCALE);
	return vec4(color / max(energy, 0.0001), opacity);
}

void main() {
#if VOLUMETRICS_DEPTH_AWARE_UPSCALE
	vec2 lowResolution = g_Texture0Resolution.xy;
	vec2 lowTexel = 1.0 / lowResolution;
	vec2 lowPosition = v_TexCoord * lowResolution - CAST2(0.5);
	vec2 lowBase = floor(lowPosition);
	vec2 lowFraction = frac(lowPosition);

	vec2 uv00 = clamp((lowBase + vec2(0.5, 0.5)) * lowTexel, lowTexel * 0.5, 1.0 - lowTexel * 0.5);
	vec2 uv10 = clamp((lowBase + vec2(1.5, 0.5)) * lowTexel, lowTexel * 0.5, 1.0 - lowTexel * 0.5);
	vec2 uv01 = clamp((lowBase + vec2(0.5, 1.5)) * lowTexel, lowTexel * 0.5, 1.0 - lowTexel * 0.5);
	vec2 uv11 = clamp((lowBase + vec2(1.5, 1.5)) * lowTexel, lowTexel * 0.5, 1.0 - lowTexel * 0.5);

	float targetDepth = LinearizeSceneDepth(texSample2D(g_Texture1, v_TexCoord).r);
	vec4 weights = vec4(
		(1.0 - lowFraction.x) * (1.0 - lowFraction.y),
		lowFraction.x * (1.0 - lowFraction.y),
		(1.0 - lowFraction.x) * lowFraction.y,
		lowFraction.x * lowFraction.y);
	weights *= vec4(
		GetVolumetricsDepthWeight(targetDepth, uv00),
		GetVolumetricsDepthWeight(targetDepth, uv10),
		GetVolumetricsDepthWeight(targetDepth, uv01),
		GetVolumetricsDepthWeight(targetDepth, uv11));

	vec4 color = texSample2D(g_Texture0, uv00) * weights.x;
	color += texSample2D(g_Texture0, uv10) * weights.y;
	color += texSample2D(g_Texture0, uv01) * weights.z;
	color += texSample2D(g_Texture0, uv11) * weights.w;
	color /= max(dot(weights, CAST4(1.0)), 0.00001);
#else
	vec4 color = texSample2D(g_Texture0, v_TexCoord);
#endif
	gl_FragColor = ComposeVolumetrics(color.rgb);
}
