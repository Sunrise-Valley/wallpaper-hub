#include "common_depth.h"

uniform float g_SoftBlendDistance; // {"material":"ui_editor_properties_soft_blend_distance","default":1.0,"range":[0.01,4],"require":{"SOFTBLENDING":1}}

float ComputeSoftBlend(vec4 screenCoord)
{
	vec2 depthTexCoord = screenCoord.xy / screenCoord.w * vec2(0.5, 0.5) + 0.5;
	float sceneDepthSample = texSample2D(SOFTBLEND_DEPTH_SAMPLER, depthTexCoord).r;
	float particleDepthSample = screenCoord.z / screenCoord.w;
#ifndef HLSL
	particleDepthSample = particleDepthSample * 0.5 + 0.5;
#endif

	float sceneDepth = LinearizeSceneDepth(sceneDepthSample);
	float particleDepth = LinearizeSceneDepth(particleDepthSample);

	return saturate((sceneDepth - particleDepth) / max(g_SoftBlendDistance, 0.0001));
}
