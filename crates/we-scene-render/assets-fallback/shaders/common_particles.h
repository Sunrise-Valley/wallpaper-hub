// Clean-room fallback particle helpers (MIT-NC).
#ifndef WBH_COMMON_PARTICLES_H
#define WBH_COMMON_PARTICLES_H
#include "common.h"
uniform mat4 g_ModelViewProjectionMatrix;
uniform mat4 g_ModelMatrixInverse;
uniform vec3 g_OrientationUp;
uniform vec3 g_OrientationRight;
uniform vec3 g_OrientationForward;
uniform vec3 g_ViewUp;
uniform vec3 g_ViewRight;
uniform vec3 g_EyePosition;
uniform vec4 g_RenderVar0;
uniform vec4 g_RenderVar1;
uniform vec4 g_Texture0Resolution;
#ifdef DEPTHOFFSET
uniform mat4 g_ViewProjectionMatrix;
uniform vec3 g_ViewForward;
uniform float g_DepthOffset;
#endif

vec3 RotateParticleLocal(vec3 v, vec3 rotation) {
    // Apply Z, X, Y rotations in the convention used by the particle attributes.
    float cx = cos(rotation.x), sx = sin(rotation.x);
    float cy = cos(rotation.y), sy = sin(rotation.y);
    float cz = cos(rotation.z), sz = sin(rotation.z);
    vec3 a = vec3(cz * v.x + sz * v.y, -sz * v.x + cz * v.y, v.z);
    vec3 b = vec3(a.x, cx * a.y + sx * a.z, -sx * a.y + cx * a.z);
    return vec3(cy * b.x - sy * b.z, b.y, sy * b.x + cy * b.z);
}

void ComputeParticleTangents(in vec3 rotation, out vec3 right, out vec3 up) {
    vec3 localRight = RotateParticleLocal(vec3(1.0, 0.0, 0.0), rotation);
    vec3 localUp = RotateParticleLocal(vec3(0.0, 1.0, 0.0), rotation);
    right = normalize(g_OrientationRight * localRight.x
                    + g_OrientationUp * localRight.y
                    + g_OrientationForward * localRight.z);
    up = normalize(g_OrientationRight * localUp.x
                 + g_OrientationUp * localUp.y
                 + g_OrientationForward * localUp.z);
}

void ComputeParticleTrailTangents(vec3 localPosition, vec3 localVelocity, out vec3 right, out vec3 up) {
    vec3 eye = localPosition - mul(vec4(g_EyePosition, 1.0), g_ModelMatrixInverse).xyz;
    right = normalize(cross(eye, localVelocity));
    float len = max(length(localVelocity), 1.0e-5);
    up = (localVelocity / len) * max(g_RenderVar0.z, min(len * g_RenderVar0.x, g_RenderVar0.y));
}

vec3 ComputeParticlePosition(vec2 uvs, float textureRatio, vec4 positionAndSize, vec3 right, vec3 up) {
    return positionAndSize.xyz
        + positionAndSize.w * right * (uvs.x - 0.5)
        - positionAndSize.w * up * (uvs.y - 0.5) * textureRatio;
}

vec4 ComputeParticleProjectedPosition(vec3 position) {
    return mul(vec4(position, 1.0), g_ModelViewProjectionMatrix);
}

void ComputeSpriteFrame(float lifetime, out vec4 uvs, out vec2 uvFrameSize, out float frameBlend) {
    float frames = max(g_RenderVar1.z, 1.0);
    float f = clamp(lifetime, 0.0, 0.999999) * frames;
    float cur = floor(f);
    float nxt = min(frames - 1.0, cur + 1.0);
    uvs = vec4(frac(cur * g_RenderVar1.x), floor(cur * g_RenderVar1.x) * g_RenderVar1.y,
               frac(nxt * g_RenderVar1.x), floor(nxt * g_RenderVar1.x) * g_RenderVar1.y);
    frameBlend = frac(f);
    uvFrameSize = g_RenderVar1.xy;
}

void ComputeScreenRefractionCoord(in vec4 projectedPosition, out vec4 screenCoord) {
    screenCoord = projectedPosition;
}

void ComputeScreenRefractionTangents(in vec4 projectedPosition, in vec3 right, in vec3 up,
                                     out vec4 screenCoord, out vec4 screenTangents) {
    screenCoord = projectedPosition;
    screenTangents = vec4(right, 1.0);
}
#endif
