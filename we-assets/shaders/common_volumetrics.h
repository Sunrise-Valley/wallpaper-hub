#define VOLUMETRICS_SCATTERING_NORMALIZATION 0.25

float CalculateVolumetricsScattering(float thickness, float opticalDistance)
{
	float opticalDepth = thickness * opticalDistance;
	return (1.0 - exp(-opticalDepth)) * VOLUMETRICS_SCATTERING_NORMALIZATION;
}
