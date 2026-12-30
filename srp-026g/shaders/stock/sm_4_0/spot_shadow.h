////////////////////////////////////////////////////////////////////////////
//	Created		: 07.04.2011
//	Author		: Nikolay Partas
//	Copyright (C) GSC Game World - 2011
////////////////////////////////////////////////////////////////////////////
// 0.26g: the local lights' shadow map and its constants; the filter is each accumulator's own, its
// kernel by GLOBAL_SHADOWMAP_QUALITY (shadow_quality.h).

#ifndef SHADERS_SM_4_0_SPOT_SHADOW_H_INCLUDED
#define SHADERS_SM_4_0_SPOT_SHADOW_H_INCLUDED

#include "common_defines.h"

Texture2D					shadowmap_texture;

float4x4					view_to_light_matrix;
float						shadow_z_bias;
float						shadow_transparency;

float shadow_map_size;

static const float2 kernel_offset_4[4] =
{
	float2( -1.0f, -1.0f),
	float2(  1.0f, -1.0f),
	float2( -1.0f,  1.0f),
	float2(  1.0f,  1.0f)
};

static const float2 poisson_disk[16] = {
	float2( -0.94201624, -0.39906216 ),
	float2( 0.94558609, -0.76890725 ),
	float2( -0.094184101, -0.92938870 ),
	float2( 0.34495938, 0.29387760 ),
	float2( -0.91588581, 0.45771432 ),
	float2( -0.81544232, -0.87912464 ),
	float2( -0.38277543, 0.27676845 ),
	float2( 0.97484398, 0.75648379 ),
	float2( 0.44323325, -0.97511554 ),
	float2( 0.53742981, -0.47373420 ),
	float2( -0.26496911, -0.41893023 ),
	float2( 0.79197514, 0.19090188 ),
	float2( -0.24188840, 0.99706507 ),
	float2( -0.81409955, 0.91437590 ),
	float2( 0.19984126, 0.78641367 ),
	float2( 0.14383161, -0.14100790 ),
};

#include "ssdo_common.h"

#endif // #ifndef SHADERS_SM_4_0_SPOT_SHADOW_H_INCLUDED
