
// [COMBO] {"material":"ui_editor_properties_uv_scrolling","combo":"UVSCROLLING","default":0}
// [COMBO] {"material":"ui_editor_properties_vertex_colors","combo":"VERTEXCOLOR","default":0,"hidden":true}
// [COMBO] {"combo":"SPRITE","default":0,"hidden":true}

#include "common_billboard.h"

uniform mat4 g_ViewProjectionMatrix;

#if UVSCROLLING
uniform float g_Time;
uniform vec2 u_UVScrollSpeed; // {"material":"uvscrollspeed","label":"ui_editor_properties_scroll_speed","default":"0 0","group":"ui_editor_properties_uv_scrolling"}
#endif

attribute vec3 a_Position;
#if !SPRITE
attribute vec3 a_PositionC1;
attribute vec3 a_Normal;
#endif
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
#if PBRMASKS
uniform vec4 g_Texture2Resolution;
varying vec4 v_TexCoord;
#else
varying vec2 v_TexCoord;
#endif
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

void main()
{
#if SPRITE
	vec3 localOffset = vec3(a_TexCoord.x - 0.5, 0.5 - a_TexCoord.y, 0.0);
	vec4 worldPos = mul(vec4(localOffset, 1.0), g_AltModelMatrix);
	vec3 worldAxisX = mul(vec4(1.0, 0.0, 0.0, 0.0), g_AltModelMatrix).xyz;
	vec3 worldAxisY = mul(vec4(0.0, 1.0, 0.0, 0.0), g_AltModelMatrix).xyz;
	vec3 worldAxisZ = mul(vec4(0.0, 0.0, 1.0, 0.0), g_AltModelMatrix).xyz;
	vec3 normal = -NormalizeBillboardDirection(worldAxisZ);
#else
	uint boneIndex = 0u;
#if SKINNING
	boneIndex = a_BlendIndices.x;
#endif
	mat3 facingFrame;
	vec3 scale;
	vec4 worldPos = ApplyBillboardPosition(a_PositionC1, boneIndex, facingFrame, scale);
	vec3 bindAxisX = mul(vec4(1.0, 0.0, 0.0, 0.0), g_AltModelMatrix).xyz;
	vec3 bindAxisY = mul(vec4(0.0, 1.0, 0.0, 0.0), g_AltModelMatrix).xyz;
	vec3 bindAxisZ = mul(vec4(0.0, 0.0, 1.0, 0.0), g_AltModelMatrix).xyz;
	vec3 localNormal = vec3(dot(a_Normal, bindAxisX), dot(a_Normal, bindAxisY), dot(a_Normal, bindAxisZ));
	vec3 scaledNormal = localNormal / max(scale, CAST3(0.000001));
	vec3 normal = NormalizeBillboardDirection(mul(scaledNormal, facingFrame));
#endif

	gl_Position = mul(worldPos, g_ViewProjectionMatrix);

#if SOFTBLENDING
	v_ScreenCoord = gl_Position;
#ifdef HLSL
	v_ScreenCoord.y = -v_ScreenCoord.y;
#endif
#endif

	v_TexCoord.xy = a_TexCoord;
#if UVSCROLLING
	v_TexCoord.xy += g_Time * u_UVScrollSpeed;
#endif
#if PBRMASKS
	v_TexCoord.zw = v_TexCoord.xy * g_Texture2Resolution.zw / g_Texture2Resolution.xy;
#endif
#if LIGHTING || REFLECTION || MATERIALFOG || FOG_HEIGHT || FOG_DIST
	v_ViewDir.xyz = g_EyePosition - worldPos.xyz;
	v_ViewDir.w = worldPos.y;
#endif

#if LIGHTING || REFLECTION
	v_WorldPos = worldPos.xyz;
	v_WorldNormal = normal;
#if NORMALMAP
#if SPRITE
	// Derivatives follow the quad's UV orientation, including inherited mirroring.
	v_Tangent = NormalizeBillboardDirection(worldAxisX);
	v_Bitangent = -NormalizeBillboardDirection(worldAxisY);
#else
	// Recover the tangent in the same local frame as POSITION3C1. The bind frame
	// is nonsingular even when an animated scale collapses the current sprite.
	vec3 bindCofactorX = cross(bindAxisY, bindAxisZ);
	vec3 bindCofactorY = cross(bindAxisZ, bindAxisX);
	vec3 bindCofactorZ = cross(bindAxisX, bindAxisY);
	float bindDeterminant = dot(bindAxisX, bindCofactorX);
	vec3 localTangent = vec3(dot(a_Tangent4.xyz, bindCofactorX),
		dot(a_Tangent4.xyz, bindCofactorY), dot(a_Tangent4.xyz, bindCofactorZ)) / bindDeterminant;
	localTangent *= scale;
	v_Tangent = NormalizeBillboardDirection(mul(localTangent, facingFrame));
	float tangentHandedness = a_Tangent4.w * sign(bindDeterminant) * sign(dot(cross(facingFrame[0], facingFrame[1]), facingFrame[2]));
	v_Bitangent = NormalizeBillboardDirection(cross(normal, v_Tangent)) * tangentHandedness;
#endif
#endif
#endif

#if REFLECTION || SCENESSAO
	v_ScreenPos = gl_Position.xyw;
#endif

#if VERTEXCOLOR
	v_VertexColor = a_Color4u;
#elif LIGHTING
	v_LightAmbientColor = mix(mix(g_LightSkylightColor, g_LightAmbientColor, normal.y * 0.5 + 0.5),
		g_LightAmbientColor, saturate(g_RenderVar0.x));
#endif
}
