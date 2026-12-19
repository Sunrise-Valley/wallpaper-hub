
// [COMBO] {"combo":"LIGHTING","default":1}

varying vec2 v_TexCoord;
varying vec3 v_ScreenCoord;

#if HLSL
uniform vec4 g_LCluster_GridParams;
uniform vec4 g_LCluster_ZParams;
#endif

void main() {

#if HLSL
	// Screen UV maps directly onto the cluster grid. Counts are summed over the
	// Z slices of the tile. Header bit layout must match graphicslimits.h:
	// offset:20 | pointSpotCount:6 | tubeCount:6
	uint clusterX = uint(clamp(v_TexCoord.x * g_LCluster_GridParams.x, 0.0, g_LCluster_GridParams.x - 1.0));
	uint clusterY = uint(clamp(v_TexCoord.y * g_LCluster_GridParams.y, 0.0, g_LCluster_GridParams.y - 1.0));
	uint sliceCount = uint(g_LCluster_ZParams.z) + 1u;

	// Count unique lights across the tile's Z slices, the same light is usually
	// assigned to several slices. Presence bitmask over all possible light indices,
	// the LIGHTS_MAX combo carries GFX_MAX_LIGHTS from the editor overlay code.
#define LIGHT_BITS_COUNT ((LIGHTS_MAX + 31) / 32)
	uint lightBits[LIGHT_BITS_COUNT];
	for (uint b = 0u; b < uint(LIGHT_BITS_COUNT); ++b)
		lightBits[b] = 0u;

	for (uint z = 0u; z < sliceCount; ++z)
	{
		uint clusterHeader = g_LClusterData[(z * uint(g_LCluster_GridParams.y) + clusterY) * uint(g_LCluster_GridParams.x) + clusterX];
		uint clusterOffset = clusterHeader & 1048575u;
		uint sliceLightCount = ((clusterHeader >> 20u) & 63u) + ((clusterHeader >> 26u) & 63u);
		for (uint n = 0u; n < sliceLightCount; ++n)
		{
			uint lightIndex = g_LClusterData[clusterOffset + n];
			lightBits[lightIndex >> 5u] |= 1u << (lightIndex & 31u);
		}
	}

	uint cellLightCount = 0u;
	for (uint b = 0u; b < uint(LIGHT_BITS_COUNT); ++b)
		cellLightCount += countbits(lightBits[b]);

	// Occupancy heatmap: black (dark blue with directional lights present), then
	// dark green -> yellow (1-4), yellow -> red (5-10), red -> pink (11-20),
	// pink -> white (21-50). A subtle checker makes single cells discernable.
	vec3 result = CAST3(0.0);
#if LIGHTS_DIRECTIONAL
	// Only tint when a directional light actually contributes, disabled directional
	// lights keep a black color in the light state
	for (uint n = 0u; n < uint(LIGHTS_DIRECTIONAL); ++n)
	{
		if (dot(g_LDirectional_Color[n].rgb, CAST3(1.0)) > 0.0)
			result = vec3(0.0, 0.0, 0.3);
	}
#endif
	if (cellLightCount >= 21u)
		result = vec3(1.0, min(float(cellLightCount - 20u) / 30.0, 1.0), 1.0);
	else if (cellLightCount >= 11u)
		result = vec3(1.0, 0.0, float(cellLightCount - 10u) / 10.0);
	else if (cellLightCount >= 5u)
		result = vec3(1.0, 1.0 - float(cellLightCount - 4u) / 6.0, 0.0);
	else if (cellLightCount >= 1u)
	{
		float bandFade = float(cellLightCount - 1u) / 3.0;
		result = vec3(bandFade, 0.55 + bandFade * 0.45, 0.0);
	}

	float clusterChecker = float((clusterX + clusterY) & 1u);
	result += CAST3(clusterChecker * 0.05);
#else
	// No cluster data on the GL backend
	vec3 result = CAST3(0.25);
#endif

	gl_FragColor.rgb = result;
	gl_FragColor.a = 0.333;

	//vec4 result = texSample2D(g_Texture0, v_TexCoord);
	//
	//vec2 screenCoord = v_ScreenCoord.xy / v_ScreenCoord.z * CAST2(0.5) + 0.5;
	//vec4 bg = texSample2D(g_Texture1, screenCoord.xy);
	//
	//gl_FragColor.rgb = mix(bg.rgb, result.rgb, result.a);
	//gl_FragColor.a = 1.0;
}
