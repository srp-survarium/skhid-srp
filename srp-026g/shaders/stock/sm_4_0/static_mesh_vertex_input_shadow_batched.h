////////////////////////////////////////////////////////////////////////////
//	Static meshes batched for the shadow maps (vertex_base_shadow_batched.vs):
//	the geometry is baked into one buffer in world space, so the vertex keeps
//	its local position (for the wind) in TEXCOORD0 and its uv in TEXCOORD1
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_SHADOW_BATCHED_H_INCLUDED
#define SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_SHADOW_BATCHED_H_INCLUDED

#include "common_functions.h"
#include "common_cbuffers.h"
#include "vsf_tangent_space_transform.h"

struct vertex_input_struct
{
	float3	position			: POSITION;
	float3	local_position		: TEXCOORD0;
	float2	tc					: TEXCOORD1;
};

struct vertex_output_struct
{
	float4  homogeneous_position: SV_Position;
	float3	position			: TEXCOORD0;
	float2	tc					: TEXCOORD1;
};

void add_wind_motion(in float3 local_position, inout float3 position)
{
#if CONFIG_WIND_MOTION==1
	float dist  				= length(local_position) * local_position.y;
	float s, c;

	const float period			=	0.25f;
	const float movement_mult 	=	0.07125f;

	float time					=	wind_scale * scene_time;
	dist						*=	wind_scale;
	dist						*=	movement_mult;

	sincos						(time + time + period, s, c);

	position.x 					+=  dist * s;
	position.z 					+=  dist * c;
#endif
}

void fill_output_vertex(in vertex_input_struct input, out vertex_output_struct output)
{
	float3 position				= input.position;
	add_wind_motion				(input.local_position, position);
	output.homogeneous_position	= mul( m_WVP,  float4( position, 1.f));
	output.position				= mul( m_W,  float4( position, 1.f));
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
	return parameters;
}

#endif // #ifndef SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_SHADOW_BATCHED_H_INCLUDED
