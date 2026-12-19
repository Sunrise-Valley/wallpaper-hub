
#include "base/model_vertex_v1.h"
#include "common_normal.h"

uniform vec3 g_EyePosition;
uniform mat4 g_ViewProjectionMatrix;

attribute vec3 a_Position;
attribute vec3 a_Normal;
attribute vec2 a_TexCoord;
#if HLSL
in uint gl_InstanceID;
#endif

varying vec4 v_WorldNormal;
varying vec4 v_ViewDir;

varying vec2 v_TexCoord;
varying vec3 v_LightAmbientColor;

#if LIGHTING || REFLECTION
#if NORMALMAP
varying vec3 v_Tangent;
varying vec3 v_Bitangent;
#else
#endif
varying vec3 v_WorldPos;
#endif

#if REFLECTION || SCENESSAO
varying vec3 v_ScreenPos;
#endif

#if MORPHING
#if !(HLSL && SHADERVERSION >= 70)
uniform sampler2D g_Texture5; // {"material":"morph","hidden":true}
uniform vec4 g_Texture5Texel;
#endif
#endif

uniform sampler2D g_Texture0; // {"material":"albedo","label":"ui_editor_properties_albedo","default":"util/white"}
#if NORMALMAP
uniform sampler2D g_Texture1; // {"label":"ui_editor_properties_normal_map","format":"normalmap","formatcombo":true,"combo":"NORMALMAP"}
#endif

// <Fur additions
uniform float g_FurDistance; // {"material":"furdistance","label":"ui_editor_properties_distance","default":1,"range":[0.001, 3],"group":"ui_editor_properties_fur"}
uniform float g_FurFlow; // {"material":"furflow","label":"ui_editor_properties_flow","default":10.0,"range":[-20.0, 20.0],"group":"ui_editor_properties_fur"}
// Fur additions>

void main() {
	vec3 localPos = a_Position;
	vec3 localNormal = a_Normal;

#if MORPHING
	ApplyMorphPositionNormal(CASTU(gl_VertexID), MAKE_MORPH_SAMPLER_ARGUMENT(g_Texture5), MAKE_MORPH_TEXEL_ARGUMENT(g_Texture5Texel), g_MorphOffsets, g_MorphWeights, localPos, localNormal);
#endif

	// <Fur additions
	// Offset in model space so skinning and model scaling also transform the fur.
	float furDistance = texSample2DLod(g_Texture0, a_TexCoord.xy, 0.0).a;
	float furLayer = CASTF(gl_InstanceID) / (CASTF(INSTANCECOUNT) - 1.0);
	v_WorldNormal.w = (1.0 - exp2(-3.0 * furLayer)) * (8.0 / 7.0);
	localPos += localNormal * v_WorldNormal.w * g_FurDistance * furDistance;
#if NORMALMAP
	vec2 groomingDirection = DecompressNormalXY(texSample2DLod(g_Texture1, a_TexCoord.xy, 3.0));
	localPos += mul(vec3(groomingDirection, 0.0), BuildTangentSpace(localNormal, a_Tangent4)) *
		v_WorldNormal.w * v_WorldNormal.w * g_FurFlow * g_FurDistance * furDistance * sin(furLayer * 3.14 * 0.5);
#endif
	// Fur additions>

	vec4 worldPos;
	vec3 worldNormal;
#if SKINNING
	ApplySkinningPositionNormal(localPos, localNormal, a_BlendIndices, a_BlendWeights, worldPos, worldNormal);
#else
	ApplyPositionNormal(localPos, localNormal, worldPos, worldNormal);
#endif

#if NORMALMAP
	vec3 worldTangent;
	vec3 worldBitangent;
#if SKINNING
	ApplySkinningTangentSpace(localNormal, a_Tangent4, a_BlendIndices, a_BlendWeights, worldTangent, worldBitangent);
#else
	ApplyTangentSpace(localNormal, a_Tangent4, worldTangent, worldBitangent);
#endif
#endif

	gl_Position = mul(worldPos, g_ViewProjectionMatrix);

	v_TexCoord.xy = a_TexCoord;
	v_ViewDir.xyz = g_EyePosition - worldPos.xyz;
	v_ViewDir.w = worldPos.y;

#if LIGHTING || REFLECTION
	v_WorldPos = worldPos.xyz;

#if NORMALMAP
	v_Tangent = worldTangent;
	v_Bitangent = worldBitangent;
#endif

#endif

	v_WorldNormal.xyz = worldNormal;

#if REFLECTION || SCENESSAO
	v_ScreenPos = gl_Position.xyw;
#endif

	v_LightAmbientColor = ApplyAmbientLighting(worldNormal);
}
