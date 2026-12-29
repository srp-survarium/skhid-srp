////////////////////////////////////////////////////////////////////////////
//	Created		: 16.12.2010
//	Author		: Dmitriy Iassenev
//	Copyright (C) GSC Game World - 2010
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_POINT_LIGHT_H_INCLUDED
#define SHADERS_SM_4_0_POINT_LIGHT_H_INCLUDED

#include "common.h"
#include "brdf.h"
#include "gbuffer.h"
#include "light.h"
#include "positional_light.h"
#include "colored_light.h"
#include "spot_shadow.h"

float is_shadower;

light_factors point_light_impl	(
		float3 surface_position,
		float3 surface_normal,
		float3 light_position,
		float light_range,
		float fresnel,
		float roughness
	)
{
	float3 to_light				= light_position - surface_position;
	float square_distance		= dot( to_light, to_light );
	float3 light_direction		= to_light/sqrt( square_distance );
	float3 view_direction		= -surface_position/max( length( surface_position ), 0.00001f );

	// radial attenuation
	float attenuation			= pow( max( 1.0f - min( square_distance/( light_range*light_range ), 1.0f ), 0.001f ), light_attenuation_power );

	light_factors result		= brdf( light_direction, view_direction, surface_normal, fresnel, roughness );
	result.diffuse				= result.diffuse*attenuation;
	result.specular				= result.specular*attenuation;
	return						result;
}

// the receiver moved towards the light and off its surface before the shadow lookup
float3 local_light_shadow_offset	( float3 surface_normal, float3 to_light )
{
	return	normalize( surface_normal*0.75f + normalize( to_light ) )*24.0f/shadow_map_size;
}

#endif // #ifndef SHADERS_SM_4_0_POINT_LIGHT_H_INCLUDED
