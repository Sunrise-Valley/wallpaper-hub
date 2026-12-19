// [COMBO] {"combo":"PHOTO_DEPTH_CLIP","default":0,"hidden":true}

uniform mat4 g_ModelViewProjectionMatrix;
uniform mat4 g_ModelViewProjectionMatrixInverse;
uniform float u_FogFarHeight; // {"material":"fogfarheight","hidden":true,"default":5}
uniform float u_FogMaxHeight; // {"material":"fogmaxheight","label":"ui_browse_quickeffect_reactivefog_height","default":50,"range":[10,80]}
uniform float u_FogRelief; // {"material":"fogrelief","hidden":true}
uniform sampler2D g_Texture0; // {"hidden":true}

attribute vec3 a_Position;
attribute vec3 a_Normal;
attribute vec4 a_Tangent4;
attribute vec4 a_TexCoordVec4;
attribute vec4 a_Color4u;

varying vec4 v_ExitPrism;
varying vec4 v_EyePrism;
varying vec3 v_RefBaryLift;
varying vec4 v_RefField;
varying vec3 v_ViewRay;
varying vec3 v_PhotoCoord;
varying vec4 v_PhotoReference;

void main() {
	float corner = a_TexCoordVec4.z;
	float top = step(3.0, corner);
	float baseCorner = corner - 3.0 * top;
	vec2 bary = vec2(1.0 - abs(baseCorner - 1.0), step(1.5, baseCorner));
	vec2 heights = max(vec2(u_FogFarHeight, u_FogMaxHeight), vec2(0.0, 0.0));
	float ceiling = mix(heights.x, heights.y, a_TexCoordVec4.w);
	vec3 ab = a_Normal, ac = a_Tangent4.xyz;
	vec2 refBary = mix(vec2(bary.y, 1.0 - bary.x - bary.y), bary, top);
	vec2 refOffset = refBary - bary;
	float ceilingSlopeZ = a_Tangent4.w * (heights.y - heights.x);
	float refCeiling = ceiling + dot(refOffset, vec2(ab.z, ac.z)) * ceilingSlopeZ;
	float density = clamp(texSample2DLod(g_Texture0, a_Color4u.xy / max(a_Color4u.z, 0.000001), 0.0).r, 0.0, 1.0);
	const float vertexLiftScale = 0.25;
	float lift = vertexLiftScale * refCeiling * density * density;
	float vertexHeight = mix(-u_FogRelief * ceiling, ceiling + lift, top);
	vec3 position = a_Position + vec3(0.0, vertexHeight, 0.0);
	gl_Position = mul(vec4(position, 1.0), g_ModelViewProjectionMatrix);

	vec4 eye = mul(vec4(0.0, 0.0, 1.0, 0.0), g_ModelViewProjectionMatrixInverse);
	vec3 toEye = eye.xyz / eye.w - a_Position;
	v_ViewRay = vec3(-toEye.x, vertexHeight - toEye.y, -toEye.z);
	float det = ab.z * ac.x - ab.x * ac.z;
	vec2 baryOffset = vec2(toEye.z * ac.x - toEye.x * ac.z, ab.z * toEye.x - ab.x * toEye.z) / det;
	v_ExitPrism = vec4(bary, vertexHeight, ceiling);
	v_EyePrism = vec4(bary + baryOffset, toEye.y - dot(baryOffset, vec2(ab.y, ac.y)),
		ceiling + toEye.z * ceilingSlopeZ);
	v_RefBaryLift = vec3(refBary, lift);
	v_RefField = a_Color4u;
	vec3 refFloor = a_Position + ab * refOffset.x + ac * refOffset.y;
	vec4 refClip = mul(vec4(refFloor, 1.0), g_ModelViewProjectionMatrix);
	v_PhotoReference = vec4(refClip.xy / refClip.w, a_TexCoordVec4.xy);
	v_PhotoCoord = vec3(gl_Position.xy, gl_Position.w);
#if PHOTO_DEPTH_CLIP
	vec4 originClip = mul(vec4(0.0, 0.0, 0.0, 1.0), g_ModelViewProjectionMatrix);
	v_PhotoCoord /= max(originClip.w, 12.0);
#endif
}
