// Clean-room fallback particle vertex shader (MIT-NC).
#include "common_particles.h"

attribute vec3 a_Position;
attribute vec4 a_TexCoordVec4;
attribute vec4 a_Color;
#if THICKFORMAT
attribute vec4 a_TexCoordVec4C1;
#endif
#if !GS_ENABLED
attribute vec2 a_TexCoordC2;
#endif

varying vec4 v_Color;
#if SPRITESHEET
varying vec4 v_TexCoord;
varying float v_TexCoordBlend;
#else
varying vec2 v_TexCoord;
#endif

void main() {
#if GS_ENABLED
    vec3 rotation = a_TexCoordVec4.xyz;
#else
    vec3 rotation = vec3(a_TexCoordC2.xy, a_TexCoordVec4.z);
#endif

#if SPRITESHEET
    float textureRatio = g_RenderVar1.w;
#else
    float textureRatio = g_Texture0Resolution.y / max(g_Texture0Resolution.x, 1.0);
#endif

    vec3 right, up;
#if TRAILRENDERER
#if THICKFORMAT
    ComputeParticleTrailTangents(a_Position, a_TexCoordVec4C1.xyz, right, up);
#else
    ComputeParticleTrailTangents(a_Position, vec3(0.0), right, up);
#endif
#else
    ComputeParticleTangents(rotation, right, up);
#endif

    vec3 position = ComputeParticlePosition(
        a_TexCoordVec4.xy, textureRatio,
        vec4(a_Position.xyz, a_TexCoordVec4.w), right, up);
    gl_Position = ComputeParticleProjectedPosition(position);

    v_TexCoord.xy = a_TexCoordVec4.xy;
#if SPRITESHEET
    vec2 uvOffsets;
    float lifetime = 0.0;
#if THICKFORMAT
    lifetime = fract(a_TexCoordVec4C1.w);
#endif
    ComputeSpriteFrame(lifetime, v_TexCoord, uvOffsets, v_TexCoordBlend);
    uvOffsets *= step(0.001, a_TexCoordVec4.xy);
    v_TexCoord += uvOffsets.xyxy;
#endif
    v_Color = a_Color;
}
