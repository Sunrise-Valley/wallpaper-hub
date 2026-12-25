// Clean-room fallback helpers for Wallpaper Hub (MIT-NC).
#ifndef WBH_COMMON_H
#define WBH_COMMON_H
#ifndef M_PI
#define M_PI 3.14159265359
#endif
#ifndef M_PI_HALF
#define M_PI_HALF 1.57079632679
#endif
#ifndef M_PI_2
#define M_PI_2 6.28318530718
#endif
#ifndef SQRT_2
#define SQRT_2 1.41421356237
#endif
#ifndef SQRT_3
#define SQRT_3 1.73205080756
#endif

// Projective mapping from the unit square (0,0)-(1,0)-(1,1)-(0,1) to the
// quadrilateral p0,p1,p2,p3. Matrices use Wallpaper Engine's column-vector
// convention so that `mul(v, M)` yields `M * v` after the shim rewrite.
mat3 squareToQuad(vec2 p0, vec2 p1, vec2 p2, vec2 p3) {
    vec2 d1 = p1 - p2;
    vec2 d2 = p3 - p2;
    vec2 d3 = p0 - p1 + p2 - p3;
    float den = d1.x * d2.y - d2.x * d1.y;
    if (abs(den) < 1.0e-8) {
        return mat3(p1.x - p0.x, p1.y - p0.y, 0.0,
                    p3.x - p0.x, p3.y - p0.y, 0.0,
                    p0.x, p0.y, 1.0);
    }
    float g = (d3.x * d2.y - d2.x * d3.y) / den;
    float h = (d1.x * d3.y - d3.x * d1.y) / den;
    float a = p1.x - p0.x + g * p1.x;
    float b = p3.x - p0.x + h * p3.x;
    float d = p1.y - p0.y + g * p1.y;
    float e = p3.y - p0.y + h * p3.y;
    return mat3(a, d, g,
                b, e, h,
                p0.x, p0.y, 1.0);
}

mat3 quadToSquare(vec2 p0, vec2 p1, vec2 p2, vec2 p3) {
    return inverse(squareToQuad(p0, p1, p2, p3));
}

vec2 rotateVec2(vec2 v, float r) {
    float c = cos(r);
    float s = sin(r);
    return vec2(v.x * c - v.y * s, v.x * s + v.y * c);
}

float greyscale(vec3 color) {
    return dot(color, vec3(0.11, 0.59, 0.30));
}

vec3 hsv2rgb(vec3 c) {
    vec3 p = abs(fract(c.xxx + vec3(1.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0);
    return c.z * mix(vec3(1.0), clamp(p - 1.0, 0.0, 1.0), c.y);
}

vec3 rgb2hsv(vec3 c) {
    vec4 K = vec4(0.0, -1.0 / 3.0, 2.0 / 3.0, -1.0);
    vec4 p = mix(vec4(c.bg, K.wz), vec4(c.gb, K.xy), step(c.b, c.g));
    vec4 q = mix(vec4(p.xyw, c.r), vec4(c.r, p.yzx), step(p.x, c.r));
    float d = q.x - min(q.w, q.y);
    float e = 1.0e-10;
    return vec3(abs(q.z + (q.w - q.y) / (6.0 * d + e)), d / (q.x + e), q.x);
}
#endif
