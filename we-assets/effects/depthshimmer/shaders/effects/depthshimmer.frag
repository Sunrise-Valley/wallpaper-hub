
// [COMBO] {"material":"ui_editor_properties_blend_mode","combo":"BLENDMODE","type":"imageblending","default":32}

#include "common.h"
#include "common_blending.h"

uniform sampler2D g_Texture0; // {"material":"framebuffer","label":"ui_editor_properties_framebuffer","hidden":true}
uniform sampler2D g_Texture1; // {"label":"ui_editor_properties_depth_map","mode":"depth","format":"r8","default":"util/black","paintdefaultcolor":"0 0 0 1"}
uniform sampler2D g_Texture2; // {"label":"ui_editor_properties_opacity_mask","mode":"opacitymask","combo":"MASK","paintdefaultcolor":"0 0 0 1"}

uniform float g_Time;

uniform float u_speed; // {"material":"speed","label":"ui_editor_properties_speed","default":0.3,"range":[0.0, 3.0]}
uniform float u_depthScale; // {"material":"granularity","label":"ui_editor_properties_granularity","default":1,"range":[0.25, 8.0]}
uniform float u_width; // {"material":"width","label":"ui_editor_properties_width","default":0.15,"range":[0.01, 1.0]}
uniform float u_delay; // {"material":"delay","label":"ui_editor_properties_delay","default":2,"range":[1.0, 5.0]}
uniform float u_amount; // {"material":"brightness","label":"ui_editor_properties_brightness","default":1,"range":[0.0, 5.0]}
uniform vec3 u_color; // {"material":"color","label":"ui_editor_properties_color","default":"1 1 1","type":"color"}

uniform float u_depthStart; // {"material":"depthstart","label":"ui_editor_properties_depth_start","default":1,"range":[0.0, 1.0]}
uniform float u_depthEnd; // {"material":"depthend","label":"ui_editor_properties_depth_end","default":0.15,"range":[0.0, 1.0]}

uniform float u_fadeSides; // {"material":"fadesides","label":"ui_editor_properties_fade_sides","default":0,"range":[0.0, 0.5]}
uniform float u_fadeTop; // {"material":"fadetop","label":"ui_editor_properties_fade_top","default":0,"range":[0.0, 1.0]}
uniform float u_fadeBottom; // {"material":"fadebottom","label":"ui_editor_properties_fade_bottom","default":0,"range":[0.0, 1.0]}

varying vec4 v_TexCoord;

#if MASK
varying vec2 v_TexCoordMask;
#endif

void main() {
	vec4 albedo = texSample2D(g_Texture0, v_TexCoord.xy);
	float depth = texSample2D(g_Texture1, v_TexCoord.zw).r;

	float mask = 1.0;
#if MASK
	mask *= texSample2D(g_Texture2, v_TexCoordMask.xy).r;
#endif

	float span = u_depthEnd - u_depthStart;
	float travel = (depth - u_depthStart) / (abs(span) < 0.0001 ? 0.0001 : span);

	float phase = travel * u_depthScale;

	float period = max(u_delay, 1.0);
	float front = frac(g_Time * u_speed) * period;
	float cyclePosition = frac((phase - front) / period) * period;

	float distanceToFront = min(cyclePosition, period - cyclePosition);
	float band = 1.0 - smoothstep(0.0, max(u_width, 0.0001), distanceToFront);

	float depthWindow = smoothstep(0.0, 0.1, travel) * smoothstep(1.0, 0.9, travel);

	vec2 uv = v_TexCoord.xy;
	float edges = smoothstep(0.0, max(u_fadeSides, 0.0001), min(uv.x, 1.0 - uv.x));
	edges *= smoothstep(0.0, max(u_fadeTop, 0.0001), uv.y);
	edges *= smoothstep(0.0, max(u_fadeBottom, 0.0001), 1.0 - uv.y);

	float intensity = saturate(band * depthWindow * edges * mask * u_amount);

	vec3 effectAlbedo = ApplyBlending(BLENDMODE, albedo.rgb, u_color, 1.0);
	albedo.rgb = mix(albedo.rgb, effectAlbedo, intensity);

	gl_FragColor = albedo;
}
