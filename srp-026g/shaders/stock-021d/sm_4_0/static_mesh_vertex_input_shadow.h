////////////////////////////////////////////////////////////////////////////
//	0.21d's static meshes in the depth and shadow passes (depth_accumulate.ps,
//	vertex_base_shadow.vs): the position, the uv, the normal and the colour (both
//	unread) in, the world position and the uv out; the wind's sway (no detailed
//	bending), no displacement
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_SHADOW_H_INCLUDED
#define SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_SHADOW_H_INCLUDED

#include "common_functions.h"
#include "common_cbuffers.h"
#include "wind.h"
#include "vsf_tangent_space_transform.h"

struct vertex_input_struct
{
	float4	position			: POSITION;
	float4	tc					: TEXCOORD0;
	float4	normal				: NORMAL;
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
	float4	position			: TEXCOORD0;
	float4	tc					: TEXCOORD1;
};

#if CONFIG_USE_INSTANCING
Buffer<float4>	s_buffer : register(vs, t0);

cbuffer buffer_offset_cb
{
	int			buffer_offset;
}
#endif // #if CONFIG_USE_INSTANCING

void fill_output_vertex(in vertex_input_struct input, out vertex_output_struct output)
{
#if CONFIG_USE_INSTANCING
	int index					= buffer_offset + input.instance_id * 4;
	float4x4 world				= transpose(float4x4(
									s_buffer.Load(index + 0),
									s_buffer.Load(index + 1),
									s_buffer.Load(index + 2),
									s_buffer.Load(index + 3)));
	float3 position				= mul(world, float4(input.position.xyz, 1.f)).xyz;
	float3 object_position		= float3(world[0][3], world[1][3], world[2][3]);
#else // #if CONFIG_USE_INSTANCING
	float3 position				= mul(m_W, float4(input.position.xyz, 1.f));
	float3 object_position		= float3(m_W[0][3], m_W[1][3], m_W[2][3]);
#endif // #if CONFIG_USE_INSTANCING

	// the coloured statics' detailed bending reads the colour, which this layout has not
#if CONFIG_WIND_MOTION==2 || ( CONFIG_WIND_MOTION==1 && CONFIG_VERTEX_INPUT_TYPE!=2 )
	add_base_wind_motion		(input.position.xyz, object_position, position);
#endif

	output.homogeneous_position	= mul(m_VP, float4(position, 1.f));
	output.position				= float4(position, 1.f);
	output.tc 					= input.tc;
}

material_parameters get_material_parameters(inout vertex_output_struct input)
{
	material_parameters 				parameters;
	clear_material_parameters			(parameters);
	parameters.world_position			= input.position.xyz;
	parameters.tc 						= input.tc.xy;
	parameters.detail_tc 				= input.tc.xy;
	return parameters;
}

#endif // #ifndef SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_SHADOW_H_INCLUDED
