////////////////////////////////////////////////////////////////////////////
//	Created		: 05.08.2010
//	Author		: Nikolay Partas
//	Copyright (C) GSC Game World - 2010
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_PARTICLE_BEAMTRAIL_VERTEX_INPUT_H_INCLUDED
#define SHADERS_SM_4_0_PARTICLE_BEAMTRAIL_VERTEX_INPUT_H_INCLUDED

#include "common_functions.h"
#include "common_cbuffers.h"

struct vertex_input_struct
{
	float3	position			: POSITION;
	float3	normal				: NORMAL;
	float4	color				: TEXCOORD0;
	float2	tc					: TEXCOORD1;
};

struct vertex_output_struct
{
	float4  homogeneous_position: SV_Position;
	float3	position			: TEXCOORD0;
	float3	normal				: TEXCOORD1;
	float4	color				: TEXCOORD2;
	float2	tc					: TEXCOORD3;
};

void fill_output_vertex(in vertex_input_struct input, out vertex_output_struct output)
{
	output.homogeneous_position	= mul(m_VP,  float4(input.position, 1.f));
	output.position				= input.position;
	output.normal				= input.normal;
	output.color				= input.color;
	output.tc 					= input.tc;
}

material_parameters get_material_parameters(inout vertex_output_struct input)
{
	material_parameters 				parameters;
	clear_material_parameters			(parameters);
	parameters.world_position			= input.position;
	parameters.world_view_position 		= float4(mul(m_V, float4( input.position, 1.f)), 1.0f);
	parameters.tc 						= input.tc;
	parameters.detail_tc 				= input.tc;
	parameters.normal 					= mul(m_V, float4(input.normal, 0.0f)).xyz;
	parameters.color					= input.color;
	parameters.tangent_to_viewspace 	= float3x3( float3(1.0f, 0.0f, 0.0f), float3(0.0f, 1.0f, 0.0f), float3(0.0f, 0.0f, 1.0f));
	return parameters;
}

#endif // #ifndef SHADERS_SM_4_0_PARTICLE_BEAMTRAIL_VERTEX_INPUT_H_INCLUDED
