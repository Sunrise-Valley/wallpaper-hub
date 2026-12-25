// Clean-room fallback blend-mode helpers (MIT-NC). Standard image blend formulas.
#ifndef WBH_COMMON_BLENDING_H
#define WBH_COMMON_BLENDING_H
#include "common.h"

vec4 Desaturate(vec3 color, float amount) {
    float g = greyscale(color);
    return vec4(mix(color, vec3(g), saturate(amount)), 1.0);
}

float HueToRGB(float f1, float f2, float hue) {
    if (hue < 0.0) hue += 1.0;
    if (hue > 1.0) hue -= 1.0;
    if (hue * 6.0 < 1.0) return f1 + (f2 - f1) * hue * 6.0;
    if (hue * 2.0 < 1.0) return f2;
    if (hue * 3.0 < 2.0) return f1 + (f2 - f1) * (2.0 / 3.0 - hue) * 6.0;
    return f1;
}

vec3 RGBToHSL(vec3 color) {
    float hi = max(max(color.r, color.g), color.b);
    float lo = min(min(color.r, color.g), color.b);
    float l = (hi + lo) * 0.5;
    float d = hi - lo;
    if (d <= 1.0e-5) return vec3(0.0, 0.0, l);
    float s = d / (1.0 - abs(2.0 * l - 1.0));
    float h;
    if (hi == color.r) h = mod((color.g - color.b) / d, 6.0) / 6.0;
    else if (hi == color.g) h = ((color.b - color.r) / d + 2.0) / 6.0;
    else h = ((color.r - color.g) / d + 4.0) / 6.0;
    return vec3(h, s, l);
}

vec3 HSLToRGB(vec3 hsl) {
    float h = fract(hsl.x);
    float s = saturate(hsl.y);
    float l = saturate(hsl.z);
    float c = (1.0 - abs(2.0 * l - 1.0)) * s;
    float x = c * (1.0 - abs(mod(h * 6.0, 2.0) - 1.0));
    float m = l - c * 0.5;
    vec3 rgb;
    if (h < 1.0 / 6.0) rgb = vec3(c, x, 0.0);
    else if (h < 2.0 / 6.0) rgb = vec3(x, c, 0.0);
    else if (h < 3.0 / 6.0) rgb = vec3(0.0, c, x);
    else if (h < 4.0 / 6.0) rgb = vec3(0.0, x, c);
    else if (h < 5.0 / 6.0) rgb = vec3(x, 0.0, c);
    else rgb = vec3(c, 0.0, x);
    return rgb + vec3(m);
}

vec3 ContrastSaturationBrightness(vec3 color, float brightness, float saturation, float contrast) {
    vec3 c = (color - vec3(0.5)) * contrast + vec3(0.5);
    float g = greyscale(c);
    c = mix(vec3(g), c, saturation);
    return max(c * brightness, vec3(0.0));
}

vec3 BlendNormal(vec3 base, vec3 blend) { return blend; }
vec3 BlendDarken(vec3 base, vec3 blend) { return min(base, blend); }
vec3 BlendMultiply(vec3 base, vec3 blend) { return base * blend; }
vec3 BlendColorBurn(vec3 base, vec3 blend) {
    return max(vec3(1.0) - (vec3(1.0) - base) / max(blend, vec3(1.0e-5)), vec3(0.0));
}
vec3 BlendSubstract(vec3 base, vec3 blend) { return max(base + blend - vec3(1.0), vec3(0.0)); }
vec3 BlendLighten(vec3 base, vec3 blend) { return max(base, blend); }
vec3 BlendScreen(vec3 base, vec3 blend) { return vec3(1.0) - (vec3(1.0) - base) * (vec3(1.0) - blend); }
vec3 BlendColorDodge(vec3 base, vec3 blend) {
    return min(base / max(vec3(1.0) - blend, vec3(1.0e-5)), vec3(1.0));
}
vec3 BlendAdd(vec3 base, vec3 blend) { return min(base + blend, vec3(1.0)); }
vec3 BlendOverlay(vec3 base, vec3 blend) {
    return mix(2.0 * base * blend, vec3(1.0) - 2.0 * (vec3(1.0) - base) * (vec3(1.0) - blend), step(vec3(0.5), base));
}
vec3 BlendSoftLight(vec3 base, vec3 blend) {
    return mix(2.0 * base * blend + base * base * (vec3(1.0) - 2.0 * blend),
               sqrt(max(base, vec3(0.0))) * (2.0 * blend - vec3(1.0)) + 2.0 * base * (vec3(1.0) - blend),
               step(vec3(0.5), blend));
}
vec3 BlendHardLight(vec3 base, vec3 blend) { return BlendOverlay(blend, base); }
vec3 BlendVividLight(vec3 base, vec3 blend) {
    return mix(BlendColorBurn(base, 2.0 * blend), BlendColorDodge(base, 2.0 * (blend - vec3(0.5))), step(vec3(0.5), blend));
}
vec3 BlendLinearLight(vec3 base, vec3 blend) {
    return mix(BlendSubstract(base, 2.0 * blend), BlendAdd(base, 2.0 * (blend - vec3(0.5))), step(vec3(0.5), blend));
}
vec3 BlendPinLight(vec3 base, vec3 blend) {
    return mix(BlendDarken(base, 2.0 * blend), BlendLighten(base, 2.0 * (blend - vec3(0.5))), step(vec3(0.5), blend));
}
vec3 BlendHardMix(vec3 base, vec3 blend) {
    return step(vec3(0.5), BlendVividLight(base, blend));
}
vec3 BlendDifference(vec3 base, vec3 blend) { return abs(base - blend); }
vec3 BlendExclusion(vec3 base, vec3 blend) { return base + blend - 2.0 * base * blend; }
vec3 BlendReflect(vec3 base, vec3 blend) {
    return min(base * base / max(vec3(1.0) - blend, vec3(1.0e-5)), vec3(1.0));
}
vec3 BlendGlow(vec3 base, vec3 blend) { return BlendReflect(blend, base); }
vec3 BlendPhoenix(vec3 base, vec3 blend) { return min(base, blend) - max(base, blend) + vec3(1.0); }
vec3 BlendAverage(vec3 base, vec3 blend) { return (base + blend) * 0.5; }
vec3 BlendNegation(vec3 base, vec3 blend) { return vec3(1.0) - abs(vec3(1.0) - base - blend); }
vec3 BlendTint(vec3 base, vec3 blend) { return vec3(max(base.r, max(base.g, base.b))) * blend; }

vec3 BlendHue(vec3 base, vec3 blend) {
    vec3 b = RGBToHSL(base);
    vec3 h = RGBToHSL(blend);
    return HSLToRGB(vec3(h.x, b.y, b.z));
}
vec3 BlendSaturation(vec3 base, vec3 blend) {
    vec3 b = RGBToHSL(base);
    vec3 h = RGBToHSL(blend);
    return HSLToRGB(vec3(b.x, h.y, b.z));
}
vec3 BlendColor(vec3 base, vec3 blend) {
    vec3 b = RGBToHSL(base);
    vec3 h = RGBToHSL(blend);
    return HSLToRGB(vec3(h.x, h.y, b.z));
}
vec3 BlendLuminosity(vec3 base, vec3 blend) {
    vec3 b = RGBToHSL(base);
    vec3 h = RGBToHSL(blend);
    return HSLToRGB(vec3(b.x, b.y, h.z));
}

vec3 ApplyBlending(const int blendMode, in vec3 A, in vec3 B, in float opacity) {
#if BLENDMODE == 31
    return A + B * opacity;
#endif
    vec3 result = B;
    if (blendMode == 1) result = BlendDarken(A, B);
    else if (blendMode == 2) result = BlendMultiply(A, B);
    else if (blendMode == 3) result = BlendColorBurn(A, B);
    else if (blendMode == 4) result = BlendSubstract(A, B);
    else if (blendMode == 5) return min(A, B);
    else if (blendMode == 6) result = BlendLighten(A, B);
    else if (blendMode == 7) result = BlendScreen(A, B);
    else if (blendMode == 8) result = BlendColorDodge(A, B);
    else if (blendMode == 9) result = BlendAdd(A, B);
    else if (blendMode == 10) return max(A, B);
    else if (blendMode == 11) result = BlendOverlay(A, B);
    else if (blendMode == 12) result = BlendSoftLight(A, B);
    else if (blendMode == 13) result = BlendHardLight(A, B);
    else if (blendMode == 14) result = BlendVividLight(A, B);
    else if (blendMode == 15) result = BlendLinearLight(A, B);
    else if (blendMode == 16) result = BlendPinLight(A, B);
    else if (blendMode == 17) result = BlendHardMix(A, B);
    else if (blendMode == 18) result = BlendDifference(A, B);
    else if (blendMode == 19) result = BlendExclusion(A, B);
    else if (blendMode == 20) result = BlendSubstract(A, B);
    else if (blendMode == 21) result = BlendReflect(A, B);
    else if (blendMode == 22) result = BlendGlow(A, B);
    else if (blendMode == 23) result = BlendPhoenix(A, B);
    else if (blendMode == 24) result = BlendAverage(A, B);
    else if (blendMode == 25) result = BlendNegation(A, B);
    else if (blendMode == 26) result = BlendHue(A, B);
    else if (blendMode == 27) result = BlendSaturation(A, B);
    else if (blendMode == 28) result = BlendColor(A, B);
    else if (blendMode == 29) result = BlendLuminosity(A, B);
    else if (blendMode == 30) result = BlendTint(A, B);
    else if (blendMode == 31) return A + B * opacity;
    else if (blendMode == 32) return mix(A, A + A * B, opacity);
    return mix(A, result, opacity);
}
#endif
