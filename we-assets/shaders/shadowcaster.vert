
// [COMBO] {"combo":"SKINNING"}
// [COMBO] {"combo":"MORPHING"}
// [COMBO] {"combo":"MORPHING_NORMALS"}
// [COMBO] {"combo":"BONECOUNT"}
// [COMBO] {"combo":"UVSCROLLING"}

#include "base/model_vertex_v1.h"

uniform mat4 g_ViewportViewProjectionMatrices[6];
#if HLSL
in uint gl_InstanceID;
varying uint gl_ViewportIndex;
#else
uniform vec4 g_ViewportShadowRect[6];
varying vec4 v_ShadowRect;
#endif

attribute vec3 a_Position;

#if MORPHING
#if !(HLSL && SHADERVERSION >= 70)
uniform sampler2D g_Texture1; // {"material":"morph"}
uniform vec4 g_Texture1Texel;
#endif
#endif

#if NATIVEBLENDPREP == 2
attribute vec2 a_TexCoord;
varying vec2 v_TexCoord;
#if UVSCROLLING
uniform float g_Time;
uniform vec2 u_UVScrollSpeed; // {"material":"uvscrollspeed"}
#endif
#endif

void main() {
#if NATIVEBLENDPREP == 2
	v_TexCoord = a_TexCoord;
#if UVSCROLLING
	v_TexCoord += g_Time * u_UVScrollSpeed;
#endif
#endif

	vec3 localPos = a_Position;

#if MORPHING
	ApplyMorphPosition(CASTU(gl_VertexID), MAKE_MORPH_SAMPLER_ARGUMENT(g_Texture1), MAKE_MORPH_TEXEL_ARGUMENT(g_Texture1Texel), g_MorphOffsets, g_MorphWeights, localPos);
#endif

	vec4 worldPos;
#if SKINNING
	ApplySkinningPosition(localPos, a_BlendIndices, a_BlendWeights, worldPos);
#else
	ApplyPosition(localPos, worldPos);
#endif

	gl_Position = mul(worldPos, g_ViewportViewProjectionMatrices[gl_InstanceID]);
#if HLSL
	gl_ViewportIndex = gl_InstanceID;
#else
	v_ShadowRect = g_ViewportShadowRect[gl_InstanceID];
#endif
}
