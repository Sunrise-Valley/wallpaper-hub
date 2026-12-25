// Clean-room fallback fragment helpers (MIT-NC).
#ifndef WBH_COMMON_FRAGMENT_H
#define WBH_COMMON_FRAGMENT_H
#include "common.h"

#ifndef FORMAT_RGBA8888
#define FORMAT_RGBA8888 0
#endif
#ifndef FORMAT_RGB888
#define FORMAT_RGB888 1
#endif
#ifndef FORMAT_RGB565
#define FORMAT_RGB565 2
#endif
#ifndef FORMAT_ETC1_RGB8
#define FORMAT_ETC1_RGB8 3
#endif
#ifndef FORMAT_DXT5
#define FORMAT_DXT5 4
#endif
#ifndef FORMAT_ETC2_RGBA8
#define FORMAT_ETC2_RGBA8 5
#endif
#ifndef FORMAT_DXT3
#define FORMAT_DXT3 6
#endif
#ifndef FORMAT_DXT1
#define FORMAT_DXT1 7
#endif
#ifndef FORMAT_RG88
#define FORMAT_RG88 8
#endif
#ifndef FORMAT_R8
#define FORMAT_R8 9
#endif
#ifndef FORMAT_RG1616F
#define FORMAT_RG1616F 10
#endif
#ifndef FORMAT_R16F
#define FORMAT_R16F 11
#endif
#ifndef FORMAT_BC7
#define FORMAT_BC7 12
#endif

vec2 ClipSpaceToScreenSpace(in vec3 clipSpacePosition) {
    return (clipSpacePosition.xy / max(clipSpacePosition.z, 1.0e-6)) * 0.5 + 0.5;
}

float ComputeMaterialSpecularPower(const float roughness, const float metallic) {
    return mix(256.0, 512.0, saturate(1.0 - roughness)) * (0.5 + 0.5 * saturate(metallic));
}

float ComputeMaterialSpecularStrength(const float roughness, const float metallic) {
    return (0.5 + 0.5 * saturate(metallic)) * (1.0 - 0.9 * saturate(roughness));
}

vec3 ComputeLight(const vec3 normal, const vec3 lightDelta, const vec3 color, const float radius) {
    float d = length(lightDelta);
    float attn = saturate((radius - d) / max(radius, 1.0e-5));
    vec3 L = lightDelta / max(d, 1.0e-5);
    return color * saturate(dot(L, normal)) * attn * attn;
}

vec3 ComputeLightSpecular(const vec3 normal, const vec3 lightDelta, const vec3 color, const float radius,
                          const vec3 viewDir, const float specularPower, const float specularStrength,
                          const float halfLambert, const float metallicTerm, inout vec3 specularResult) {
    float d = length(lightDelta);
    float attn = saturate((radius - d) / max(radius, 1.0e-5));
    vec3 L = lightDelta / max(d, 1.0e-5);
    vec3 H = normalize(L + viewDir);
    float spec = pow(max(dot(normal, H), 0.0), specularPower) * specularStrength * attn;
    specularResult += color * spec;
    float ndl = dot(L, normal);
    float wrapped = ndl * 0.5 + 0.5;
    return color * saturate(mix(ndl, wrapped, halfLambert) + metallicTerm * spec * 0.1) * attn * attn;
}

float ConvertSampleR8(vec4 sampleValue) { return sampleValue.r; }

vec4 ConvertTextureFormat(const int format, vec4 sampleValue) {
    if (format == FORMAT_RG88 || format == FORMAT_RG1616F) return sampleValue.rrrg;
    if (format == FORMAT_R8 || format == FORMAT_R16F) return vec4(1.0, 1.0, 1.0, sampleValue.r);
    return sampleValue;
}

vec4 SelectTextureFormatCustom(const int format, vec4 singleResult, vec4 dualResult, vec4 fullResult) {
    if (format == FORMAT_RG88 || format == FORMAT_RG1616F) return dualResult;
    if (format == FORMAT_R8 || format == FORMAT_R16F) return singleResult;
    return fullResult;
}

vec4 ConvertTexture0Format(vec4 sampleValue) {
#if TEX0FORMAT == FORMAT_RG88 || TEX0FORMAT == FORMAT_RG1616F
    return sampleValue.rrrg;
#elif TEX0FORMAT == FORMAT_R8 || TEX0FORMAT == FORMAT_R16F
    return vec4(1.0, 1.0, 1.0, sampleValue.r);
#else
    return sampleValue;
#endif
}

void PrepareNativeBlending(inout vec4 color) {
#if NATIVEBLENDPREP == 3
    color.rgb *= color.a;
#elif NATIVEBLENDPREP == 4
    color.rgb = color.rgb * color.a + vec3(0.5 * (1.0 - color.a));
#endif
}
#endif
