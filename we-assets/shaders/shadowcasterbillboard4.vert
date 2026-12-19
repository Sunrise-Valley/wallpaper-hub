
// [COMBO] {"combo":"SKINNING"}
// [COMBO] {"combo":"BONECOUNT"}
// [COMBO] {"combo":"VERTEXCOLOR"}
// [COMBO] {"combo":"UVSCROLLING"}

uniform mat4 g_ViewportViewProjectionMatrices[6];
#if HLSL
in uint gl_InstanceID;
varying uint gl_ViewportIndex;
#else
uniform vec4 g_ViewportShadowRect[6];
varying vec4 v_ShadowRect;
#endif

#define BILLBOARD_SHADOW_PASS 1
#include "common_billboard.h"

attribute vec3 a_PositionC1;

#if NATIVEBLENDPREP == 2
attribute vec2 a_TexCoord;
varying vec2 v_TexCoord;
#if VERTEXCOLOR
attribute vec4 a_Color4u;
varying vec4 v_VertexColor;
#endif
#if UVSCROLLING
uniform float g_Time;
uniform vec2 u_UVScrollSpeed; // {"material":"uvscrollspeed"}
#endif
#endif

void main()
{
	uint boneIndex = 0u;
#if SKINNING
	boneIndex = a_BlendIndices.x;
#endif
	mat3 facingFrame;
	vec3 scale;
	vec4 worldPos = ApplyBillboardPosition(a_PositionC1, boneIndex,
		g_ViewportViewProjectionMatrices[gl_InstanceID], facingFrame, scale);
	gl_Position = mul(worldPos, g_ViewportViewProjectionMatrices[gl_InstanceID]);
#if HLSL
	gl_ViewportIndex = gl_InstanceID;
#else
	v_ShadowRect = g_ViewportShadowRect[gl_InstanceID];
#endif

#if NATIVEBLENDPREP == 2
	v_TexCoord = a_TexCoord;
#if UVSCROLLING
	v_TexCoord += g_Time * u_UVScrollSpeed;
#endif
#if VERTEXCOLOR
	v_VertexColor = a_Color4u;
#endif
#endif
}
