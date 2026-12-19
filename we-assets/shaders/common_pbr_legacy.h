// Deprecated pre generic4 lighting response for the version 3 shader family.
// Requires common_pbr.h and the deprecated per type light uniform declarations
// (g_LPoint_* / g_LSpot_* / g_LTube_* / g_LDirectional_*) before this include.
#if LIGHTING
#if SHADERVERSION >= 70

// Legacy lighting response over the clustered light buffer. Reads the scene
// light list linearly instead of the cluster grid because the deprecated
// falloff (radius normalized inverse square) is unbounded in range.
// Array sizes mirror GFX_MAX_LIGHTS and GFX_MAX_LIGHTS_GL from graphicslimits.h.
// The vec4 lane layout must match the light buffer fill in scene.cpp exactly:
// Color = premultiplied rgb + exponent, Origin = xyz + radius,
// Direction = xyz + spot angle scale (tube end point), Extra.x = spot angle bias.
#if HLSL
#define LEGACY_CLUSTER_LIGHTS 256
#else
#define LEGACY_CLUSTER_LIGHTS 32
#endif

uniform vec4 g_LCluster_Color[LEGACY_CLUSTER_LIGHTS];
uniform vec4 g_LCluster_Origin[LEGACY_CLUSTER_LIGHTS];
uniform vec4 g_LCluster_Direction[LEGACY_CLUSTER_LIGHTS];
uniform vec4 g_LCluster_Extra[LEGACY_CLUSTER_LIGHTS];
uniform vec4 g_LCluster_Counts;

vec3 PerformLighting_Deprecated(vec3 worldPos, vec3 color, vec3 normal, vec3 viewVector, vec3 specularTint, vec3 ambient, float roughness, float metallic)
{
	vec3 light = CAST3(0);

	uint pointSpotCount = CASTU(g_LCluster_Counts.x);
	uint tubeCount = CASTU(g_LCluster_Counts.y);

	for (uint l = 0u; l < pointSpotCount; ++l)
	{
		vec3 lightDelta = g_LCluster_Origin[l].xyz - worldPos;
		float spotCookie = -dot(normalize(lightDelta), g_LCluster_Direction[l].xyz);
		spotCookie = smoothstep(0.0, 1.0, spotCookie * g_LCluster_Direction[l].w + g_LCluster_Extra[l].x);
		light += ComputePBRLight(normal, lightDelta, viewVector, color, g_LCluster_Color[l].rgb * spotCookie * g_LCluster_Origin[l].w * g_LCluster_Origin[l].w, ambient, roughness, metallic);
	}

	for (uint l = 0u; l < tubeCount; ++l)
	{
		uint lightIndex = pointSpotCount + l;
		vec3 lightDelta = PointSegmentDelta(worldPos, g_LCluster_Origin[lightIndex].xyz, g_LCluster_Direction[lightIndex].xyz);
		light += ComputePBRLight(normal, lightDelta, viewVector, color, g_LCluster_Color[lightIndex].rgb * g_LCluster_Origin[lightIndex].w * g_LCluster_Origin[lightIndex].w, ambient, roughness, metallic);
	}

#if LIGHTS_DIRECTIONAL
	for (uint l = 0u; l < CASTU(LIGHTS_DIRECTIONAL); ++l)
	{
		light += ComputePBRLight(normal, g_LDirectional_Direction[l].xyz, viewVector, color, g_LDirectional_Color[l].rgb, ambient, roughness, metallic);
	}
#endif

	return light;
}

#else

vec3 PerformLighting_Deprecated(vec3 worldPos, vec3 color, vec3 normal, vec3 viewVector, vec3 specularTint, vec3 ambient, float roughness, float metallic)
{
	vec3 light = CAST3(0);

#if LIGHTS_POINT
	for (uint l = 0u; l < CASTU(LIGHTS_POINT); ++l)
	{
		vec3 lightDelta = g_LPoint_Origin[l].xyz - worldPos;
		light += ComputePBRLight(normal, lightDelta, viewVector, color, g_LPoint_Color[l].rgb * g_LPoint_Color[l].w * g_LPoint_Color[l].w, ambient, roughness, metallic);
	}
#endif

#if LIGHTS_SPOT
	for (uint l = 0u; l < CASTU(LIGHTS_SPOT); ++l)
	{
		vec3 lightDelta = g_LSpot_Origin[l].xyz - worldPos;
		float spotCookie = -dot(normalize(lightDelta), g_LSpot_Direction[l].xyz);
		spotCookie = smoothstep(g_LSpot_Direction[l].w, g_LSpot_Origin[l].w, spotCookie);
		light += ComputePBRLight(normal, lightDelta, viewVector, color, g_LSpot_Color[l].rgb * spotCookie * g_LSpot_Color[l].w * g_LSpot_Color[l].w, ambient, roughness, metallic);
	}
#endif

#if LIGHTS_TUBE
	for (uint l = 0u; l < CASTU(LIGHTS_TUBE); ++l)
	{
		vec3 lightDelta = PointSegmentDelta(worldPos, g_LTube_OriginA[l].xyz, g_LTube_OriginB[l].xyz);
		light += ComputePBRLight(normal, lightDelta, viewVector, color, g_LTube_Color[l].rgb * g_LTube_Color[l].w * g_LTube_Color[l].w, ambient, roughness, metallic);
	}
#endif

#if LIGHTS_DIRECTIONAL
	for (uint l = 0u; l < CASTU(LIGHTS_DIRECTIONAL); ++l)
	{
		light += ComputePBRLight(normal, g_LDirectional_Direction[l].xyz, viewVector, color, g_LDirectional_Color[l].rgb, ambient, roughness, metallic);
	}
#endif

	return light;
}

#endif
#endif
