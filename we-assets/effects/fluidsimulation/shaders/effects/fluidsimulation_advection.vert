
// [COMBO] {"material":"ui_editor_properties_perspective","combo":"PERSPECTIVE","type":"options","default":0}

#include "common_perspective.h"

attribute vec3 a_Position;
attribute vec2 a_TexCoord;

varying vec2 v_TexCoord;

#if PERSPECTIVE == 1
uniform vec2 g_Point0; // {"hidden":true,"material":"point0","label":"p0","default":"0 0"}
uniform vec2 g_Point1; // {"hidden":true,"material":"point1","label":"p1","default":"1 0"}
uniform vec2 g_Point2; // {"hidden":true,"material":"point2","label":"p2","default":"1 1"}
uniform vec2 g_Point3; // {"hidden":true,"material":"point3","label":"p3","default":"0 1"}
varying vec3 v_TexCoordPerspective;
#endif

#if DYE && INTERACTIVE
#include "effects/fluidsimulation_cursor.h"
uniform vec4 g_Texture0Resolution;
uniform float u_CursorClearing; // {"material":"cursorclearing","label":"ui_editor_properties_cursor_clearing","default":0.95,"range":[0.0,1.0],"group":"ui_editor_properties_simulation","require":{"DYE":1,"INTERACTIVE":1}}
varying vec2 v_CursorOffset;
varying vec4 v_CursorStroke;
#endif

void main() {
	gl_Position = vec4(a_Position, 1.0);
	v_TexCoord = a_TexCoord.xy;
	
#if PERSPECTIVE == 1
	mat3 xform = squareToQuad(g_Point0, g_Point1, g_Point2, g_Point3);
	v_TexCoordPerspective = mul(vec3(a_TexCoord.xy, 1.0), xform);
#endif

#if DYE && INTERACTIVE
	vec2 start, end;
	GetFluidCursorStroke(start, end);
	vec2 scale = FluidCursorRadiusScale(g_Texture0Resolution.xy);
	vec2 stroke = (end - start) * scale;
	float strokeLength = length(stroke);
	v_CursorOffset = (a_TexCoord.xy - start) * scale;
	v_CursorStroke = vec4(stroke / max(strokeLength, 0.000001), strokeLength,
		strokeLength > 0.0 && u_CursorInfluence > 0.0 ? u_CursorClearing : 0.0);
#endif
}
