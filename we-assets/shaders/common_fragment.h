
#include "common_normal.h"

vec2 ClipSpaceToScreenSpace(in vec3 clipSpacePosition)
{
#if SHADERVERSION >= 70
	return MapNDCToFrameBuffer(clipSpacePosition.xy / clipSpacePosition.z);
#else
#ifdef HLSL
	return (clipSpacePosition.xy / clipSpacePosition.z) * vec2(0.5, -0.5) + 0.5;
#else
	return (clipSpacePosition.xy / clipSpacePosition.z) * 0.5 + 0.5;
#endif
#endif
}

float ComputeMaterialSpecularPower(const float roughness, const float metallic)
{
	return (1.01 - roughness) * mix(400.0, 250.0, metallic);
}

float ComputeMaterialSpecularStrength(const float roughness, const float metallic)
{
	return (0.5 + metallic * 0.5) * (1.0 - roughness * 0.9);
}

vec3 ComputeLight(const vec3 normal, const vec3 lightDelta, const vec3 color, const float radius)
{
	float lightDistance = length(lightDelta);
	float lightAttn = saturate((radius - lightDistance) / radius);
	return color * (saturate(dot(lightDelta / lightDistance, normal))) * lightAttn * lightAttn;
}

vec3 ComputeLightSpecular(const vec3 normal, const vec3 lightDelta, const vec3 color, const float radius, const vec3 viewDir, const float specularPower, const float specularStrength, const float halfLambert, const float metallicTerm, inout vec3 specularResult)
{
	float lightDistance = length(lightDelta);
	float lightAttn = saturate((radius - lightDistance) / radius);
	vec3 lightDir = lightDelta / lightDistance;
	float specular = max(0.0, dot(normalize(viewDir + lightDir), normal));
	specularResult += pow(specular, specularPower) * specularStrength * lightAttn * color;
	float lightDot = dot(lightDir, normal);
	float halfLambertLight = lightDot * 0.5 + 0.5;
	lightDot = mix(lightDot, halfLambertLight, halfLambert);
	float rim = metallicTerm * 2.0;
	rim = pow((1.0 - saturate(dot(normal, viewDir))) * pow(halfLambertLight, 0.25), 6.0 - rim) * rim;
	return color * (saturate(lightDot) + rim) * lightAttn * lightAttn;
}

float ConvertSampleR8(vec4 _sample)
{
	return _sample.r;
}

vec4 ConvertTextureFormat(const int format, vec4 _sample)
{
	if (format == FORMAT_RG88 || format == FORMAT_RG1616F)
		return _sample.rrrg;
	if (format == FORMAT_R8 || format == FORMAT_R16F)
		return vec4(1, 1, 1, _sample.r);
	return _sample;
}

vec4 SelectTextureFormatCustom(const int format, vec4 singleResult, vec4 dualResult, vec4 fullResult)
{
	if (format == FORMAT_RG88 || format == FORMAT_RG1616F)
		return dualResult;
	if (format == FORMAT_R8 || format == FORMAT_R16F)
		return singleResult;
	return fullResult;
}

vec4 ConvertTexture0Format(vec4 _sample)
{
#if TEX0FORMAT
	return ConvertTextureFormat(TEX0FORMAT, _sample);
#else
	return ConvertTextureFormat(FORMAT_RGBA8888, _sample);
#endif
}

// Prepare source RGB once, after final alpha, for the native blend factors.
void PrepareNativeBlending(inout vec4 color)
{
#if NATIVEBLENDPREP == 3
	color.rgb *= color.a;
#elif NATIVEBLENDPREP == 4
	color.rgb = color.rgb * color.a + CAST3(0.5 * (1.0 - color.a));
#endif
}
