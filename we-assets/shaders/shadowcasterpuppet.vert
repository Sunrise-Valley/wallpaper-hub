
// [COMBO] {"combo":"SKINNING"}
// [COMBO] {"combo":"MORPHING"}
// [COMBO] {"combo":"MORPHING_MODIFIERS"}
// [COMBO] {"combo":"BONECOUNT"}
// [COMBO] {"combo":"SKINNING_ALPHA"}
// [COMBO] {"combo":"PUPPET_VIRTUAL_DEPTH"}
// [COMBO] {"combo":"SPRITESHEET"}

#include "common_vertex.h"
#include "base/morph_vertex_v1.h"

#if MORPHING
attribute vec4 a_PositionVec4;
#else
attribute vec3 a_Position;
#endif

#if SKINNING
attribute uvec4 a_BlendIndices;
attribute vec4 a_BlendWeights;
uniform mat4x3 g_Bones[BONECOUNT];
#if PUPPET_VIRTUAL_DEPTH
uniform float g_BonesShadowHeight[BONECOUNT];
uniform float g_PuppetShadowHeightScale;
#endif
#endif

#if PUPPET_VIRTUAL_DEPTH
attribute vec2 a_PuppetShadowData;
#endif

#if SKINNING_ALPHA
uniform float g_BonesAlpha[BONECOUNT];
#endif

#if MORPHING
#if !(HLSL && SHADERVERSION >= 70)
uniform sampler2D g_Texture5; // {"hidden":true,"material":"morph"}
uniform vec4 g_Texture5Resolution;
#endif

#if MORPHING_MODIFIERS
#if SHADERVERSION < 70
uniform mat4x3 g_MorphBoneTransform[11];
uniform vec3 g_MorphBoneRules[11];
#else
uniform mat4x3 g_MorphBoneTransform[16];
uniform vec3 g_MorphBoneRules[16];
#endif
#endif
#endif

uniform mat4 g_ModelMatrix;
uniform mat4 g_ViewportViewProjectionMatrices[6];
uniform vec4 g_Texture0Rotation;
uniform vec2 g_Texture0Translation;

#if HLSL
in uint gl_InstanceID;
varying uint gl_ViewportIndex;
#else
uniform vec4 g_ViewportShadowRect[6];
varying vec4 v_ShadowRect;
#endif

attribute vec2 a_TexCoord;
varying vec2 v_TexCoord;

#if MORPHING || SKINNING_ALPHA
varying float v_VertexAlpha;
#endif

void main() {
#if MORPHING
	vec3 position = a_PositionVec4.xyz;
#else
	vec3 position = a_Position.xyz;
#endif

#if MORPHING || SKINNING_ALPHA
	v_VertexAlpha = 1.0;
#endif

	vec3 localPos = position;

#if MORPHING
#if !(HLSL && SHADERVERSION >= 70)
	vec2 texture5ResolutionInv = 1.0 / g_Texture5Resolution.xy;
#endif
	vec3 morphPos = CAST3(0.0);
	for (uint morphTarget = 0u; morphTarget < MORPH_TARGET_COUNT(g_MorphOffsets) && a_PositionVec4.w > 0.0; ++morphTarget)
	{
		uint morphIndex = MORPH_TARGET_INDEX(morphTarget);
		uint morphMapIndex = CASTU(a_PositionVec4.w) + g_MorphOffsets[morphIndex];

#if HLSL && SHADERVERSION >= 70
		vec4 morphCol = LoadMorphBuffer8(morphMapIndex);
#else
		vec2 offset = 0.5 * texture5ResolutionInv;
		uint morphPixelx = morphMapIndex % CASTU(g_Texture5Resolution.x);
		uint morphPixely = morphMapIndex / CASTU(g_Texture5Resolution.y);
		vec4 morphCol = texSample2DLod(g_Texture5, vec2(morphPixelx, morphPixely) * texture5ResolutionInv + offset, 0.0);
#endif

		float morphAmount = 1.0;
#if MORPHING_MODIFIERS
		vec3 preMorphPos = mul(vec4(localPos, 1.0), g_Bones[a_BlendIndices.x] * a_BlendWeights.x +
						g_Bones[a_BlendIndices.y] * a_BlendWeights.y +
						g_Bones[a_BlendIndices.z] * a_BlendWeights.z +
						g_Bones[a_BlendIndices.w] * a_BlendWeights.w);
		vec3 modifierInverseDelta = mul(vec4(preMorphPos, 1.0), g_MorphBoneTransform[morphTarget]);
		float boneDistance = length(modifierInverseDelta.xy);
		float bonePointRule = smoothstep(g_MorphBoneRules[morphTarget].y, g_MorphBoneRules[morphTarget].z, boneDistance);
		float boneAxisRule = smoothstep(g_MorphBoneRules[morphTarget].y, g_MorphBoneRules[morphTarget].z, modifierInverseDelta.x);
		morphAmount = mix(bonePointRule, boneAxisRule, g_MorphBoneRules[morphTarget].x);
#endif

		float morphWeight = morphAmount * g_MorphWeights[morphIndex];
		morphPos += morphCol.xyz * morphWeight;
#if PRELIGHTING == 0
		v_VertexAlpha *= morphCol.w * morphWeight + 1.0 * (1.0 - morphWeight);
#endif
	}

	localPos += morphPos * MORPH_POSITION_SCALE(g_MorphWeights);
#endif

#if SKINNING
	localPos = mul(vec4(localPos, 1.0), g_Bones[a_BlendIndices.x] * a_BlendWeights.x +
					g_Bones[a_BlendIndices.y] * a_BlendWeights.y +
					g_Bones[a_BlendIndices.z] * a_BlendWeights.z +
					g_Bones[a_BlendIndices.w] * a_BlendWeights.w);
#endif

#if SKINNING_ALPHA
	v_VertexAlpha *= saturate(g_BonesAlpha[a_BlendIndices.x] * a_BlendWeights.x +
					g_BonesAlpha[a_BlendIndices.y] * a_BlendWeights.y +
					g_BonesAlpha[a_BlendIndices.z] * a_BlendWeights.z +
					g_BonesAlpha[a_BlendIndices.w] * a_BlendWeights.w);
#endif

#if PUPPET_VIRTUAL_DEPTH && SKINNING
	localPos.z += (g_BonesShadowHeight[CASTU(a_PuppetShadowData.x)] + a_PuppetShadowData.y) * g_PuppetShadowHeightScale;
#endif

#if SPRITESHEET
	v_TexCoord = g_Texture0Translation + a_TexCoord.x * g_Texture0Rotation.xy + a_TexCoord.y * g_Texture0Rotation.zw;
#else
	v_TexCoord = a_TexCoord;
#endif

	vec4 worldPos = mul(vec4(localPos, 1.0), g_ModelMatrix);
	gl_Position = mul(worldPos, g_ViewportViewProjectionMatrices[gl_InstanceID]);
#if HLSL
	gl_ViewportIndex = gl_InstanceID;
#else
	v_ShadowRect = g_ViewportShadowRect[gl_InstanceID];
#endif
}
