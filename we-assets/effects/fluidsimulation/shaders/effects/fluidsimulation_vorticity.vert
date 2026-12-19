
// [COMBO] {"material":"ui_editor_properties_perspective","combo":"PERSPECTIVE","type":"options","default":0}
// [COMBO] {"combo":"CURSORDISTANCEFALLOFF","default":0,"hidden":true}

#include "common_perspective.h"

uniform vec4 g_Texture0Resolution;
uniform vec4 g_PointerState;

attribute vec3 a_Position;
attribute vec2 a_TexCoord;

varying vec2 v_TexCoord;
varying vec4 v_TexCoordLeftTop;
varying vec4 v_TexCoordRightBottom;

varying vec4 v_PointerUV;
varying vec4 v_PointerUVLast;
varying vec2 v_PointDelta;

#if PERSPECTIVE == 1
uniform vec2 g_Point0; // {"hidden":true,"material":"point0","label":"p0","default":"0 0"}
uniform vec2 g_Point1; // {"hidden":true,"material":"point1","label":"p1","default":"1 0"}
uniform vec2 g_Point2; // {"hidden":true,"material":"point2","label":"p2","default":"1 1"}
uniform vec2 g_Point3; // {"hidden":true,"material":"point3","label":"p3","default":"0 1"}
varying vec3 v_TexCoordPerspective;
#endif

#include "effects/fluidsimulation_cursor.h"

void main() {
	gl_Position = vec4(a_Position, 1.0);
	v_TexCoord = a_TexCoord.xy;
	
	vec2 texelSize = CAST2(1.0) / g_Texture0Resolution.xy;
	v_TexCoordLeftTop = a_TexCoord.xyxy;
	v_TexCoordRightBottom = a_TexCoord.xyxy;
	
	v_TexCoordLeftTop.x -= texelSize.x;
	v_TexCoordLeftTop.w += texelSize.y;
	v_TexCoordRightBottom.x += texelSize.x;
	v_TexCoordRightBottom.w -= texelSize.y;
	
#if PERSPECTIVE == 1
	mat3 xform = squareToQuad(g_Point0, g_Point1, g_Point2, g_Point3);
	v_TexCoordPerspective = mul(vec3(a_TexCoord.xy, 1.0), xform);
#endif

	vec2 start, end;
	GetFluidCursorStroke(start, end);
	vec2 scale = FluidCursorRadiusScale(g_Texture0Resolution.xy);
	v_PointerUV = vec4(end, 1.0, scale.y);
	v_PointerUVLast = vec4(start, 1.0, scale.y);
	float moveAmt = length(g_PointerPosition - g_PointerPositionLast);
	v_PointDelta.x = 0.5 + moveAmt * 10.0 * u_CursorInfluence + g_PointerState.z;
#if CURSORDISTANCEFALLOFF
	const float fullStrengthDistance = 0.01;
	v_PointDelta.x *= min(moveAmt / fullStrengthDistance, 1.0);
#endif
	v_PointDelta.y = scale.x;
}
