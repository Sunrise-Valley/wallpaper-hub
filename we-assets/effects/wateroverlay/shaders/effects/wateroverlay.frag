
#include "common.h"

varying vec4 v_TexCoord;

uniform sampler2D g_Texture0; // {"hidden":true}
uniform sampler2D g_Texture1; // {"label":"ui_editor_properties_opacity_mask","mode":"opacitymask","combo":"MASK","paintdefaultcolor":"0 0 0 1"}

uniform vec4 g_Texture0Resolution;
uniform float g_Time;

uniform float u_scale; // {"material":"scale","label":"ui_editor_properties_scale","default":0.666,"range":[0.1, 2.0]}
uniform float u_strength; // {"material":"strength","label":"ui_editor_properties_strength","default":0.3,"range":[0.0, 1.0]}
uniform float u_animationSpeed; // {"material":"animationspeed","label":"ui_editor_properties_animation_speed","default":0.5,"range":[0.0, 2.0]}

#define WATEROVERLAY_MAX_OFFSET 0.04

void main() {
	vec2 uv = v_TexCoord.xy;

	float mask = 1.0;
#if MASK
	mask = texSample2D(g_Texture1, v_TexCoord.zw).r;
#endif

	float aspect = g_Texture0Resolution.z / g_Texture0Resolution.w;
	vec2 p = vec2(uv.x * aspect, uv.y) * (6.2831853 * u_scale);
	float t = g_Time * u_animationSpeed;

	vec3 phaseX = vec3(p.y, p.y * 2.30, p.x * 1.70) + vec3(t, -t * 1.37, t * 0.83);
	vec3 phaseY = vec3(p.x * 1.10, p.x * 2.70, p.y * 1.90) + vec3(-t * 0.91, t * 1.19, -t * 1.53);

	vec2 wave = vec2(dot(sin(phaseX), vec3(0.50, 0.28, 0.22)),
		dot(sin(phaseY), vec3(0.50, 0.26, 0.24)));

	vec2 amplitude = vec2(u_strength * WATEROVERLAY_MAX_OFFSET / aspect,
		u_strength * WATEROVERLAY_MAX_OFFSET);

	vec2 falloff = max(amplitude * 2.0, CAST2(0.0001));
	vec2 window = smoothstep(CAST2(0.0), falloff, uv) *
		smoothstep(CAST2(0.0), falloff, CAST2(1.0) - uv);

	gl_FragColor = texSample2D(g_Texture0, uv + wave * amplitude * window * mask);
}
