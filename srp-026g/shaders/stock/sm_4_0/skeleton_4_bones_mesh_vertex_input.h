////////////////////////////////////////////////////////////////////////////
//	Created		: 28.01.2011
//	Author		: Nikolay Partas
//	Copyright (C) GSC Game World - 2011
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_SKELETON_4_BONES_MESH_VERTEX_INPUT_H_INCLUDED
#define SHADERS_SM_4_0_SKELETON_4_BONES_MESH_VERTEX_INPUT_H_INCLUDED

#include "common_functions.h"
#include "common_cbuffers.h"
#include "bone_weights.h"
#include "vsf_tangent_space_transform.h"

cbuffer	skeleton_bones
{
	float4x4	bones_matrices[80];
}

cbuffer	skeleton_bones_prev
{
	float4x4	prev_bones_matrices[80];
}

struct vertex_input_struct
{
	float3	position			: POSITION;
	uint4	bones_indices		: BLENDINDICES;
	float3	bones_weights		: BLENDWEIGHT;
	float4	normal				: NORMAL;
	float4	tangent				: TANGENT;
	float4	binormal			: BINORMAL;
	float2	tc					: TEXCOORD0;
};

struct vertex_output_struct
{
	float3	tbn_x				: TEXCOORD0;
	float3	tbn_y				: TEXCOORD1;
	float3	tbn_z				: TEXCOORD2;
	float4  homogeneous_position: SV_Position;
	float3	view_position		: TEXCOORD3;
	float3	prev_position		: TEXCOORD4;
	float3	position			: TEXCOORD5;
	float2	tc					: TEXCOORD6;
	float2	bone_weights		: TEXCOORD7;
};

#if SKELETON_MESH_POSITION_ONLY
// the depth passes (shadow maps, the LPV's geometry): the skinned position only
void fill_output_vertex(in vertex_input_struct input, out vertex_output_struct output)
{
	output.tbn_x				= 0;
	output.tbn_y				= 0;
	output.tbn_z				= 0;

	float4x4 m0				= bones_matrices[ input.bones_indices[0] ];
	float4x4 m1				= bones_matrices[ input.bones_indices[1] ];
	float4x4 m2				= bones_matrices[ input.bones_indices[2] ];
	float4x4 m3				= bones_matrices[ input.bones_indices[3] ];
	float last_weight		= 1.f - input.bones_weights[0] - input.bones_weights[1] - input.bones_weights[2];

	float3 skinned_position		= mul( m0, float4(input.position, 1.f) ).xyz * input.bones_weights[0] +
							  mul( m1, float4(input.position, 1.f) ).xyz * input.bones_weights[1] +
							  mul( m2, float4(input.position, 1.f) ).xyz * input.bones_weights[2] +
							  mul( m3, float4(input.position, 1.f) ).xyz * last_weight;

	float3 position				= mul(m_W, float4(skinned_position, 1.f));
	float3 view_position		= mul(m_V, float4(position, 1.f));

	output.prev_position		= skinned_position;
	output.position				= position;
	output.homogeneous_position	= mul(m_P, float4(view_position, 1.f));
	output.view_position		= view_position;

	output.tc 					= input.tc;
	output.bone_weights			= 0;
}
#else // #if SKELETON_MESH_POSITION_ONLY
void fill_output_vertex(in vertex_input_struct input, out vertex_output_struct output)
{
	float3 normal				= unpack_normal( unpack_D3DCOLOR( input.normal.xyz));
	float3 tangent				= unpack_normal( unpack_D3DCOLOR( input.tangent.xyz));
	float3 binormal				= unpack_normal( unpack_D3DCOLOR( input.binormal.xyz));

	float4x4 m0				= bones_matrices[ input.bones_indices[0] ];
	float4x4 m1				= bones_matrices[ input.bones_indices[1] ];
	float4x4 m2				= bones_matrices[ input.bones_indices[2] ];
	float4x4 m3				= bones_matrices[ input.bones_indices[3] ];
	float last_weight		= 1.f - input.bones_weights[0] - input.bones_weights[1] - input.bones_weights[2];

	normal						= normalize( mul( (float3x3)m0, normal ) * input.bones_weights[0] +
							  mul( (float3x3)m1, normal ) * input.bones_weights[1] +
							  mul( (float3x3)m2, normal ) * input.bones_weights[2] +
							  mul( (float3x3)m3, normal ) * last_weight );
#if CONFIG_LOD_INDEX==0
	tangent						= normalize( mul( (float3x3)m0, tangent ) * input.bones_weights[0] +
							  mul( (float3x3)m1, tangent ) * input.bones_weights[1] +
							  mul( (float3x3)m2, tangent ) * input.bones_weights[2] +
							  mul( (float3x3)m3, tangent ) * last_weight );
	binormal					= normalize( mul( (float3x3)m0, binormal ) * input.bones_weights[0] +
							  mul( (float3x3)m1, binormal ) * input.bones_weights[1] +
							  mul( (float3x3)m2, binormal ) * input.bones_weights[2] +
							  mul( (float3x3)m3, binormal ) * last_weight );
#endif // #if CONFIG_LOD_INDEX==0

	vsf_tangent_space_transform	(normal, tangent, binormal, output.tbn_x, output.tbn_y, output.tbn_z);

	float3 skinned_position		= mul( m0, float4(input.position, 1.f) ).xyz * input.bones_weights[0] +
							  mul( m1, float4(input.position, 1.f) ).xyz * input.bones_weights[1] +
							  mul( m2, float4(input.position, 1.f) ).xyz * input.bones_weights[2] +
							  mul( m3, float4(input.position, 1.f) ).xyz * last_weight;

	float3 position				= mul(m_W, float4(skinned_position, 1.f));
	float3 view_position		= mul(m_V, float4(position, 1.f));

	output.position				= position;
	output.homogeneous_position	= mul(m_P, float4(view_position, 1.f));
	output.view_position		= view_position;

#if CONFIG_LOD_INDEX==0
	output.prev_position		= mul( prev_bones_matrices[ input.bones_indices[0] ], float4(input.position, 1.f) ).xyz * input.bones_weights[0] +
							  mul( prev_bones_matrices[ input.bones_indices[1] ], float4(input.position, 1.f) ).xyz * input.bones_weights[1] +
							  mul( prev_bones_matrices[ input.bones_indices[2] ], float4(input.position, 1.f) ).xyz * input.bones_weights[2] +
							  mul( prev_bones_matrices[ input.bones_indices[3] ], float4(input.position, 1.f) ).xyz * last_weight;
#else // #if CONFIG_LOD_INDEX==0
	output.prev_position		= skinned_position;
#endif // #if CONFIG_LOD_INDEX==0

	output.bone_weights.x		= bone_weights_x[ input.bones_indices[0] ] * input.bones_weights[0] +
							  bone_weights_x[ input.bones_indices[1] ] * input.bones_weights[1] +
							  bone_weights_x[ input.bones_indices[2] ] * input.bones_weights[2] +
							  bone_weights_x[ input.bones_indices[3] ] * last_weight;
	output.bone_weights.y		= bone_weights_y[ input.bones_indices[0] ] * input.bones_weights[0] +
							  bone_weights_y[ input.bones_indices[1] ] * input.bones_weights[1] +
							  bone_weights_y[ input.bones_indices[2] ] * input.bones_weights[2] +
							  bone_weights_y[ input.bones_indices[3] ] * last_weight;
	output.tc 					= input.tc;
}
#endif // #if SKELETON_MESH_POSITION_ONLY

material_parameters get_material_parameters(inout vertex_output_struct input)
{
	material_parameters 				parameters;
	clear_material_parameters			(parameters);
	parameters.world_position			= input.position;
	parameters.world_view_position 		= float4(input.view_position, 1.0f);
	parameters.tc 						= input.tc;
	parameters.detail_tc 				= input.tc;
	parameters.normal 					= float3( input.tbn_x.z, input.tbn_y.z, input.tbn_z.z );
	parameters.tangent_to_viewspace 	= float3x3( input.tbn_x, input.tbn_y, input.tbn_z);
	return parameters;
}

#endif // #ifndef SHADERS_SM_4_0_SKELETON_4_BONES_MESH_VERTEX_INPUT_H_INCLUDED
