
// [COMBO] {"material":"ui_editor_properties_uv_scrolling","combo":"UVSCROLLING","default":0}
// [COMBO] {"material":"ui_editor_properties_vertex_colors","combo":"VERTEXCOLOR","default":0,"hidden":true}

#include "base/model_vertex_v1.h"

uniform mat4 g_ViewProjectionMatrix;
uniform vec3 g_EyePosition;

#if UVSCROLLING
uniform float g_Time;
uniform vec2 u_UVScrollSpeed; // {"material":"uvscrollspeed","label":"ui_editor_properties_scroll_speed","default":"0 0","group":"ui_editor_properties_uv_scrolling"}
#endif

attribute vec3 a_Position;
attribute vec3 a_Normal;
attribute vec2 a_TexCoord;
#if VERTEXCOLOR
attribute vec4 a_Color4u;
varying vec4 v_VertexColor;
#elif LIGHTING
varying vec3 v_LightAmbientColor;
#endif

#if LIGHTING || REFLECTION || MATERIALFOG || FOG_HEIGHT || FOG_DIST
varying vec4 v_ViewDir;
#endif
varying vec2 v_TexCoord;
#if SOFTBLENDING
varying vec4 v_ScreenCoord;
#endif

#if LIGHTING || REFLECTION
#if NORMALMAP
varying vec3 v_Tangent;
varying vec3 v_Bitangent;
#endif
varying vec3 v_WorldNormal;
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

#if SOFTBLENDING
	v_ScreenCoord = gl_Position;
#ifdef HLSL
	v_ScreenCoord.y = -v_ScreenCoord.y;
#endif
#endif

	vec3 normal = normalize(worldNormal);

	v_TexCoord.xy = a_TexCoord;
#if UVSCROLLING
	v_TexCoord.xy += g_Time * u_UVScrollSpeed;
#endif
#if LIGHTING || REFLECTION || MATERIALFOG || FOG_HEIGHT || FOG_DIST
	v_ViewDir.xyz = g_EyePosition - worldPos.xyz;
	v_ViewDir.w = worldPos.y;
#endif

#if LIGHTING || REFLECTION
	v_WorldPos = worldPos.xyz;
	v_WorldNormal = normal;
#if NORMALMAP
#if SKINNING
	ApplySkinningTangentSpace(localNormal, a_Tangent4, a_BlendIndices, a_BlendWeights, v_Tangent, v_Bitangent);
#else
	ApplyTangentSpace(localNormal, a_Tangent4, v_Tangent, v_Bitangent);
#endif

#endif
#endif

#if REFLECTION || SCENESSAO
	v_ScreenPos = gl_Position.xyw;
#endif

#if VERTEXCOLOR
	v_VertexColor = a_Color4u;
#elif LIGHTING
	v_LightAmbientColor = ApplyAmbientLighting(normal);
#endif
}
