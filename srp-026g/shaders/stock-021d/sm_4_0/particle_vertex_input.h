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
#include "fog_common.h"
// a family that lights the particles offscreen (offscreen_lighting_common.h, included before this) also
// gets each vertex's lighting or its view-space position and cascade
#ifdef OFFSCREEN_LIGHTING_COMMON_H_INCLUDED
#	define OFFSCREEN_PARTICLE_VERTEX	1
#endif // #ifdef OFFSCREEN_LIGHTING_COMMON_H_INCLUDED
#include "vsf_tangent_space_transform.h"

// 0.21d builds the billboard here (0.10b's), and every particle vertex gets the fog of its centre
float3   up_view_vector;
float3   right_view_vector;

float	 use_align_by_dir;
float3   view_location;

float	 use_fixed_axis;
float3   rotation_fixed_axis;

float	 locked_no_rotate_axis_index;

// the axis a particle aligned by its direction turns about (index 6 to 8: the mesh's own axes)
static const float3 locked_rotate_axis[9] =
{
	float3(1,0,0), float3(0,0,1), float3(0,1,0),
	float3(-1,0,0), float3(0,0,-1), float3(0,-1,0),
	float3(1,0,0), float3(0,1,0), float3(0,0,1),
};

// up, right
static const float3 locked_axis[9][2] =
{
	{float3(0,1,0), float3(0,0,-1)},
	{float3(0,0,1), float3(1,0,0)},
	{float3(0,1,0), float3(-1,0,0)},

	{float3(0,1,0), float3(0,0,1)},
	{float3(0,0,-1), float3(1,0,0)},
	{float3(0,1,0), float3(1,0,0)},

	{float3(0,1,0), float3(0,0,1)},
	{float3(0,0,-1), float3(1,0,0)},
	{float3(0,1,0), float3(1,0,0)},
};

struct vertex_input_struct
{
	float3	position			: POSITION;
	float4	color				: TEXCOORD0;
	float2	tc					: TEXCOORD1;
	float2	size				: TEXCOORD2;
	float	rotation			: TEXCOORD3;
	float3	prev_position		: TEXCOORD4;
#if CONFIG_USE_SUBUV
	float2	size_tc				: TEXCOORD5;
	float4	blend_tc			: TEXCOORD6;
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
	float4	fog					: TEXCOORD5;
#if OFFSCREEN_PARTICLE_VERTEX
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
	float3 position 			= input.position;
	float3 view_direction  	 	= normalize(view_location - position);

	float3 up_result;
	float3 right_result;
	if (use_align_by_dir > 0.0f)
	{
		float3 particle_direction	= normalize(position - input.prev_position);
		if (locked_no_rotate_axis_index >= 9.0f)
		{
			right_result		= normalize(cross(view_direction, particle_direction));
			up_result			= particle_direction;
		}
		else if (locked_no_rotate_axis_index >= 6.0f)
		{
			int index			= floor(locked_no_rotate_axis_index);
			float3 axis			= mul((float3x3)m_W, locked_rotate_axis[index]);
			right_result		= normalize(cross(axis, particle_direction));
			up_result			= particle_direction;
		}
		else
		{
			int index			= floor(locked_no_rotate_axis_index);
			float3 axis			= mul((float3x3)m_W, locked_rotate_axis[index]);
			float3 up_axis		= mul((float3x3)m_W, locked_axis[index][0]);
			float3 right_axis	= mul((float3x3)m_W, locked_axis[index][1]);
			float3 right		= normalize(cross(axis, particle_direction));
			float3 up			= normalize(cross(right, particle_direction));
			float3x3 basis		= float3x3(up, right, particle_direction);
			right_result		= normalize(mul(right_axis, basis));
			up_result			= normalize(mul(up_axis, basis));
		}
	}
	else
	{
		float sine_rotation, cosine_rotation;
		sincos(input.rotation, sine_rotation, cosine_rotation);
		if (locked_no_rotate_axis_index >= 0.0f)
		{
			int index			= floor(locked_no_rotate_axis_index);
			float3 right		= locked_axis[index][1];
			float3 up			= locked_axis[index][0];
			float3 right_rotated	= cosine_rotation * right - sine_rotation * up;
			float3 up_rotated		= sine_rotation * right + cosine_rotation * up;
			right_result		= mul((float3x3)m_W, right_rotated);
			up_result			= mul((float3x3)m_W, up_rotated);
		}
		else
		{
			float3 to_eye		= normalize(eye_position - position);
			float3 right		= normalize(cross(-to_eye, up_view_vector));
			float3 up			= normalize(cross(-to_eye, right));
			right_result		= cosine_rotation * right - sine_rotation * up;
			up_result			= sine_rotation * right + cosine_rotation * up;
			if (use_fixed_axis > 0.0f)
			{
				float3 axis			= mul((float3x3)m_W, rotation_fixed_axis);
				float3 fixed_right	= normalize(cross(view_direction, axis));
				right_result		= cosine_rotation * fixed_right - sine_rotation * axis;
				up_result			= sine_rotation * fixed_right + cosine_rotation * axis;
			}
		}
	}

#if CONFIG_USE_SUBUV
	position    				+= (-input.size_tc.y + 0.5) * input.size.y * up_result     +
							    (input.size_tc.x - 0.5) * input.size.x * right_result;
	output.tc1		  			= input.blend_tc;
#else
	position    				+= (-input.tc.y + 0.5) * input.size.y * up_result     +
							    (input.tc.x - 0.5) * input.size.x * right_result;
#endif // #if CONFIG_USE_SUBUV

	output.tangent				= normalize(right_result);
	output.binormal				= -normalize(up_result);
	output.normal				= cross(up_result, right_result);
	output.homogeneous_position = mul(m_VP, float4(position, 1.0f));
	output.fog					= calculate_fog(input.position - eye_position, to_sun_direction);
#if OFFSCREEN_PARTICLE_VERTEX
	// the lighting is the particle's centre's
	float3 view_position		= mul( m_V, float4( input.position, 1.0f ) );
#	if GLOBAL_PARTICLE_QUALITY == 0
	output.lighting				= float4( offscreen_vertex_lighting( view_position, output.normal ), 1.0f );
#	else // #if GLOBAL_PARTICLE_QUALITY == 0
	output.view_position_and_cascade	= float4( view_position, offscreen_cascade( view_position ) );
#	endif // #if GLOBAL_PARTICLE_QUALITY == 0
#endif // #if OFFSCREEN_PARTICLE_VERTEX
	output.color	  			= input.color;
	output.tc		  			= input.tc;
	output.size					= input.size;
	output.position				= position;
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
