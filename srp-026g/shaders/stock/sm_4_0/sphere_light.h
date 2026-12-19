////////////////////////////////////////////////////////////////////////////
//	Created		: 20.04.2011
//	Author		: Dmitriy Iassenev
//	Copyright (C) GSC Game World - 2011
////////////////////////////////////////////////////////////////////////////
// 0.26g: no sphere light reads it; 0.26g declares no light_sphere_radius (forward_lighting.ps's and
// offscreen_particle_lighting.ps's $Globals), so the radius is an argument.

#ifndef SHADERS_SM_4_0_SPHERE_LIGHT_H_INCLUDED
#define SHADERS_SM_4_0_SPHERE_LIGHT_H_INCLUDED

#include "point_light.h"
#include "light_functions.h"

float3 nearest_point_on_sphere				( inout float3 surface_position, float light_sphere_radius )
{
	float3 light_to_surface					= surface_position - light_position;
	float light_to_surface_length			= length( light_to_surface );
	float3 to_surface_offset				= light_to_surface*(light_sphere_radius/light_to_surface_length);
	surface_position						= light_position + light_to_surface*(max( light_to_surface_length, light_sphere_radius + 0.001f )/light_to_surface_length);
	return									light_position + to_surface_offset;
}

#endif // #ifndef SHADERS_SM_4_0_SPHERE_LIGHT_H_INCLUDED
