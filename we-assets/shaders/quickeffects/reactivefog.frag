// [COMBO] {"combo":"PHOTO_DEPTH_CLIP","default":0,"hidden":true}

uniform sampler2D g_Texture0; // {"hidden":true}
#if PHOTO_DEPTH_CLIP
uniform sampler2D g_Texture1; // {"hidden":true}
#endif
uniform sampler2D g_Texture2; // {"hidden":true}
uniform mat4 g_ModelViewProjectionMatrix;

uniform float u_Brightness; // {"material":"brightness","label":"ui_editor_properties_brightness","default":1.0,"range":[0.01,5.0]}
uniform float u_Alpha; // {"material":"opacity","label":"ui_editor_properties_opacity","default":1.0,"range":[0.01,1.0]}
uniform float u_Feather; // {"material":"feather","label":"ui_editor_properties_feather","default":1.0,"range":[0.01,1.0]}
uniform float u_Extinction; // {"material":"extinction","label":"ui_editor_properties_density","default":0.06,"range":[0.0,0.2]}
uniform vec3 u_FogColor; // {"material":"fogcolor","label":"ui_editor_properties_color","type":"color","default":"1 1 1"}
uniform float u_FogRelief; // {"material":"fogrelief","hidden":true}

varying vec4 v_ExitPrism;
varying vec4 v_EyePrism;
varying vec3 v_RefBaryLift;
varying vec4 v_RefField;
varying vec3 v_ViewRay;
varying vec3 v_PhotoCoord;
varying vec4 v_PhotoReference;

#define FOG_BINARY_STEPS 13
// Six ground-light lookups cover the 16 march steps.
#define FOG_LINEAR_STEPS 16
#define FOG_STEPS_PER_LIGHT 3

vec2 SampleFogDensity(vec3 field) {
	float density = texSample2DLod(g_Texture0, field.xy / max(field.z, 0.000001), 0.0).r;
	float heightFraction = clamp(density, 0.0, 1.0);
	return vec2(density, pow(heightFraction, 3));
}

float FogSurfaceDistance(vec3 field, vec3 height) {
	return height.y * SampleFogDensity(field).y + height.z - height.x;
}

// Integral of smoothstep(0, 1, x), including its constant tails.
float FogFeatherIntegral(float x) {
	float u = clamp(x, 0.0, 1.0);
	return u * u * u * (1.0 - 0.5 * u) + max(x - 1.0, 0.0);
}

vec2 PhotoUVDelta(vec2 delta, vec4 photoX, vec4 photoY, float photoDet) {
	vec2 weights = vec2(delta.x * photoY.y - delta.y * photoY.x,
		photoX.x * delta.y - photoX.y * delta.x) / photoDet;
	return weights.x * photoX.zw + weights.y * photoY.zw;
}

float FogOpacity(float depth) {
	return depth < 0.001 ? depth * (1.0 - 0.5 * depth) : 1.0 - exp(-depth);
}

float SampleFogLighting(vec2 photoUV) {
	float light = texSample2DLod(g_Texture2, photoUV, 0.0).g;
	return 1.0 + (0.5 / 128.0) * (light * 255.0 - 128.0);
}

float ClipPrismFace(float atExit, float atEye) {
	return atEye < 0.0 ? max(atExit, 0.0) / (max(atExit, 0.0) - atEye) : 1.0;
}

void ClipProjectionEdge(float atExit, float atEye, inout float start, inout float end) {
	if (atExit < 0.0)
		start = max(start, 1.0 - ClipPrismFace(atEye, atExit));
	else
		end = min(end, ClipPrismFace(atExit, atEye));
}

void main() {
	vec3 baryX = ddx(v_RefBaryLift), baryY = ddy(v_RefBaryLift);
	vec4 fieldX = ddx(v_RefField), fieldY = ddy(v_RefField);
	vec4 photoX = ddx(v_PhotoReference), photoY = ddy(v_PhotoReference);
	float det = baryX.x * baryY.y - baryX.y * baryY.x;
	if (det == 0.0)
		discard;

	vec4 fieldB = (fieldX * baryY.y - fieldY * baryX.y) / det;
	vec4 fieldC = (fieldY * baryX.x - fieldX * baryY.x) / det;
	vec2 baryOffset = v_ExitPrism.xy - v_RefBaryLift.xy;
	vec2 baryDelta = v_EyePrism.xy - v_ExitPrism.xy;
	vec4 exitField = v_RefField + baryOffset.x * fieldB + baryOffset.y * fieldC;
	vec4 fieldDelta = baryDelta.x * fieldB + baryDelta.y * fieldC;
	vec4 eyeField = exitField + fieldDelta;
	vec2 liftGradient = vec2(baryX.z * baryY.y - baryY.z * baryX.y,
		baryY.z * baryX.x - baryX.z * baryY.x) / det;
	// Height above ground, base ceiling, and the lift interpolated across the roof.
	vec3 exitHeight = vec3(v_ExitPrism.zw, v_RefBaryLift.z + dot(baryOffset, liftGradient));
	vec3 heightDelta = vec3(v_EyePrism.zw - v_ExitPrism.zw, dot(baryDelta, liftGradient));
	vec3 eyeHeight = exitHeight + heightDelta;

	float end = min(ClipPrismFace(v_ExitPrism.x, v_EyePrism.x), ClipPrismFace(v_ExitPrism.y, v_EyePrism.y));
	end = min(end, ClipPrismFace(1.0 - v_ExitPrism.x - v_ExitPrism.y, 1.0 - v_EyePrism.x - v_EyePrism.y));
	end = min(end, ClipPrismFace(exitHeight.y + exitHeight.z - exitHeight.x, eyeHeight.y + eyeHeight.z - eyeHeight.x));

	float start = 0.0;
	float relief = 0.0;
	vec2 photoUV = vec2(0.0, 0.0);
	vec3 photoHeightProjection = vec3(0.0, 0.0, 0.0);
	vec2 photoCross = photoX.xy * photoY.yx;
	float photoDet = photoCross.x - photoCross.y;
	bool validPhoto = abs(photoDet) > 0.00001 * max(abs(photoCross.x), abs(photoCross.y)) && v_PhotoCoord.z > 0.0;
	if (validPhoto) {
		vec2 ndc = v_PhotoCoord.xy / v_PhotoCoord.z;
		photoUV = v_PhotoReference.zw + PhotoUVDelta(ndc - v_PhotoReference.xy, photoX, photoY, photoDet);
		float detail = texSample2DLod(g_Texture2, photoUV, 0.0).r;
		relief = u_FogRelief * clamp((detail * 255.0 - 128.0) / 127.0, -1.0, 1.0);
		vec3 upClip = mul(vec4(0.0, 1.0, 0.0, 0.0), g_ModelViewProjectionMatrix).xyw;
#if PHOTO_DEPTH_CLIP
		upClip /= max(mul(vec4(0.0, 0.0, 0.0, 1.0), g_ModelViewProjectionMatrix).w, 12.0);
		float imageDepth = texSample2DLod(g_Texture1, photoUV, 0.0).r;
		float surfaceDepth = 1.0 / (1.0 + imageDepth);
		ClipProjectionEdge(surfaceDepth - v_PhotoCoord.z, surfaceDepth, start, end);
#endif
		photoHeightProjection = vec3(PhotoUVDelta(ndc * upClip.z - upClip.xy, photoX, photoY, photoDet), upClip.z);
	}

	ClipProjectionEdge(exitHeight.x - relief * exitHeight.y, eyeHeight.x - relief * eyeHeight.y, start, end);
	ClipProjectionEdge(exitField.z - 0.000001, eyeField.z - 0.000001, start, end);
	ClipProjectionEdge(exitField.y, eyeField.y, start, end);
	ClipProjectionEdge(exitField.z - exitField.y, eyeField.z - eyeField.y, start, end);
	if (start >= end)
		discard;

	float rayLength = length(v_ViewRay);
	float segmentLength = (end - start) * rayLength;
	if (segmentLength <= 0.0)
		discard;

	exitHeight.z = 0.0;
	heightDelta.z = 0.0;

	vec4 entryField = exitField + end * fieldDelta;
	vec3 entryHeight = exitHeight + end * heightDelta;
	vec4 fieldSpan = (start - end) * fieldDelta;
	vec3 heightSpan = (start - end) * heightDelta;
	float crossing = 1.0;
	int gridSteps = FOG_LINEAR_STEPS;
	float loSurface = FogSurfaceDistance(entryField.xyz, entryHeight);
	float hiSurface = FogSurfaceDistance(exitField.xyz + start * fieldDelta.xyz, exitHeight + start * heightDelta);
	if (FOG_LINEAR_STEPS > CASTI(1) && loSurface * hiSurface < 0.0) {
		float lo = 0.0, hi = 1.0;
		for (int i = 0; i < FOG_BINARY_STEPS; ++i) {
			float mid = 0.5 * (lo + hi);
			float surface = FogSurfaceDistance(entryField.xyz + mid * fieldSpan.xyz, entryHeight + mid * heightSpan);
			if ((surface < 0.0) == (loSurface < 0.0)) {
				lo = mid;
				loSurface = surface;
			} else {
				hi = mid;
				hiSurface = surface;
			}
		}

		float surfaceT = mix(lo, hi, loSurface / (loSurface - hiSurface));
		if (surfaceT > 0.0 && surfaceT < 1.0) {
			crossing = surfaceT;
			--gridSteps;
		}
	}

	// Subdivide the clipped segment uniformly, with one extra boundary for a surface crossing.
	int gridIndex = CASTI(1);
	float t = 0.0;
	float integratedDensity = 0.0;
	float opticalScale = segmentLength * u_Extinction * u_Brightness * u_Alpha;
	float entryW = v_PhotoCoord.z * (1.0 - end);
	float spanW = v_PhotoCoord.z * (end - start);
	vec3 lightMoments = vec3(0.0, 0.0, 0.0);
	float peak = min(1.0, max(u_FogColor.r, max(u_FogColor.g, u_FogColor.b)));
	float opacity = 0.0, scatter = 0.0;
	for (int i = 0; i < FOG_LINEAR_STEPS; ++i) {
		float gridT = float(gridIndex) / float(gridSteps);
		float nextT = min(gridT, crossing);
		float width = nextT - t;
		float midpoint = t + 0.5 * width;
		vec4 field = entryField + midpoint * fieldSpan;
		vec3 height = entryHeight + midpoint * heightSpan;
		vec2 fog = SampleFogDensity(field.xyz);
		float fillHeight = height.y * fog.y + height.z;
		float featherWidth = max(u_Feather * fillHeight, 0.0001);
		float x = (fillHeight - height.x) / featherWidth;
		float halfSpan = 0.5 * width * abs(heightSpan.y * fog.y + heightSpan.z - heightSpan.x) / featherWidth;
		float taper = halfSpan < 0.001 ? smoothstep(0.0, 1.0, x) :
			(FogFeatherIntegral(x + halfSpan) - FogFeatherIntegral(x - halfSpan)) / (2.0 * halfSpan);
		float contribution = width * fog.x * taper * clamp(field.w, 0.0, 1.0);
		integratedDensity += contribution;

		// Shorten the lighting projection so a narrow ground shadow stays defined through a tall wisp.
		float lightHeight = height.x * 0.65;
		float groundW = max(entryW + midpoint * spanW - lightHeight * photoHeightProjection.z, 0.000001);
		vec2 offset = clamp(lightHeight * photoHeightProjection.xy / groundW, -photoUV, vec2(1.0, 1.0) - photoUV);
		float weight = (1.0 - lightMoments.x) * FogOpacity(opticalScale * contribution);
		lightMoments += weight * vec3(1.0, offset);

		if ((i + CASTI(1)) % FOG_STEPS_PER_LIGHT == CASTI(0) || nextT >= 1.0) {
			if (lightMoments.x > 0.0) {
				float lighting = 1.0;
				if (validPhoto)
					lighting = SampleFogLighting(photoUV + lightMoments.yz / lightMoments.x);

				// White fog carries excess SDR highlight intensity in the optical depth of this group.
				float highlight = max(1.0, peak * lighting);
				float groupOpacity = highlight > 1.0 ? FogOpacity(opticalScale * integratedDensity * highlight) : lightMoments.x;
				float visible = (1.0 - opacity) * groupOpacity;
				scatter += visible * (lighting / highlight);
				opacity += visible;
			}

			lightMoments = vec3(0.0, 0.0, 0.0);
			integratedDensity = 0.0;
		}

		if (nextT >= 1.0)
			break;

		if (nextT == gridT)
			++gridIndex;

		if (nextT == crossing)
			crossing = 1.0;

		t = nextT;
	}

	gl_FragColor = vec4(u_FogColor * (opacity > 0.0 ? scatter / opacity : 1.0), opacity);
}
