
#include "common_particles.h"

in vec3 v_Rotation;
in vec4 v_Color;
in vec4 gl_Position;

#if THICKFORMAT
in vec4 v_VelocityLifetime;
#endif

#if SPRITESHEET
out vec4 v_TexCoord;
out vec2 v_TexCoordBlend;
#else
out vec3 v_TexCoord;
#endif

#if REFRACT || SOFTBLENDING
out vec4 v_ScreenCoord;
#endif

#if REFRACT && NORMALMAP
out vec4 v_ScreenTangents;
#endif

out vec4 v_Color;
out vec4 gl_Position;

#if FOG_DIST || FOG_HEIGHT || LIGHTING
uniform mat4 g_ModelMatrix;
out vec4 v_ViewDir;
#endif

#if LIGHTING
out vec3 v_WorldPos;
out vec3 v_WorldRight;
#endif

#if SPRITESHEET
PS_INPUT CreateParticleVertex(vec2 sprite, float blend, vec4 uvs, float textureRatio, in VS_OUTPUT IN, vec3 right, vec3 up)
#else
PS_INPUT CreateParticleVertex(vec2 sprite, float blend, vec2 uvs, float textureRatio, in VS_OUTPUT IN, vec3 right, vec3 up)
#endif
{
	PS_INPUT v;

	vec3 position = ComputeParticlePosition(sprite, textureRatio, IN.gl_Position, right, up);
	float nearFade;

	v.gl_Position = ComputeParticleProjectedPosition(position, nearFade);
#if SPRITESHEET
	v.v_TexCoord = uvs;
#else
	v.v_TexCoord.xy = uvs;
	v.v_TexCoord.z = nearFade;
#endif
	v.v_Color = IN.v_Color;

#if SPRITESHEET
	v.v_TexCoordBlend = vec2(blend, nearFade);
#endif

#if REFRACT && NORMALMAP
	//ComputeScreenRefractionTangents(v.gl_Position, mRotation, v.v_ScreenCoord, v.v_ScreenTangents);
	ComputeScreenRefractionTangents(v.gl_Position, right, up, v.v_ScreenCoord, v.v_ScreenTangents);
#elif REFRACT || SOFTBLENDING
	ComputeScreenRefractionCoord(v.gl_Position, v.v_ScreenCoord);
#endif

#if FOG_DIST || FOG_HEIGHT || LIGHTING
	vec3 worldPos = mul(vec4(position, 1.0), g_ModelMatrix).xyz;
	v.v_ViewDir.xyz = g_EyePosition - worldPos.xyz;
	v.v_ViewDir.w = worldPos.y;
#endif

#if LIGHTING
	v.v_WorldPos = worldPos;
	v.v_WorldRight = mul(right, CAST3X3(g_ModelMatrix)).xyz;
#endif

	return v;
}

[maxvertexcount(4)]
void main() {

	vec3 uvOffsets = vec3(1, 1, 0);
	float spriteBlend = 0.0;

#if SPRITESHEET
	float textureRatio = g_RenderVar1.w;
	vec4 uvs;
	ComputeSpriteFrame(IN[0].v_VelocityLifetime.w, uvs, uvOffsets.xy, spriteBlend);
#else
	vec2 uvs = vec2(0, 0);
	float textureRatio = g_Texture0Resolution.y / g_Texture0Resolution.x;
#endif

	// Compute tangent vectors
	vec3 right, up;
#if TRAILRENDERER
	ComputeParticleTrailTangents(IN[0].gl_Position, IN[0].v_VelocityLifetime.xyz, right, up);
#else
	ComputeParticleTangents(IN[0].v_Rotation, right, up);
#endif

	OUT.Append(CreateParticleVertex(vec2(0, 0), spriteBlend, uvs,                  textureRatio, IN[0], right, up));
	OUT.Append(CreateParticleVertex(vec2(0, 1), spriteBlend, uvs + uvOffsets.zyzy, textureRatio, IN[0], right, up));
	OUT.Append(CreateParticleVertex(vec2(1, 0), spriteBlend, uvs + uvOffsets.xzxz, textureRatio, IN[0], right, up));
	OUT.Append(CreateParticleVertex(vec2(1, 1), spriteBlend, uvs + uvOffsets.xyxy, textureRatio, IN[0], right, up));
}
