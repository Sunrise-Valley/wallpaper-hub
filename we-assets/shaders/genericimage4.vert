
// [COMBO] {"combo":"PUPPET_VIRTUAL_DEPTH","default":0,"hidden":true}

#include "common_vertex.h"
#include "base/morph_vertex_v1.h"

#define PUPPET_SHADOW_RECEIVER_BIAS_SCALE 0.025

uniform mat4 g_ModelMatrix;
uniform mat4 g_ModelViewProjectionMatrix;
uniform vec4 g_Texture0Rotation;
uniform vec2 g_Texture0Translation;

#if SKINNING
uniform mat4x3 g_Bones[BONECOUNT];
#if PUPPET_VIRTUAL_DEPTH
uniform float g_BonesShadowHeight[BONECOUNT];
uniform float g_PuppetShadowHeightScale;
#endif
#endif

#if MORPHING
attribute vec4 a_PositionVec4;
#else
attribute vec3 a_Position;
#endif
attribute vec2 a_TexCoord;

#if PATHDEFORMATION
uniform vec2 g_PathDeformationUVScale; // {"material":"pathdeformationuvscale","default":"1 1","hidden":true}
#if PRELIGHTING == 0
attribute vec2 a_TexCoordC1;
varying float v_PathDistance;
#endif
#endif

#if PRELIGHTINGDUALVERTEX
attribute vec3 a_PositionC1;
#endif

#if VERTEXCOLOR
attribute vec4 a_Color;
varying vec4 v_Color;
#endif

#if SKINNING || PATHDEFORMATION
attribute vec3 a_Normal;
#if NORMALMAP
attribute vec4 a_Tangent4;
#endif
#endif

#if SKINNING
attribute uvec4 a_BlendIndices;
attribute vec4 a_BlendWeights;
#endif

#if PUPPET_VIRTUAL_DEPTH
attribute vec2 a_PuppetShadowData;
#endif

#if PBRMASKS
uniform vec4 g_Texture2Resolution;
varying vec4 v_TexCoord;
#else
varying vec2 v_TexCoord;
#endif

uniform vec3 g_EyePosition;

#if LIGHTING || REFLECTION
uniform mat3 g_NormalModelMatrix;

uniform mat4 g_AltModelMatrix;
uniform mat3 g_AltNormalModelMatrix;
uniform mat4 g_AltViewProjectionMatrix;

#if PRELIGHTING
#define M_MDL g_AltModelMatrix
#define M_NML g_AltNormalModelMatrix
#define M_VP g_AltViewProjectionMatrix
#define M_MVP mul(g_AltModelMatrix, g_AltViewProjectionMatrix)
#else
#define M_MDL g_ModelMatrix
#define M_NML g_NormalModelMatrix
#define M_VP g_ViewProjectionMatrix
#define M_MVP g_ModelViewProjectionMatrix
#endif
#else
#define M_MVP g_ModelViewProjectionMatrix
#define M_MDL g_ModelMatrix
#endif

#if LIGHTING
uniform mat4 g_ViewProjectionMatrix;
#endif

#if LIGHTING || REFLECTION
varying vec4 v_ViewDir;
varying vec3 v_Normal;
varying vec3 v_Tangent;
varying vec3 v_Bitangent;
varying vec3 v_WorldPos;
#if PUPPET_VIRTUAL_DEPTH && LIGHTING && LIGHTS_SHADOW_MAPPING_QUALITY
varying vec4 v_ShadowWorldPos;
#endif
#if NORMALMAP == 0
varying vec3 v_WorldNormal;
#endif
#elif FOG_COMPUTED && (FOG_DIST || FOG_HEIGHT)
varying vec4 v_ViewDir;
#endif

#if REFLECTION && NORMALMAP || BLENDMODE || CLIPPINGUVS
varying vec3 v_ScreenPos;
#endif

#ifdef SKINNING_ALPHA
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

#if PATHDEFORMATION
	vec2 textureCoordinate = a_TexCoord * g_PathDeformationUVScale;
#if SPRITESHEET
	v_TexCoord.xy = g_Texture0Translation + textureCoordinate.x * g_Texture0Rotation.xy + textureCoordinate.y * g_Texture0Rotation.zw;
#else
	v_TexCoord.xy = textureCoordinate;
#endif
#if PRELIGHTING == 0
	v_PathDistance = a_TexCoordC1.x;
#endif
#else
#if SPRITESHEET
	v_TexCoord.xy = g_Texture0Translation + a_TexCoord.x * g_Texture0Rotation.xy + a_TexCoord.y * g_Texture0Rotation.zw;
#else
	v_TexCoord.xy = a_TexCoord;
#endif
#endif

#if PBRMASKS
	v_TexCoord.zw = vec2(a_TexCoord.x * g_Texture2Resolution.z / g_Texture2Resolution.x,
						a_TexCoord.y * g_Texture2Resolution.w / g_Texture2Resolution.y);
#endif

	vec4 worldPos = mul(vec4(localPos, 1.0), M_MDL);
#if PUPPET_VIRTUAL_DEPTH && LIGHTING && LIGHTS_SHADOW_MAPPING_QUALITY
	vec3 localShadowPos = localPos;
	float shadowReceiverBias = 0.0;
#if SKINNING
	localShadowPos.z += (g_BonesShadowHeight[CASTU(a_PuppetShadowData.x)] + a_PuppetShadowData.y) * g_PuppetShadowHeightScale;
	shadowReceiverBias = length(mul(vec4(0.0, 0.0, g_PuppetShadowHeightScale, 0.0), M_MDL).xyz) * PUPPET_SHADOW_RECEIVER_BIAS_SCALE;
#endif
	v_ShadowWorldPos = vec4(mul(vec4(localShadowPos, 1.0), M_MDL).xyz, shadowReceiverBias);
#endif
	vec3 viewDir = g_EyePosition - worldPos.xyz;

#if LIGHTING || REFLECTION
	vec3 normal = vec3(0, 0, 1.0);

#if PATHDEFORMATION
	normal = a_Normal;
#elif SKINNING
	normal = mul(a_Normal, CAST3X3(g_Bones[a_BlendIndices.x]) * a_BlendWeights.x +
					CAST3X3(g_Bones[a_BlendIndices.y]) * a_BlendWeights.y +
					CAST3X3(g_Bones[a_BlendIndices.z]) * a_BlendWeights.z +
					CAST3X3(g_Bones[a_BlendIndices.w]) * a_BlendWeights.w);
#endif

#if NORMALMAP
	vec4 tangent = vec4(1, 0, 0, 1);

#if PATHDEFORMATION
	tangent = a_Tangent4;
#elif SKINNING
	tangent.w = a_Tangent4.w;
	tangent.xyz = mul(a_Tangent4.xyz, CAST3X3(g_Bones[a_BlendIndices.x]) * a_BlendWeights.x +
					CAST3X3(g_Bones[a_BlendIndices.y]) * a_BlendWeights.y +
					CAST3X3(g_Bones[a_BlendIndices.z]) * a_BlendWeights.z +
					CAST3X3(g_Bones[a_BlendIndices.w]) * a_BlendWeights.w);
#endif

#if PATHDEFORMATION
	v_Tangent = normalize(mul(tangent.xyz, CAST3X3(M_MDL)));
	v_Normal = normalize(mul(normal, M_NML));
	vec3 bitangent = mul(cross(normal, tangent.xyz) * tangent.w, CAST3X3(M_MDL));
	v_Bitangent = normalize(cross(v_Normal, v_Tangent));
	if (dot(v_Bitangent, bitangent) < 0.0)
		v_Bitangent = -v_Bitangent;

#else
	mat3 tangentSpace = BuildTangentSpace(M_NML, normal, tangent);

	v_Tangent = normalize(tangentSpace[0]);
	v_Bitangent = normalize(tangentSpace[1]);
	v_Normal = normalize(tangentSpace[2]);
#endif
	v_WorldPos = worldPos.xyz;
#else

	v_WorldPos = worldPos.xyz;
#if SKINNING || PATHDEFORMATION
	v_WorldNormal = mul(a_Normal, M_NML);
#else
	v_WorldNormal = mul(vec3(0, 0, 1), M_NML);
#endif

#endif
	v_ViewDir.xyz = viewDir;
	v_ViewDir.w = 0.0;
#endif

#if LIGHTING
	gl_Position = mul(worldPos, M_VP);
#else
	gl_Position = mul(vec4(localPos, 1.0), M_MVP);
#endif

#if REFLECTION && NORMALMAP || BLENDMODE || CLIPPINGUVS
	v_ScreenPos = gl_Position.xyw;
#endif

#if PRELIGHTING
#if PATHDEFORMATION
	position = vec3(a_TexCoord, 0.0);
#elif PRELIGHTINGSHEETUV
	position = vec3(a_TexCoord, position.z);
#elif PRELIGHTINGDUALVERTEX
	position = a_PositionC1;
#endif
	gl_Position = mul(vec4(position, 1.0), g_ModelViewProjectionMatrix);
#endif

#if VERTEXCOLOR
	v_Color = a_Color;
#endif

#if FOG_COMPUTED && (FOG_DIST || FOG_HEIGHT)
	v_ViewDir = vec4(viewDir, worldPos.y);
#endif
}
