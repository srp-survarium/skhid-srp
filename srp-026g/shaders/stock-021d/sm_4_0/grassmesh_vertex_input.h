////////////////////////////////////////////////////////////////////////////
//	Created		: 23.03.2012
//	Author		: Nikolay Partas
//	Copyright (C) GSC Game World - 2012
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_GRASSMESH_VERTEX_INPUT_H_INCLUDED
#define SHADERS_SM_4_0_GRASSMESH_VERTEX_INPUT_H_INCLUDED

#include "common_functions.h"
#include "common_cbuffers.h"
#include "vsf_tangent_space_transform.h"

float4		patch_parameters;

struct vertex_input_struct
{
	float4	position					: POSITION;
	float4	normal						: NORMAL;
	float4	tangent						: TANGENT;
	float4	binormal					: BINORMAL;
	float4	tc							: TEXCOORD0;
	float4	world_position				: WorldPosition;
	float4	world_transform_0			: WorldTransform0;
	float4	world_transform_1			: WorldTransform1;
	float4	world_transform_2			: WorldTransform2;
	float4	grass_color					: GrassColor;
};

struct vertex_output_struct
{
	float4  homogeneous_position		: SV_Position;
	float4	normal						: NORMAL;
	float4	position					: TEXCOORD0;
	float4	tc							: TEXCOORD1;
	float4	tbn_x						: TEXCOORD2;
	float4	tbn_y						: TEXCOORD3;
	float4	tbn_z						: TEXCOORD4;
	float4	color						: TEXCOORD5;
#if SRP_MOTION_DATA
	float4	prev_view_position			: TEXCOORD6;
#endif
};

#if SRP_MOTION_DATA
// Patch 450's (0.26g's grassmesh_vertex_input.h says what they hold).
float4		srp_motion_view_x;
float4		srp_motion_view_y;
float4		srp_motion_view_z;
float4		srp_motion_wind;

float3 srp_previous_view(float3 world_position)
{
	float4 p							= float4(world_position, 1.f);
	return float3(dot(srp_motion_view_x, p), dot(srp_motion_view_y, p), dot(srp_motion_view_z, p));
}
#endif

void fill_output_vertex(in vertex_input_struct input, out vertex_output_struct output)
{
	float scale							= input.grass_color.w * 10.f;
	float3 local_position				= scale * input.position.xyz;

	float4x4 world_transform			= float4x4(
											float4(input.world_transform_0.x * 2.f - 1.f, input.world_transform_1.x * 2.f - 1.f, input.world_transform_2.x * 2.f - 1.f, input.world_position.x),
											float4(input.world_transform_0.y * 2.f - 1.f, input.world_transform_1.y * 2.f - 1.f, input.world_transform_2.y * 2.f - 1.f, input.world_position.y),
											float4(input.world_transform_0.z * 2.f - 1.f, input.world_transform_1.z * 2.f - 1.f, input.world_transform_2.z * 2.f - 1.f, input.world_position.z),
											float4(0.f, 0.f, 0.f, 1.f));
	float3 position						= mul(world_transform, float4(local_position, 1.f)).xyz;

	float random_height					= get_random_value(position.xz * 0.1f) * 0.5f + 0.5f;
	float random_gust					= get_random_value(position.xz * 100.f) + 0.25f;

	float height						= local_position.y * 0.25f;
	float dist							= height * length(local_position) * wind_info_parameters.z;
	float3 object_position				= mul(m_W, float4(local_position, 1.f));
	float frequency						= input.world_transform_0.w;
	float gust_speed					= random_gust * 500.f;
	float gust_time						= random_gust * frequency * scene_time;
	float gust_x						= sin(gust_time * 16.f + gust_speed * object_position.x) + 0.75f;
	float gust_z						= cos(gust_speed * object_position.z + gust_time);
	float gust							= (((random_gust * wind_info_parameters.z) * (height * length(local_position))) * gust_x) * abs(gust_z) * 0.5f;
	float c								= cos((object_position.z * 0.81f + scene_time) * frequency);
	float bend							= pow(c, 2) * dist * 0.5f;

	float2 direction					= normalize(wind_info_parameters.xy);
	float3 wind_offset;
	wind_offset.xz						= gust * direction + bend * direction;
	float height_scale					= random_height * 2.f;
	wind_offset.y						= -(height_scale * length(wind_offset.xz));

#if SRP_MOTION_DATA
	// the same sway at the frame before's time and wind
	float prev_dist						= height * length(local_position) * srp_motion_wind.z;
	float prev_gust_time				= random_gust * frequency * srp_motion_wind.w;
	float prev_gust_x					= sin(prev_gust_time * 16.f + gust_speed * object_position.x) + 0.75f;
	float prev_gust_z					= cos(gust_speed * object_position.z + prev_gust_time);
	float prev_gust						= (((random_gust * srp_motion_wind.z) * (height * length(local_position))) * prev_gust_x) * abs(prev_gust_z) * 0.5f;
	float prev_c						= cos((object_position.z * 0.81f + srp_motion_wind.w) * frequency);
	float prev_bend						= pow(prev_c, 2) * prev_dist * 0.5f;
	float2 prev_direction				= normalize(srp_motion_wind.xy);
	float3 prev_offset;
	prev_offset.xz						= prev_gust * prev_direction + prev_bend * prev_direction;
	prev_offset.y						= -(height_scale * length(prev_offset.xz));
	output.prev_view_position			= float4(srp_previous_view(position + prev_offset), 1.f);
#endif

	position							+= wind_offset;

	output.homogeneous_position			= mul(m_VP, float4(position, 1.f));
	output.position						= float4(position, 1.f);

	float3x3 world_view					= mul((float3x3)m_V, (float3x3)world_transform);
	output.normal						= float4(mul(world_view, input.normal.xyz), 0.f);
	output.tc							= input.tc;

	float3 normal						= unpack_normal( unpack_D3DCOLOR( input.normal.xyz));
	float3 tangent						= unpack_normal( unpack_D3DCOLOR( input.tangent.xyz));
	float3 binormal						= unpack_normal( unpack_D3DCOLOR( input.binormal.xyz));
	float3x3 TBN						= mul(world_view, transpose(float3x3(tangent, binormal, normal)));
	output.tbn_x						= float4(TBN[0], 0.f);
	output.tbn_y						= float4(TBN[1], 0.f);
	output.tbn_z						= float4(TBN[2], 0.f);

	output.color						= float4(input.grass_color.xyz, 1.f);
}

material_parameters get_material_parameters(inout vertex_output_struct input)
{
	material_parameters 				parameters;
	clear_material_parameters			(parameters);
	parameters.world_position			=	input.position.xyz;
	parameters.world_view_position 		=	float4(mul(m_V, float4( input.position.xyz, 1.f)), 1.0f);
	parameters.tc 						=	input.tc.xy;
	parameters.detail_tc 				=	input.tc.xy;
	parameters.normal 					=	normalize(float3(input.tbn_x.z, input.tbn_y.z, input.tbn_z.z));
	parameters.tangent_to_viewspace 	=	float3x3( input.tbn_x.xyz, input.tbn_y.xyz, input.tbn_z.xyz);
	parameters.color					=	input.color;
	return parameters;
}

#endif // #ifndef SHADERS_SM_4_0_GRASSMESH_VERTEX_INPUT_H_INCLUDED
