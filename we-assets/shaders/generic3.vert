
#include "base/model_vertex_v1.h"

uniform mat4 g_ViewProjectionMatrix;
uniform vec3 g_EyePosition;

attribute vec3 a_Position;
attribute vec3 a_Normal;
attribute vec2 a_TexCoord;

varying vec4 v_ViewDir;
varying vec2 v_TexCoord;
varying vec3 v_LightAmbientColor;

#if LIGHTING || REFLECTION
#if NORMALMAP
varying vec3 v_Normal;
varying vec3 v_Tangent;
varying vec3 v_Bitangent;
#else
varying vec3 v_WorldNormal;
#endif
varying vec3 v_WorldPos;
#endif

#if REFLECTION
varying vec3 v_ScreenPos;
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
	ApplyMorphPositionNormal(CASTU(gl_VertexID), MAKE_MORPH_SAMPLER_ARGUMENT(g_Texture5), MAKE_MORPH_TEXEL_ARGUMENT(g_Texture5Texel), g_MorphOffsets, g_MorphWeights, localPos, localNormal);
#endif

	vec4 worldPos;
	vec3 worldNormal;
#if SKINNING
	ApplySkinningPositionNormal(localPos, localNormal, a_BlendIndices, a_BlendWeights, worldPos, worldNormal);
#else
	ApplyPositionNormal(localPos, localNormal, worldPos, worldNormal);
#endif

	gl_Position = mul(worldPos, g_ViewProjectionMatrix);

	vec3 normal = normalize(worldNormal);

	v_TexCoord.xy = a_TexCoord;
	v_ViewDir.xyz = g_EyePosition - worldPos.xyz;
	v_ViewDir.w = worldPos.y;

#if LIGHTING || REFLECTION
	v_WorldPos = worldPos.xyz;
#if NORMALMAP
#if SKINNING
	ApplySkinningTangentSpace(localNormal, a_Tangent4, a_BlendIndices, a_BlendWeights, v_Tangent, v_Bitangent);
#else
	ApplyTangentSpace(localNormal, a_Tangent4, v_Tangent, v_Bitangent);
#endif

	v_Tangent = normalize(v_Tangent);
	v_Bitangent = normalize(v_Bitangent);
	v_Normal = normal;
#else
	v_WorldNormal = normal;
#endif
#endif

#if REFLECTION
	ClipSpaceToScreenSpace(gl_Position, v_ScreenPos);
#endif

	v_LightAmbientColor = ApplyAmbientLighting(normal);
}
