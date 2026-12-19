uniform mat4 g_EffectTextureProjectionMatrixInverse;
uniform vec2 g_PointerPosition;
uniform vec2 g_PointerPositionLast;
uniform float u_CursorInfluence; // {"material":"cursorinfluence","label":"ui_editor_properties_cursor_influence","default":1.0,"range":[0.0, 2.0],"group":"ui_editor_properties_simulation"}

vec3 FluidCursorUV(vec2 pointer)
{
	vec2 clipPos = (pointer * 2.0 - 1.0) * vec2(1.0, -1.0);
	vec3 p = mul(vec4(clipPos, 0.0, 1.0), g_EffectTextureProjectionMatrixInverse).xyw;
	return vec3(0.5 * (p.z + p.x), 0.5 * (p.z - p.y), p.z);
}

void GetFluidCursorStroke(out vec2 start, out vec2 end)
{
	vec3 a = FluidCursorUV(g_PointerPositionLast);
	vec3 b = FluidCursorUV(g_PointerPosition);
#if PERSPECTIVE == 1
	mat3 toSimulation = inverse(squareToQuad(g_Point0, g_Point1, g_Point2, g_Point3));
	a = mul(a, toSimulation);
	b = mul(b, toSimulation);
#endif

	if (u_CursorInfluence <= 0.0 || a.z * b.z <= 0.0)
	{
		start = CAST2(0.0);
		end = start;
		return;
	}

	start = a.xy / a.z;
	end = b.xy / b.z;
#if PERSPECTIVE == 1
	vec2 low = min(start, end);
	vec2 high = max(start, end);
	if (min(low.x, low.y) < 0.0 || max(high.x, high.y) > 1.0)
		start = end;
#endif
}

vec2 FluidCursorRadiusScale(vec2 resolution)
{
	return vec2(1.0, resolution.y / resolution.x) * (60.0 / max(0.0001, u_CursorInfluence));
}
