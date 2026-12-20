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
// a family that lights the particles offscreen (offscreen_lighting_common.h, included before this) also
// gets each vertex's fog, and its lighting or its view-space position and cascade
#ifdef OFFSCREEN_LIGHTING_COMMON_H_INCLUDED
#	include "atmospheric_scattering_common.h"
#	include "fog_common.h"
#	define OFFSCREEN_PARTICLE_VERTEX	1
Texture2D	t_rayleigh_scattering;
#endif // #ifdef OFFSCREEN_LIGHTING_COMMON_H_INCLUDED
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
#if OFFSCREEN_PARTICLE_VERTEX
	float4	fog					: TEXCOORD5;
#	if GLOBAL_PARTICLE_QUALITY == 0
	float4	lighting			: TEXCOORD6;
#	else // #if GLOBAL_PARTICLE_QUALITY == 0
	nointerpolation float4	view_position_and_cascade	: TEXCOORD7;
#	endif // #if GLOBAL_PARTICLE_QUALITY == 0
#endif // #if OFFSCREEN_PARTICLE_VERTEX
#if CONFIG_USE_SUBUV	
	float4	tc1					: TEXCOORD8;
#endif // #if CONFIG_USE_SUBUV
};

void fill_output_vertex(in vertex_input_struct input, out vertex_output_struct output)
{
	output.color	  			= input.color;
	output.normal				= input.normal;
	output.position				= input.position;
	output.tangent				= input.right;
	output.binormal				= -input.up;
	output.tc		  			= input.tc;
	output.size					= input.size;
	// assigned after the copies: the offscreen family's schedule shows it
	output.homogeneous_position = mul(m_VP, float4(input.position, 1.0f));
#if OFFSCREEN_PARTICLE_VERTEX
	// view_direction (TEXCOORD5) is the particle's centre: the fog and the lighting are the centre's
	output.fog					= calculate_fog( input.view_direction - eye_position, to_sun_direction, t_rayleigh_scattering );
	float3 view_position		= mul( m_V, float4( input.view_direction, 1.0f ) );
#	if GLOBAL_PARTICLE_QUALITY == 0
	output.lighting				= float4( offscreen_vertex_lighting( view_position, input.normal ), 1.0f );
#	else // #if GLOBAL_PARTICLE_QUALITY == 0
	output.view_position_and_cascade	= float4( view_position, offscreen_cascade( view_position ) );
#	endif // #if GLOBAL_PARTICLE_QUALITY == 0
#endif // #if OFFSCREEN_PARTICLE_VERTEX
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
