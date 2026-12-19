////////////////////////////////////////////////////////////////////////////
//	Static meshes for the LPV's geometry (vertex_base_lpv.vs and the passes
//	that fill the reflective shadow map): position, normal and colour
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_LPV_H_INCLUDED
#define SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_LPV_H_INCLUDED

#include "common_functions.h"
#include "common_cbuffers.h"
#include "vsf_tangent_space_transform.h"

struct vertex_input_struct
{
	float3	position			: POSITION;
	float4	normal				: NORMAL;
	float4	color				: TEXCOORD0;
};

struct vertex_output_struct
{
	float4  homogeneous_position: SV_Position;
	float3	position			: TEXCOORD0;
	float3	normal				: TEXCOORD1;
	float3	color				: TEXCOORD2;
};

void fill_output_vertex(in vertex_input_struct input, out vertex_output_struct output)
{
	output.homogeneous_position	= mul(m_WVP, float4(input.position, 1.f));
	output.position				= mul(m_W, float4(input.position, 1.f));
	output.normal				= mul((float3x3)m_W, unpack_normal( unpack_D3DCOLOR( input.normal.xyz)));
	output.color				= input.color.xyz;
}

material_parameters get_material_parameters(inout vertex_output_struct input)
{
	material_parameters 				parameters;
	clear_material_parameters			(parameters);

	parameters.world_position			= input.position;
	parameters.normal					= input.normal;
	parameters.color					= float4( input.color, 1.0f);

	return parameters;
}

#endif // #ifndef SHADERS_SM_4_0_STATIC_MESH_VERTEX_INPUT_LPV_H_INCLUDED
