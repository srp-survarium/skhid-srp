////////////////////////////////////////////////////////////////////////////
//	Created		: 17.12.2012
//	Author		: Dmitriy Iassenev
//	Copyright (C) Vostok Games - 2012
////////////////////////////////////////////////////////////////////////////
// 0.26g: the deferred lights' view of the g-buffer (linear depth, the octahedral-like normal of
// t_normal.xy, fresnel and roughness in t_parameters.xy) and their accumulator, linear and unpacked.

#ifndef SHADERS_SM_4_0_LIGHT_PS_HELPER_H_INCLUDED
#define SHADERS_SM_4_0_LIGHT_PS_HELPER_H_INCLUDED

#include "common_functions.h"
#include "light_accumulator.h"
#include "gbuffer.h"
#include "gamma_correction.h"
#include "colored_light.h"

uniform float	light_diffuse_influence_factor;
uniform float	light_specular_influence_factor;

struct light_surface
{
	float3	position;
	float3	normal;
	float	fresnel;
	float	roughness;
};

float3 get_view_space_position			( float2 tc, float3 eye_ray_corner )
{
	float2 eye_ray_xy	= eye_ray_corner.xy*( 1.0f - tc*2.0f );
	float depth			= t_position.SampleLevel( s_position, tc, 0 ).x;
	float3				eye_ray;
	eye_ray.xy			= eye_ray_xy/eye_ray_corner.z;
	eye_ray.z			= 1.0f;
	return				eye_ray*depth;
}

float3 get_view_space_normal			( float2 tc )
{
	float2 encoded		= t_normal.SampleLevel( s_normal, tc, 0 ).xy*4.0f - 2.0f;
	float f				= dot( encoded, encoded );
	float3				normal;
	normal.xy			= encoded*sqrt( abs( 1.0f - f*0.25f ) );
	normal.z			= -( 1.0f - f*0.5f );
	return				clamp( normalize( normal ), -1.0f, 1.0f );
}

light_surface get_light_surface			( float2 tc, float3 eye_ray_corner )
{
	light_surface		result;
	result.position		= get_view_space_position( tc, eye_ray_corner );
	result.normal		= get_view_space_normal( tc );
	float4 parameters	= t_parameters.SampleLevel( s_accumulator, tc, 0 );
	result.fresnel		= parameters.x;
	result.roughness	= parameters.y;
	return				result;
}

light_accumulator get_light_accumulator	( float3 light_color, light_factors light_factors )
{
	float3 light		= light_color*light_intensity;
	light_accumulator	result;
	result.diffuse		= float4( light*max( light_factors.diffuse, 0.0f ), 0.0f );
	result.specular		= float4( light*max( light_factors.specular, 0.0f ), 0.0f );
	return				result;
}

#endif // #ifndef SHADERS_SM_4_0_LIGHT_PS_HELPER_H_INCLUDED
