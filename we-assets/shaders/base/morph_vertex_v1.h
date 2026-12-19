#ifndef MORPH_VERTEX_V1_H
#define MORPH_VERTEX_V1_H

#if SHADERVERSION < 70
#define MORPH_UNIFORM_COUNT 12
#define MORPH_UNIFORM_COUNT_UINT 12u
#define MORPH_TARGET_COUNT(offsets) ((offsets)[0] % MORPH_UNIFORM_COUNT_UINT)
#define MORPH_TARGET_INDEX(target) (1u + (target))
#define MORPH_POSITION_SCALE(weights) ((weights)[0])
#else
#define MORPH_UNIFORM_COUNT 16
#define MORPH_TARGET_COUNT(offsets) g_MorphTargetCount
#define MORPH_TARGET_INDEX(target) (target)
#define MORPH_POSITION_SCALE(weights) g_MorphPositionScale
#endif

#if HLSL && SHADERVERSION >= 70
#define DECLARE_MORPH_SAMPLER_PARAMETER(name) in uint name
#define MAKE_MORPH_SAMPLER_ARGUMENT(name) 0u
#define MAKE_MORPH_TEXEL_ARGUMENT(name) CAST4(0.0)
#else
#define DECLARE_MORPH_SAMPLER_PARAMETER(name) DECLARE_SAMPLER2D_PARAMETER(name)
#define MAKE_MORPH_SAMPLER_ARGUMENT(name) MAKE_SAMPLER2D_ARGUMENT(name)
#define MAKE_MORPH_TEXEL_ARGUMENT(name) name
#endif

#if MORPHING
#if SHADERVERSION < 70
uniform uint g_MorphOffsets[12];
uniform float g_MorphWeights[12];
#else
uniform uint g_MorphTargetCount;
uniform float g_MorphPositionScale;
uniform uint g_MorphOffsets[16];
uniform float g_MorphWeights[16];
#endif

#if HLSL && SHADERVERSION >= 70
ByteAddressBuffer g_MorphBuffer : register(MORPH_BUFFER_REGISTER);

float DecodeMorphSnorm16(uint bits)
{
	int value = CASTI(bits << 16u) >> 16;
	return max(CASTF(value) / 32767.0, -1.0);
}

vec4 LoadMorphBuffer8(uint index)
{
	uint byteOffset = index * 8u;
	uint morphData0 = g_MorphBuffer.Load(byteOffset);
	uint morphData1 = g_MorphBuffer.Load(byteOffset + 4u);
	return vec4(DecodeMorphSnorm16(morphData0), DecodeMorphSnorm16(morphData0 >> 16u),
		DecodeMorphSnorm16(morphData1), DecodeMorphSnorm16(morphData1 >> 16u));
}

void LoadMorphBuffer12(uint index, out vec3 position, out vec3 normal)
{
	uint byteOffset = index * 12u;
	uint morphData0 = g_MorphBuffer.Load(byteOffset);
	uint morphData1 = g_MorphBuffer.Load(byteOffset + 4u);
	uint morphData2 = g_MorphBuffer.Load(byteOffset + 8u);
	position = vec3(DecodeMorphSnorm16(morphData0), DecodeMorphSnorm16(morphData0 >> 16u), DecodeMorphSnorm16(morphData1));
	normal = vec3(DecodeMorphSnorm16(morphData1 >> 16u), DecodeMorphSnorm16(morphData2), DecodeMorphSnorm16(morphData2 >> 16u));
}
#endif
#endif

#endif
