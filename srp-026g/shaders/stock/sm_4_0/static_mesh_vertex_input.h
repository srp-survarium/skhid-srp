////////////////////////////////////////////////////////////////////////////
//	Created		: 28.01.2011
//	Author		: Nikolay Partas
//	Copyright (C) GSC Game World - 2011
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_H_INCLUDED
#define SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_H_INCLUDED

#include "common_functions.h"
#include "common_cbuffers.h"
#include "wind.h"
#include "vsf_tangent_space_transform.h"
#include "psf_tc_modifiers.h"

struct vertex_input_struct
{
	float4	position			: POSITION;
	float4	normal				: NORMAL;
	float4	tangent				: TANGENT;
	float4	binormal			: BINORMAL;
	float4	tc					: TEXCOORD0;
#if CONFIG_VERTEX_INPUT_TYPE==2
	float4	color				: COLOR;
#endif // #if CONFIG_VERTEX_INPUT_TYPE==2
#if CONFIG_USE_INSTANCING
	uint	instance_id			: SV_InstanceID;
#endif // #if CONFIG_USE_INSTANCING
};

struct vertex_output_struct
{
	float4  homogeneous_position: SV_Position;
	float4	tbn_x				: TEXCOORD0;
	float4	tbn_y				: TEXCOORD1;
	float4	tbn_z				: TEXCOORD2;
	float4	position			: TEXCOORD3;
	float4	view_position		: TEXCOORD4;
	float4	projected_position	: TEXCOORD5;
	float4	tc					: TEXCOORD6;
#if CONFIG_VERTEX_INPUT_TYPE==2
	float4	color				: TEXCOORD7;
	float4	vertex_blend		: TEXCOORD8;
#endif // #if CONFIG_VERTEX_INPUT_TYPE==2
#if SRP_MOTION_DATA
	float4	prev_view_position	: TEXCOORD9;
#endif
};

#if SRP_MOTION_DATA
// Patch 450's (grassmesh_vertex_input.h says what they hold).
float4		srp_motion_view_x;
float4		srp_motion_view_y;
float4		srp_motion_view_z;
float4		srp_motion_wind;

float3 srp_previous_view(float3 world_position)
{
	float4 p					= float4(world_position, 1.f);
	return float3(dot(srp_motion_view_x, p), dot(srp_motion_view_y, p), dot(srp_motion_view_z, p));
}
#endif

float		displacement_sequence_array_width;
float		displacement_sequence_array_height;
float		displacement_sequence_play_speed;

Texture2D	t_displacement;

#if CONFIG_USE_DISPLACEMENT
// the height of a displacement sequence (an atlas of frames) under the vertex, the frames blended
float get_displacement(float2 tc, float3 position)
{
	float2 frame_tc				= frac(tc * displacement_tile);
	float time					= displacement_sequence_play_speed * scene_time + length(position.xy * 0.1f);

	float2 next_tc				= psf_calculate_sequence_tc(frame_tc, displacement_sequence_array_width, displacement_sequence_array_height, 1.f, time);
	float2 current_tc			= psf_calculate_sequence_tc(frame_tc, displacement_sequence_array_width, displacement_sequence_array_height, 0.f, time);
	float blend					= frac((displacement_sequence_array_width * displacement_sequence_array_height) * frac(time));

	uint width, height;
	t_displacement.GetDimensions(width, height);
	float2 size					= float2(width, height);

	float next					= t_displacement.Load(uint3(next_tc * size, 0)).y * displacement_scale;
	float current				= t_displacement.Load(uint3(current_tc * size, 0)).y * displacement_scale;
	return lerp(current, next, blend);
}

#if SRP_MOTION_DATA
// the same at another time: the frame before's, for the motion pass
float get_displacement_at(float scene_time_at, float2 tc, float3 position)
{
	float2 frame_tc				= frac(tc * displacement_tile);
	float time					= displacement_sequence_play_speed * scene_time_at + length(position.xy * 0.1f);

	float2 next_tc				= psf_calculate_sequence_tc(frame_tc, displacement_sequence_array_width, displacement_sequence_array_height, 1.f, time);
	float2 current_tc			= psf_calculate_sequence_tc(frame_tc, displacement_sequence_array_width, displacement_sequence_array_height, 0.f, time);
	float blend					= frac((displacement_sequence_array_width * displacement_sequence_array_height) * frac(time));

	uint width, height;
	t_displacement.GetDimensions(width, height);
	float2 size					= float2(width, height);

	float next					= t_displacement.Load(uint3(next_tc * size, 0)).y * displacement_scale;
	float current				= t_displacement.Load(uint3(current_tc * size, 0)).y * displacement_scale;
	return lerp(current, next, blend);
}
#endif // #if SRP_MOTION_DATA
#endif // #if CONFIG_USE_DISPLACEMENT

#if CONFIG_USE_INSTANCING
Buffer<float4>	s_buffer : register(vs, t0);

cbuffer buffer_offset_cb
{
	int			buffer_offset;
}
#endif // #if CONFIG_USE_INSTANCING

void fill_output_vertex(in vertex_input_struct input, out vertex_output_struct output)
{
	float3 normal				= unpack_normal( unpack_D3DCOLOR( input.normal.xyz));
	float3 tangent				= unpack_normal( unpack_D3DCOLOR( input.tangent.xyz));
	float3 binormal				= unpack_normal( unpack_D3DCOLOR( input.binormal.xyz));

#if SRP_MOTION_DATA
	float3 prev_local			= input.position.xyz;
	float3 prev_normal			= normal;
#if CONFIG_USE_DISPLACEMENT
	float prev_displacement		= get_displacement_at(srp_motion_wind.w, input.tc.xy, input.position.xyz);
	prev_local					+= normal * prev_displacement;
	prev_normal.z				+= prev_displacement;
#endif // #if CONFIG_USE_DISPLACEMENT
#endif // #if SRP_MOTION_DATA

#if CONFIG_USE_DISPLACEMENT
	float displacement			= get_displacement(input.tc.xy, input.position.xyz);
	input.position.xyz			+= normal * displacement;
	normal.z					+= displacement;
#endif // #if CONFIG_USE_DISPLACEMENT

#if CONFIG_USE_INSTANCING
	int index					= buffer_offset + input.instance_id * 4;
	float4x4 world				= transpose(float4x4(
									s_buffer.Load(index + 0),
									s_buffer.Load(index + 1),
									s_buffer.Load(index + 2),
									s_buffer.Load(index + 3)));
	float3 position				= mul(world, float4(input.position.xyz, 1.f)).xyz;
	float3 object_position		= float3(world[0][3], world[1][3], world[2][3]);
	float3x3 world_view			= mul((float3x3)m_V, (float3x3)world);
#else // #if CONFIG_USE_INSTANCING
	float3 position				= mul(m_W, float4(input.position.xyz, 1.f));
	float3 object_position		= float3(m_W[0][3], m_W[1][3], m_W[2][3]);
	float3x3 world_view			= (float3x3)m_WV;
#endif // #if CONFIG_USE_INSTANCING

#if CONFIG_VERTEX_INPUT_TYPE==2 && CONFIG_WIND_MOTION==1
	add_detailed_bending		(normal, input.color, position);
#elif CONFIG_WIND_MOTION==1 || CONFIG_WIND_MOTION==2
	add_base_wind_motion		(input.position.xyz, object_position, position);
#endif

#if SRP_MOTION_DATA
	// the same vertex at the frame before's time and wind (a static's transform is this frame's:
	// one the game moves is drawn by its transforms, motion_vectors_accumulation.ps)
#if CONFIG_USE_INSTANCING
	float3 prev_position		= mul(world, float4(prev_local, 1.f)).xyz;
#else // #if CONFIG_USE_INSTANCING
	float3 prev_position		= mul(m_W, float4(prev_local, 1.f));
#endif // #if CONFIG_USE_INSTANCING
#if CONFIG_VERTEX_INPUT_TYPE==2 && CONFIG_WIND_MOTION==1
	add_detailed_bending_at		(srp_motion_wind, prev_normal, input.color, prev_position);
#elif CONFIG_WIND_MOTION==1 || CONFIG_WIND_MOTION==2
	add_base_wind_motion_at		(srp_motion_wind, prev_local, object_position, prev_position);
#endif
#endif // #if SRP_MOTION_DATA

	float3 view_position		= mul(m_V, float4(position, 1.f));

	output.position				= float4(position, 1.f);
	output.view_position		= float4(view_position, 1.f);
	output.homogeneous_position	= mul(m_P, float4(view_position, 1.f));
#if SRP_MOTION_DATA
	output.prev_view_position	= float4(srp_previous_view(prev_position), 1.f);
#endif
	output.projected_position	= output.homogeneous_position;

	float3 tbn_x, tbn_y, tbn_z;
	vsf_tangent_space_transform	(world_view, normal, tangent, binormal, tbn_x, tbn_y, tbn_z);
	output.tbn_x				= float4(tbn_x, 0.f);
	output.tbn_y				= float4(tbn_y, 0.f);
	output.tbn_z				= float4(tbn_z, 0.f);

	output.tc 					= float4(input.tc.xy, 0.f, 0.f);

#if CONFIG_VERTEX_INPUT_TYPE==2
	output.color				= input.color;
	output.vertex_blend			= float4(input.color.w, 0.f, 0.f, 0.f);
#endif // #if CONFIG_VERTEX_INPUT_TYPE==2
}

material_parameters get_material_parameters(inout vertex_output_struct input)
{
	material_parameters 				parameters;
	clear_material_parameters			(parameters);
	parameters.world_position			= input.position.xyz;
	parameters.world_view_position 		= input.view_position;
	parameters.tc 						= input.tc.xy;
#if SRP_STATIC_DETAIL_UV
	// Both the tiled detail and the alpha blend mask start at the mesh uv.
	// Only the detail colour applies the tile multiplier.
	parameters.detail_tc				= input.tc.xy;
#else
	// detail_tc is left at 0 (as shipped: static meshes read their detail map at uv 0, issue #4311);
	// stock/ must keep it so
#endif
	parameters.normal 					= float3( input.tbn_x.z, input.tbn_y.z, input.tbn_z.z );
	parameters.tangent_to_viewspace 	= float3x3( input.tbn_x.xyz, input.tbn_y.xyz, input.tbn_z.xyz);
#if CONFIG_VERTEX_INPUT_TYPE==2
	parameters.color					= input.color;
	parameters.vertex_blend				= input.vertex_blend.x;
#else // #if CONFIG_VERTEX_INPUT_TYPE==2
	// without vertex colours the blend weight is the uv's x (as shipped: the plain statics' blended
	// materials read v7.x)
	parameters.vertex_blend				= input.tc.x;
#endif // #if CONFIG_VERTEX_INPUT_TYPE==2
	return parameters;
}

#endif // #ifndef SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_H_INCLUDED
