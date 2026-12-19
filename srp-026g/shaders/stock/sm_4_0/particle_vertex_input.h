////////////////////////////////////////////////////////////////////////////
//	Created		: 05.08.2010
//	Author		: Nikolay Partas
//	Copyright (C) GSC Game World - 2010
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_PARTICLE_VERTEX_INPUT_H_INCLUDED
#define SHADERS_SM_4_0_PARTICLE_VERTEX_INPUT_H_INCLUDED

#include "common_functions.h"
#include "common_cbuffers.h"
#include "common_defines.h"
#include "vsf_tangent_space_transform.h"

struct vertex_input_struct
{
	float3	position			: POSITION;
	float4	color				: TEXCOORD0;
	float2	tc					: TEXCOORD1;
	float2	size				: TEXCOORD2;
	float	rotation			: TEXCOORD3;
	float3	prev_position		: TEXCOORD4;
	float3	view_direction		: TEXCOORD5;
	float3	right				: TEXCOORD6;
	float3	up					: TEXCOORD7;
	float3	normal				: TEXCOORD8;
#if CONFIG_USE_SUBUV
	float2	size_tc				: TEXCOORD9;
	float4	blend_tc			: TEXCOORD10;
#endif // #if CONFIG_USE_SUBUV
};

struct vertex_output_struct
{
	float4  homogeneous_position: SV_Position;
	float4	color				: COLOR;
	float3	normal				: NORMAL;
	float3	position			: TEXCOORD0;
	float3  tangent				: TEXCOORD1;
	float3  binormal			: TEXCOORD2;
	float2	tc					: TEXCOORD3;
	float2	size				: TEXCOORD4;
#if CONFIG_USE_SUBUV	
	float4	tc1					: TEXCOORD8;
#endif // #if CONFIG_USE_SUBUV
};

void fill_output_vertex(in vertex_input_struct input, out vertex_output_struct output)
{
	output.homogeneous_position = mul(m_VP, float4(input.position, 1.0f));
	output.color	  			= input.color;
	output.normal				= input.normal;
	output.position				= input.position;
	output.tangent				= input.right;
	output.binormal				= -input.up;
	output.tc		  			= input.tc;
	output.size					= input.size;
#if CONFIG_USE_SUBUV
	output.tc1		  			= input.blend_tc;
#endif // #if CONFIG_USE_SUBUV
}

material_parameters get_material_parameters(inout vertex_output_struct input)
{
	material_parameters 				parameters;
	clear_material_parameters			(parameters);
	parameters.world_position			= input.position;
	parameters.world_view_position 		= float4(mul(m_V, float4( input.position, 1.f)), 1.0f);
	parameters.world_view_proj_position = float4(0.0f, 0.0f, 0.0f, 1.0f);
	parameters.tc 						= input.tc;
#if CONFIG_USE_SUBUV
	parameters.sub_uv					= input.tc1;
#endif // #if CONFIG_USE_SUBUV
	parameters.detail_tc 				= input.tc;
	parameters.color 					= input.color;
	parameters.normal 					= mul(m_V, float4(input.normal, 0.0f)).xyz;
	parameters.tangent_to_viewspace 	= mul((float3x3)m_V, transpose(float3x3(input.tangent, input.binormal, input.normal)));
	return parameters;
}

#endif // #ifndef SHADERS_SM_4_0_PARTICLE_VERTEX_INPUT_H_INCLUDED
