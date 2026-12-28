////////////////////////////////////////////////////////////////////////////
//	Created		: 17.12.2010
//	Author		: Dmitriy Iassenev
//	Copyright (C) GSC Game World - 2010
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_SPOT_LIGHT_H_INCLUDED
#define SHADERS_SM_4_0_SPOT_LIGHT_H_INCLUDED

#include "debug.h"
#include "point_light.h"
#include "directional_light.h"
#include "spot_shadow.h"

// cos(penumbra_angle/2)
uniform float	light_spot_penumbra_half_angle_cosine;
// cos(umbra_angle/2)
uniform float	light_spot_umbra_half_angle_cosine;
// 1/( cos(umbra_angle/2) - cos(penumbra_angle/2) )
uniform float	light_spot_inversed_umbra_half_angle_cosine_minus_penumbra_half_angle_cosine;
uniform float	light_spot_falloff;

float spot_scale_factor		( float3 surface_position, float3 light_position, float3 light_direction )
{
	float current_angle_cosine	= dot( normalize( surface_position - light_position ), light_direction );
	return
		current_angle_cosine >= light_spot_umbra_half_angle_cosine ?
			1.f :
			pow(
					max( current_angle_cosine - light_spot_penumbra_half_angle_cosine, 0.f )
					*
					ABS_TO_REMOVE_WARNING( light_spot_inversed_umbra_half_angle_cosine_minus_penumbra_half_angle_cosine ),
				light_spot_falloff
			);
}

light_factors spot_light_impl	(
		float3 surface_position,
		float3 surface_normal,
		float3 light_position,
		float3 light_direction,
		float light_range,
		float fresnel,
		float roughness
	)
{
	light_factors result		= point_light_impl( surface_position, surface_normal, light_position, light_range, fresnel, roughness );
	float spot					= spot_scale_factor( surface_position, light_position, light_direction );
	result.diffuse				= result.diffuse*spot;
	result.specular				= result.specular*spot;
	return						result;
}

#endif // #ifndef SHADERS_SM_4_0_SPOT_LIGHT_H_INCLUDED
