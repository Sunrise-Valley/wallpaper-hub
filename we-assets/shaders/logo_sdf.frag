// Default RGB values from UI images/notif_icon.png: #003CC1, #43B3FF, #FFFFFF.
uniform vec4 g_BackgroundColor; // {"material":"backgroundcolor","default":"0 0.235294118 0.756862745 1"}
uniform vec3 g_LogoColor1; // {"material":"logocolor1","type":"color","default":"0.262745098 0.701960784 1"}
uniform vec3 g_LogoColor2; // {"material":"logocolor2","type":"color","default":"1 1 1"}
uniform float g_Alpha;

varying vec2 v_TexCoord;
varying vec2 v_LogoRotation;

// Corner radii are top-left, top-right, bottom-right, bottom-left; Y points down.
float LogoRoundedRectangleDistance(vec2 position, vec2 halfSize, vec4 radii)
{
	float radius = position.x < 0.0 ?
		(position.y < 0.0 ? radii.x : radii.w) :
		(position.y < 0.0 ? radii.y : radii.z);
	vec2 offset = abs(position) - halfSize + CAST2(radius);
	return length(max(offset, CAST2(0.0))) + min(max(offset.x, offset.y), 0.0) - radius;
}

float LogoFrameDistance(vec2 position, float radialDistance)
{
	float outer = LogoRoundedRectangleDistance(position - vec2(36.583, -36.583),
		CAST2(138.792), vec4(48.561, 48.561, 48.561, 102.209));
	float inner = LogoRoundedRectangleDistance(position - vec2(38.063, -38.063),
		CAST2(110.673), vec4(21.922, 21.922, 21.922, 72.610));
	float frame = max(outer, -inner);

	// Open the left edge above the shared gear corner, keeping the upper cap.
	float opening = max(position.x, max(-position.y - 124.125, position.y));
	frame = max(frame, -opening);

	// Extend the rounded corner above its quarter-circle into the gear ring.
	float ring = max(radialDistance - 102.209, 72.610 - radialDistance);
	ring = max(ring, max(position.x, -position.y - 49.587));
	return min(frame, ring);
}

// The five-tooth groups use opposite coordinates and fixed 45-degree spacing.
vec2 LogoTeethDistance(vec2 position)
{
	vec2 distance = CAST2(1000.0);
	for (int i = 0; i < 5; ++i)
	{
		distance.x = min(distance.x, LogoRoundedRectangleDistance(position + vec2(105.5, 0.0),
			vec2(20.4, 25.16), CAST4(7.27)));
		distance.y = min(distance.y, LogoRoundedRectangleDistance(-position + vec2(105.5, 0.0),
			vec2(20.4, 25.16), CAST4(7.27)));
		position = vec2(position.x - position.y, position.x + position.y) * 0.70710678119;
	}

	return distance;
}

// Surviving portions of the inverted matte: the left side and the bottom teeth.
float LogoToothClipDistance(vec2 position)
{
	return min(max(position.x + 0.5, -position.y - 50.5), 80.0 - position.y);
}

float LogoCoverage(float distance)
{
	float width = max(fwidth(distance), 0.0001);
	return saturate(0.5 - distance / width);
}

// Accumulate premultiplied coverage, including a possibly transparent background.
void LogoComposite(inout vec4 result, vec3 color, float coverage)
{
	result.rgb = color * coverage + result.rgb * (1.0 - coverage);
	result.a = coverage + result.a * (1.0 - coverage);
}

void main() {
	// A square quad maps to the 500x500 composition with its authored 121% scale.
	vec2 position = (v_TexCoord - CAST2(0.5)) * (500.0 / 1.21);
	float radialDistance = length(position);
	vec2 rotatedPosition = vec2(
		position.x * v_LogoRotation.x + position.y * v_LogoRotation.y,
		position.y * v_LogoRotation.x - position.x * v_LogoRotation.y);
	vec2 teeth = LogoTeethDistance(rotatedPosition);

	// Keep both mattes stationary, including their original offsets and scale.
	teeth.x = max(teeth.x, LogoToothClipDistance(position - vec2(1.34, 0.913)));
	teeth.y = max(teeth.y, LogoToothClipDistance(-position / 0.98192) * 0.98192);

	float backgroundAlpha = saturate(g_BackgroundColor.a);
	vec4 result = vec4(g_BackgroundColor.rgb * backgroundAlpha, backgroundAlpha);
	LogoComposite(result, g_LogoColor1, LogoCoverage(teeth.x));
	LogoComposite(result, g_LogoColor2, LogoCoverage(teeth.y));
	LogoComposite(result, g_LogoColor1, LogoCoverage(LogoFrameDistance(position, radialDistance)));
	LogoComposite(result, g_LogoColor2, LogoCoverage(LogoFrameDistance(-position, radialDistance)));
	LogoComposite(result, g_LogoColor2, LogoCoverage(radialDistance - 40.453));

	// Return straight alpha for the engine's normal translucent blend mode.
	gl_FragColor = vec4(result.rgb / max(result.a, 0.000001), result.a * g_Alpha);
}
