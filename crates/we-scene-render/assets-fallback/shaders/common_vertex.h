// Clean-room fallback tangent-space helpers (MIT-NC).
#ifndef WBH_COMMON_VERTEX_H
#define WBH_COMMON_VERTEX_H
#include "common.h"

mat3 BuildTangentSpace(const vec3 normal, const vec4 signedTangent) {
    vec3 n = normalize(normal);
    vec3 t = normalize(signedTangent.xyz - n * dot(n, signedTangent.xyz));
    vec3 b = cross(n, t) * signedTangent.w;
    return mat3(t, b, n);
}

mat3 BuildTangentSpace(const vec3 normal, const vec3 tangent) {
    vec3 n = normalize(normal);
    vec3 t = normalize(tangent - n * dot(n, tangent));
    vec3 b = cross(n, t);
    return mat3(t, b, n);
}

mat3 BuildTangentSpace(const mat3 modelTransform, const vec3 normal, const vec3 tangent) {
    return BuildTangentSpace(mul(normal, modelTransform), tangent);
}

mat3 BuildTangentSpace(const mat3 modelTransform, const vec3 normal, const vec4 signedTangent) {
    return BuildTangentSpace(mul(normal, modelTransform), signedTangent);
}

void BuildTangentSpace(const mat3 modelTransform, const vec3 normal, const vec4 signedTangent,
                       out vec3 worldTangent, out vec3 worldBitangent) {
    mat3 ts = BuildTangentSpace(modelTransform, normal, signedTangent);
    worldTangent = ts[0];
    worldBitangent = ts[1];
}
#endif
