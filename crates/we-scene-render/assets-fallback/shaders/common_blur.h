// Clean-room fallback blur helpers (MIT-NC). Normalized separable Gaussian taps.
#ifndef WBH_COMMON_BLUR_H
#define WBH_COMMON_BLUR_H
#include "common.h"

vec3 blur3(vec2 u, vec2 d) {
    return texSample2D(g_Texture0, u).rgb * 0.5
         + texSample2D(g_Texture0, u + d).rgb * 0.25
         + texSample2D(g_Texture0, u - d).rgb * 0.25;
}

vec4 blur3a(vec2 u, vec2 d) {
    return texSample2D(g_Texture0, u) * 0.5
         + texSample2D(g_Texture0, u + d) * 0.25
         + texSample2D(g_Texture0, u - d) * 0.25;
}

vec3 blur7(vec2 u, vec2 d) {
    return texSample2D(g_Texture0, u).rgb * 0.233
         + (texSample2D(g_Texture0, u + d * 1.4).rgb + texSample2D(g_Texture0, u - d * 1.4).rgb) * 0.200
         + (texSample2D(g_Texture0, u + d * 2.8).rgb + texSample2D(g_Texture0, u - d * 2.8).rgb) * 0.126
         + (texSample2D(g_Texture0, u + d * 4.2).rgb + texSample2D(g_Texture0, u - d * 4.2).rgb) * 0.058;
}

vec4 blur7a(vec2 u, vec2 d) {
    return texSample2D(g_Texture0, u) * 0.233
         + (texSample2D(g_Texture0, u + d * 1.4) + texSample2D(g_Texture0, u - d * 1.4)) * 0.200
         + (texSample2D(g_Texture0, u + d * 2.8) + texSample2D(g_Texture0, u - d * 2.8)) * 0.126
         + (texSample2D(g_Texture0, u + d * 4.2) + texSample2D(g_Texture0, u - d * 4.2)) * 0.058;
}

vec3 blur13(vec2 u, vec2 d) {
    return texSample2D(g_Texture0, u).rgb * 0.1976
         + (texSample2D(g_Texture0, u + d * 1.5).rgb + texSample2D(g_Texture0, u - d * 1.5).rgb) * 0.1700
         + (texSample2D(g_Texture0, u + d * 3.0).rgb + texSample2D(g_Texture0, u - d * 3.0).rgb) * 0.1150
         + (texSample2D(g_Texture0, u + d * 4.5).rgb + texSample2D(g_Texture0, u - d * 4.5).rgb) * 0.0700
         + (texSample2D(g_Texture0, u + d * 6.0).rgb + texSample2D(g_Texture0, u - d * 6.0).rgb) * 0.0360
         + (texSample2D(g_Texture0, u + d * 7.5).rgb + texSample2D(g_Texture0, u - d * 7.5).rgb) * 0.0120;
}

vec4 blur13a(vec2 u, vec2 d) {
    return texSample2D(g_Texture0, u) * 0.1976
         + (texSample2D(g_Texture0, u + d * 1.5) + texSample2D(g_Texture0, u - d * 1.5)) * 0.1700
         + (texSample2D(g_Texture0, u + d * 3.0) + texSample2D(g_Texture0, u - d * 3.0)) * 0.1150
         + (texSample2D(g_Texture0, u + d * 4.5) + texSample2D(g_Texture0, u - d * 4.5)) * 0.0700
         + (texSample2D(g_Texture0, u + d * 6.0) + texSample2D(g_Texture0, u - d * 6.0)) * 0.0360
         + (texSample2D(g_Texture0, u + d * 7.5) + texSample2D(g_Texture0, u - d * 7.5)) * 0.0120;
}

vec2 blurRotateVec2(vec2 v, float r) { return rotateVec2(v, r); }

vec4 blurRadial3a(vec2 u, vec2 center, float amt) {
    vec2 delta = u - center;
    float a = amt * 0.025;
    vec2 o = rotateVec2(delta, a);
    return texSample2D(g_Texture0, u) * 0.5
         + texSample2D(g_Texture0, center + o) * 0.25
         + texSample2D(g_Texture0, center + rotateVec2(delta, -a)) * 0.25;
}

vec4 blurRadial7a(vec2 u, vec2 center, float amt) {
    vec2 delta = u - center;
    float a = amt * 0.025;
    return texSample2D(g_Texture0, u) * 0.233
         + (texSample2D(g_Texture0, center + rotateVec2(delta, a * 1.4))
          + texSample2D(g_Texture0, center + rotateVec2(delta, -a * 1.4))) * 0.200
         + (texSample2D(g_Texture0, center + rotateVec2(delta, a * 2.8))
          + texSample2D(g_Texture0, center + rotateVec2(delta, -a * 2.8))) * 0.126
         + (texSample2D(g_Texture0, center + rotateVec2(delta, a * 4.2))
          + texSample2D(g_Texture0, center + rotateVec2(delta, -a * 4.2))) * 0.058;
}

vec4 blurRadial13a(vec2 u, vec2 center, float amt) {
    vec2 delta = u - center;
    float a = amt * 0.025;
    return texSample2D(g_Texture0, u) * 0.1976
         + (texSample2D(g_Texture0, center + rotateVec2(delta, a * 1.5))
          + texSample2D(g_Texture0, center + rotateVec2(delta, -a * 1.5))) * 0.1700
         + (texSample2D(g_Texture0, center + rotateVec2(delta, a * 3.0))
          + texSample2D(g_Texture0, center + rotateVec2(delta, -a * 3.0))) * 0.1150
         + (texSample2D(g_Texture0, center + rotateVec2(delta, a * 4.5))
          + texSample2D(g_Texture0, center + rotateVec2(delta, -a * 4.5))) * 0.0700
         + (texSample2D(g_Texture0, center + rotateVec2(delta, a * 6.0))
          + texSample2D(g_Texture0, center + rotateVec2(delta, -a * 6.0))) * 0.0360
         + (texSample2D(g_Texture0, center + rotateVec2(delta, a * 7.5))
          + texSample2D(g_Texture0, center + rotateVec2(delta, -a * 7.5))) * 0.0120;
}
#endif
