////////////////////////////////////////////////////////////////////////////
//	Created		: 20.12.2010
//	Author		: Dmitriy Iassenev
//	Copyright (C) GSC Game World - 2010
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_PARALLEL_LIGHT_H_INCLUDED
#define SHADERS_SM_4_0_PARALLEL_LIGHT_H_INCLUDED

#include "gbuffer.h"			// for g_data
#include "common_functions.h"	// for eye_position constant
#include "light.h"				// for pixel shader input data
#include "directional_light.h"	// for light_direction
#include "colored_light.h"		// for light_color
#include "brdf.h"				// for brdf function

light_factors parallel_light_impl	( float3 surface_position, float3 surface_normal, float3 light_direction, float fresnel, float roughness )
{
	float3 view_direction		= -surface_position/max( length( surface_position ), 0.00001f );
	return						brdf( -light_direction, view_direction, surface_normal, fresnel, roughness );
}

#endif // #ifndef SHADERS_SM_4_0_PARALLEL_LIGHT_H_INCLUDED
