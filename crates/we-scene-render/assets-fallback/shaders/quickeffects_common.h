// Clean-room helper functions for Wallpaper Hub fallback effects (MIT-NC).
#ifndef WBH_QUICKEFFECTS_COMMON_H
#define WBH_QUICKEFFECTS_COMMON_H

#include "common.h"

float qe_hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
}

float qe_noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = qe_hash(i);
    float b = qe_hash(i + vec2(1.0, 0.0));
    float c = qe_hash(i + vec2(0.0, 1.0));
    float d = qe_hash(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

float qe_fbm(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; i++) {
        v += a * qe_noise(p);
        p = p * 2.03 + vec2(17.3, 9.1);
        a *= 0.5;
    }
    return v;
}

float qe_edge_settle(vec2 uv) {
    float ex = smoothstep(0.0, 0.08, uv.x) * smoothstep(0.0, 0.08, 1.0 - uv.x);
    float ey = smoothstep(0.0, 0.08, uv.y) * smoothstep(0.0, 0.08, 1.0 - uv.y);
    return ex * ey;
}

float qe_aspect(vec4 res) {
    return max(res.x, 1.0) / max(res.y, 1.0);
}
#endif
