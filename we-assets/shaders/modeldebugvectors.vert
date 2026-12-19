// [COMBO] {"combo":"SKINNING"}
// [COMBO] {"combo":"MORPHING"}
// [COMBO] {"combo":"MORPHING_NORMALS"}
// [COMBO] {"combo":"BONECOUNT"}
// [COMBO] {"combo":"HAS_TANGENT"}

#include "base/model_vertex_v1.h"

uniform mat4 g_ViewProjectionMatrix;
uniform float u_VectorScale; // {"material":"vectorscale","default":1,"hidden":true}
uniform float u_VectorType; // {"material":"vectortype","default":0,"hidden":true}

attribute vec3 a_Position;
attribute vec3 a_Normal;
#if HAS_TANGENT
attribute vec4 a_Tangent4;
#endif

#if HLSL && !MORPHING
in uint gl_VertexID;
#endif

#if MORPHING
#if !(HLSL && SHADERVERSION >= 70)
uniform sampler2D g_Texture5; // {"material":"morph","hidden":true}
uniform vec4 g_Texture5Texel;
#endif
#endif

void main() {
	vec3 localPos = a_Position;
	vec3 localNormal = a_Normal;

#if MORPHING
	ApplyMorphPositionNormal(CASTU(gl_VertexID) / 2u, MAKE_MORPH_SAMPLER_ARGUMENT(g_Texture5), MAKE_MORPH_TEXEL_ARGUMENT(g_Texture5Texel), g_MorphOffsets, g_MorphWeights, localPos, localNormal);
#endif

	vec4 worldPos;
	vec3 worldNormal;
#if SKINNING
	ApplySkinningPositionNormal(localPos, localNormal, a_BlendIndices, a_BlendWeights, worldPos, worldNormal);
#else
	ApplyPositionNormal(localPos, localNormal, worldPos, worldNormal);
#endif

	vec3 worldVector = normalize(worldNormal);
#if HAS_TANGENT
	if (u_VectorType > 0.5)
	{
		vec3 worldTangent;
		vec3 worldBitangent;
#if SKINNING
		ApplySkinningTangentSpace(localNormal, a_Tangent4, a_BlendIndices, a_BlendWeights, worldTangent, worldBitangent);
#else
		ApplyTangentSpace(localNormal, a_Tangent4, worldTangent, worldBitangent);
#endif
		worldVector = u_VectorType < 1.5 ? normalize(worldTangent) : normalize(worldBitangent);
	}
#endif

	float endpoint = CASTF(CASTU(gl_VertexID) % 2u);
	worldPos.xyz += worldVector * u_VectorScale * endpoint;
	gl_Position = mul(worldPos, g_ViewProjectionMatrix);
}
