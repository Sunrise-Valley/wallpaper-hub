#include "common_vertex.h"

#if SPRITE && !BILLBOARD_SHADOW_PASS
uniform vec3 g_LightAmbientColor;
uniform vec3 g_LightSkylightColor;
#else
#include "base/model_vertex_v1.h"
#endif

// Models use a bind-space frame and the skin palette; Sprite supplies the final world frame.
uniform mat4 g_AltModelMatrix;

// x: lighting-incidence override; y: parent-relative axial facing.
uniform vec4 g_RenderVar0;

#if !SPRITE || BILLBOARD_SHADOW_PASS
// xyz: attachment up axis in model bind space, independent of the billboard-local frame.
uniform vec4 g_RenderVar1;
#endif

#if BILLBOARD_SHADOW_PASS
// Recover light-facing directions from the existing per-viewport shadow matrix.
// No light metadata or camera-facing state is needed alongside instanced views.

vec3 CalculateBillboardShadowDirection(in vec3 worldPivot, in mat4 viewportViewProjection)
{
	// Unit-vector multiplication is independent of GLSL/HLSL matrix indexing conventions.
	vec4 columnX = mul(vec4(1.0, 0.0, 0.0, 0.0), viewportViewProjection);
	vec4 columnY = mul(vec4(0.0, 1.0, 0.0, 0.0), viewportViewProjection);
	vec4 columnZ = mul(vec4(0.0, 0.0, 1.0, 0.0), viewportViewProjection);
	vec3 rowX = vec3(columnX.x, columnY.x, columnZ.x);
	vec3 rowY = vec3(columnX.y, columnY.y, columnZ.y);
	vec3 rowW = vec3(columnX.w, columnY.w, columnZ.w);
	vec3 direction;
	if (dot(rowW, rowW) > 0.0)
	{
		vec4 clip = mul(vec4(worldPivot, 1.0), viewportViewProjection);
		vec3 cofactorX = cross(rowY, rowW);
		vec3 cofactorY = cross(rowW, rowX);
		vec3 cofactorW = cross(rowX, rowY);

		// adj(A) * clip = det(A) * (pivot - light), where A contains rows X/Y/W.
		// Atlas offsets cancel, including GL's Y inversion after determinant correction.
		// Unlike NDC gradients, this remains valid at clip.w == 0 and gives the same
		// ray on every cube face without using a face-dependent orientation basis.
		direction = cofactorX * clip.x + cofactorY * clip.y + cofactorW * clip.w;
		if (dot(rowX, cofactorX) < 0.0)
			direction = -direction;
	}
	else
	{
		// Orthographic depth is linear along the directional light's forward axis.
		direction = vec3(columnX.z, columnY.z, columnZ.z);
#if REVERSEDEPTH
		direction = -direction;
#endif
	}

	float lengthSquared = dot(direction, direction);
	return lengthSquared > 0.0 ? direction / sqrt(lengthSquared) : vec3(0.0, 0.0, -1.0);
}
#else
uniform vec3 g_EyePosition;
uniform vec3 g_ViewRight;
uniform vec3 g_ViewUp;
uniform vec3 g_ViewForward;
#endif

vec3 NormalizeBillboardDirection(in vec3 direction)
{
	return direction / sqrt(max(dot(direction, direction), 0.000000000001));
}

// Shared attachment, scale and facing calculation for visible and shadow geometry.
#if !SPRITE || BILLBOARD_SHADOW_PASS
vec4 ApplyBillboardPosition(in vec3 localOffset, in uint boneIndex,
#if BILLBOARD_SHADOW_PASS
	in mat4 viewportViewProjection,
#endif
	out mat3 facingFrame, out vec3 scale)
{
	vec3 bindAxisX = mul(vec4(1.0, 0.0, 0.0, 0.0), g_AltModelMatrix).xyz;
	vec3 bindAxisY = mul(vec4(0.0, 1.0, 0.0, 0.0), g_AltModelMatrix).xyz;
	vec3 bindAxisZ = mul(vec4(0.0, 0.0, 1.0, 0.0), g_AltModelMatrix).xyz;
	vec4 worldPivot = mul(vec4(0.0, 0.0, 0.0, 1.0), g_AltModelMatrix);
	vec3 worldAxisX = bindAxisX;
	vec3 worldAxisY = bindAxisY;
	vec3 worldAxisZ = bindAxisZ;

#if SKINNING
	// Every billboard vertex is rigidly attached to the same bone, validated on import.
	mat4x3 boneTransform = g_Bones[boneIndex];
	worldPivot.xyz = mul(worldPivot, boneTransform);
	worldAxisX = mul(vec4(worldAxisX, 0.0), boneTransform);
	worldAxisY = mul(vec4(worldAxisY, 0.0), boneTransform);
	worldAxisZ = mul(vec4(worldAxisZ, 0.0), boneTransform);
#endif

	worldPivot = mul(worldPivot, g_ModelMatrix);
	worldAxisX = mul(vec4(worldAxisX, 0.0), g_ModelMatrix).xyz;
	worldAxisY = mul(vec4(worldAxisY, 0.0), g_ModelMatrix).xyz;
	worldAxisZ = mul(vec4(worldAxisZ, 0.0), g_ModelMatrix).xyz;
	scale = vec3(length(worldAxisX), length(worldAxisY), length(worldAxisZ));

	// Assign inherited reflection parity to the horizontal axis. A new negative
	// animation scale changes winding, just as it does on an ordinary model.
	// A singular frame uses positive parity: if only the depth axis collapses,
	// the matrix no longer identifies the horizontal reflection.
	float handedness = dot(cross(worldAxisX, worldAxisY), worldAxisZ) < 0.0 ? -1.0 : 1.0;
#if BILLBOARD_SHADOW_PASS
	vec3 viewDirection = CalculateBillboardShadowDirection(worldPivot.xyz, viewportViewProjection);
#endif
	vec3 right;
	vec3 up;
	vec3 forward;
	if (g_RenderVar0.y > 0.5)
	{
		up = g_RenderVar1.xyz;
#if SKINNING
		up = mul(vec4(up, 0.0), boneTransform);
#endif
		up = mul(vec4(up, 0.0), g_ModelMatrix).xyz;

		// A collapsed attachment axis has no direction; choose a stable world up.
		if (dot(up, up) < 0.000000000001)
			up = vec3(0.0, 1.0, 0.0);

		up = NormalizeBillboardDirection(up);
#if BILLBOARD_SHADOW_PASS
		forward = viewDirection;
#else
		forward = worldPivot.xyz - g_EyePosition;
#endif
		float viewDistanceSquared = dot(forward, forward);
		forward -= up * dot(forward, up);
		if (dot(forward, forward) < max(0.000000000001, viewDistanceSquared * 0.000000000001))
		{
			// Looking along the axis cannot determine yaw. Use a deterministic perpendicular.
			forward = abs(up.y) < 0.999 ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
			forward -= up * dot(forward, up);
		}

		forward = NormalizeBillboardDirection(forward);
		right = NormalizeBillboardDirection(cross(forward, up)) * handedness;
	}
	else
	{
#if BILLBOARD_SHADOW_PASS
		forward = viewDirection;
		// Use one roll convention across all six faces of a point-light shadow map.
		up = abs(forward.y) < 0.999 ? vec3(0.0, 1.0, 0.0) : vec3(0.0, 0.0, 1.0);
		right = NormalizeBillboardDirection(cross(forward, up));
		up = NormalizeBillboardDirection(cross(right, forward));
		right *= handedness;
#else
		right = NormalizeBillboardDirection(g_ViewRight) * handedness;
		up = NormalizeBillboardDirection(g_ViewUp);
		forward = NormalizeBillboardDirection(g_ViewForward);
#endif
	}

	facingFrame = mat3(right, up, forward);
	return vec4(worldPivot.xyz + mul(localOffset * scale, facingFrame), 1.0);
}
#endif
