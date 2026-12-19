
uniform vec4 g_DepthLinearizeParams;

float LinearizeSceneDepth(float depthSample)
{
	return (depthSample * g_DepthLinearizeParams.z + g_DepthLinearizeParams.w) /
		(depthSample * g_DepthLinearizeParams.x + g_DepthLinearizeParams.y);
}

uniform vec4 g_DepthLinearizeParamsPerspective;

float LinearizeSceneDepthPerspective(float depthSample)
{
	return (depthSample * g_DepthLinearizeParamsPerspective.z + g_DepthLinearizeParamsPerspective.w) /
		(depthSample * g_DepthLinearizeParamsPerspective.x + g_DepthLinearizeParamsPerspective.y);
}

float CalculateVolumetricsDepthWeight(float targetDepth, float sampleDepth)
{
	float depthThreshold = max(abs(targetDepth) * 0.02, 0.01);
	float depthDelta = abs(sampleDepth - targetDepth) / depthThreshold;
	return 1.0 / (1.0 + depthDelta * depthDelta);
}
