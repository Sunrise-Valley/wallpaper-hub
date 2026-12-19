
// [COMBO] {"combo":"DEPTHAWARE","default":0}

#include "common_blur.h"

#if DEPTHAWARE
#include "common_depth.h"
#endif

varying vec4 v_TexCoord;
uniform sampler2D g_Texture0;

#if DEPTHAWARE
uniform sampler2D g_Texture1;

vec4 SampleDepthAwareVolumetrics(vec2 uv, vec2 texel, vec2 offset, float spatialWeight, float targetDepth)
{
	vec2 sampleUv = clamp(uv + offset * texel, texel * 0.5, 1.0 - texel * 0.5);
	float sampleDepth = LinearizeSceneDepth(texSample2D(g_Texture1, sampleUv).r);
	float weight = spatialWeight * CalculateVolumetricsDepthWeight(targetDepth, sampleDepth);
	return vec4(texSample2D(g_Texture0, sampleUv).rgb * weight, weight);
}
#endif

void main() {
#if DEPTHAWARE
	vec2 uv = v_TexCoord.xy;
	vec2 texel = v_TexCoord.zw;
	float targetDepth = LinearizeSceneDepth(texSample2D(g_Texture1, uv).r);
	vec4 color = vec4(texSample2D(g_Texture0, uv).rgb * 4.0, 4.0);
	color += SampleDepthAwareVolumetrics(uv, texel, vec2(-1.0, -1.0), 1.0, targetDepth);
	color += SampleDepthAwareVolumetrics(uv, texel, vec2(0.0, -1.0), 2.0, targetDepth);
	color += SampleDepthAwareVolumetrics(uv, texel, vec2(1.0, -1.0), 1.0, targetDepth);
	color += SampleDepthAwareVolumetrics(uv, texel, vec2(-1.0, 0.0), 2.0, targetDepth);
	color += SampleDepthAwareVolumetrics(uv, texel, vec2(1.0, 0.0), 2.0, targetDepth);
	color += SampleDepthAwareVolumetrics(uv, texel, vec2(-1.0, 1.0), 1.0, targetDepth);
	color += SampleDepthAwareVolumetrics(uv, texel, vec2(0.0, 1.0), 2.0, targetDepth);
	color += SampleDepthAwareVolumetrics(uv, texel, CAST2(1.0), 1.0, targetDepth);
	gl_FragColor = vec4(color.rgb / max(color.a, 0.00001), 1.0);
#else
#if VERTICAL
	vec3 albedo = blur3(v_TexCoord.xy, vec2(0, v_TexCoord.w));
#else
	vec3 albedo = blur3(v_TexCoord.xy, vec2(v_TexCoord.z, 0));
#endif
	gl_FragColor = vec4(albedo, 1.0);
#endif
}
