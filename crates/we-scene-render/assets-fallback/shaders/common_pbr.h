// Clean-room fallback lighting helpers (MIT-NC). Simplified Lambert/Blinn shading.
#ifndef WBH_COMMON_PBR_H
#define WBH_COMMON_PBR_H
#include "common.h"
vec3 FresnelSchlick(float cosTheta, vec3 f0) {
    return f0 + (vec3(1.0) - f0) * pow(saturate(1.0 - cosTheta), 5.0);
}
float Distribution_GGX(vec3 N, vec3 H, float roughness) {
    float a = max(roughness * roughness, 1.0e-4);
    float nh = max(dot(N, H), 0.0);
    float d = nh * nh * (a * a - 1.0) + 1.0;
    return a * a / max(3.14159265 * d * d, 1.0e-6);
}
float Schlick_GGX(float NV, float roughness) {
    float r = roughness + 1.0;
    float k = (r * r) / 8.0;
    return NV / max(NV * (1.0 - k) + k, 1.0e-5);
}
float GeoSmith(vec3 N, vec3 V, vec3 L, float roughness) {
    return Schlick_GGX(max(dot(N, V), 0.0), roughness) * Schlick_GGX(max(dot(N, L), 0.0), roughness);
}
vec3 ComputePBRLight(vec3 N, vec3 L, vec3 V, vec3 albedo, vec3 lightColor, vec3 f0, float roughness, float metallic) {
    vec3 n = normalize(N);
    vec3 l = normalize(L);
    vec3 v = normalize(V);
    float ndl = max(dot(n, l), 0.0);
    return lightColor * albedo * ndl * (1.0 - 0.5 * saturate(metallic)) + lightColor * f0 * 0.05 * ndl;
}
vec3 ComputePBRLight(vec3 N, vec3 L, vec3 V, vec3 albedo, vec3 lightColor, vec3 specularTint,
                     vec3 f0, float roughness, float metallic, float shadow) {
    vec3 base = ComputePBRLight(N, L, V, albedo, lightColor, f0, roughness, metallic);
    return base * shadow + lightColor * specularTint * 0.02 * max(dot(normalize(N), normalize(L)), 0.0) * shadow;
}
vec3 ComputePBRLightShadowInfinite(vec3 N, vec3 L, vec3 V, vec3 albedo, vec3 lightColor,
                                   vec3 specularTint, vec3 f0, float roughness, float metallic, float shadow) {
    return ComputePBRLight(N, L, V, albedo, lightColor, specularTint, f0, roughness, metallic, shadow);
}
vec3 CombineLighting(vec3 light, vec3 ambient) {
    return light + max(ambient, vec3(0.0));
}
#endif
