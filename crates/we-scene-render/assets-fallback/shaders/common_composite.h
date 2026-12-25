// Clean-room fallback composite helpers (MIT-NC).
#ifndef WBH_COMMON_COMPOSITE_H
#define WBH_COMMON_COMPOSITE_H
#include "common.h"
#include "common_blending.h"
uniform float g_CompositeAlpha; // {"material":"compositealpha","default":1}
uniform vec2 g_CompositeOffset; // {"material":"compositeoffset","default":"0 0"}
uniform vec3 g_CompositeColor; // {"material":"compositecolor","default":"1 1 1"}

vec2 ApplyCompositeOffset(vec2 texCoords, vec2 textureResolution) {
#if COMPOSITE != 0
    return texCoords + g_CompositeOffset / max(textureResolution, vec2(1.0));
#else
    return texCoords;
#endif
}

vec4 ApplyComposite(vec4 original, vec4 effect) {
#if COMPOSITEMONO == 1
    effect.rgb = vec3(greyscale(effect.rgb));
#endif
    effect.rgb *= g_CompositeColor;
#if COMPOSITE == 0
    return effect;
#elif COMPOSITE == 1
    effect.rgb = ApplyBlending(BLENDMODE, original.rgb, effect.rgb, effect.a * g_CompositeAlpha);
    effect.a = max(effect.a * saturate(g_CompositeAlpha), original.a);
#elif COMPOSITE == 2
    effect.a *= saturate(g_CompositeAlpha);
    effect = mix(effect, original, original.a);
#elif COMPOSITE == 3
    effect.a *= saturate(g_CompositeAlpha);
    effect.a *= 1.0 - original.a;
#endif
    return effect;
}
#endif
