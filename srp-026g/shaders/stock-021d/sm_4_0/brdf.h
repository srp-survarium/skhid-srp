////////////////////////////////////////////////////////////////////////////
//	Created		: 13.05.2011
//	Author		: Dmitriy Iassenev
//	Copyright (C) GSC Game World - 2011
////////////////////////////////////////////////////////////////////////////
// 0.21d: the GGX distribution of 0.26g (alpha = roughness^6/2 + roughness/10) with Schlick's fresnel on
// v.h for both terms, the geometry of the view only, its k Beckmann's (the roughness as a Blinn-Phong
// power 255 (1 - roughness) + 2), the specular 1.2 times over 4 v.h; its 1/pi and 2/pi are 3.1415926f's
// (one ulp off pi's, which forward_probe_lighting.ps multiplies by).

#ifndef SHADERS_SM_4_0_BRDF_H_INCLUDED
#define SHADERS_SM_4_0_BRDF_H_INCLUDED

#include "light_accumulator.h"
#include "common_functions.h"
#include "debug.h"

static const float	pi		= 3.14159265f;

uniform int	lighting_model;

float pow5		( float x )
{
	float x2	= x*x;
	return		x*( x2*x2 );
}

light_factors brdf	( float3 light_direction, float3 view_direction, float3 normal, float f0, float roughness )
{
	float m					= pow( 2.0f/( ( 1.0f - roughness )*255.0f + 2.0f ) - 0.00778f, 0.48f );
	float3 halfway			= normalize( light_direction + view_direction );
	float v_dot_h			= dot( view_direction, halfway );
	float fresnel			= f0 + ( 1.0f - f0 )*pow5( 1.0f - v_dot_h );
	float n_dot_v			= saturate( dot( normal, view_direction ) );
	float n_dot_l			= max( dot( light_direction, normal ), 0.0f );

	light_factors			result;
	result.diffuse			= saturate( n_dot_l*( 1.0f - fresnel ) );

	float n_dot_h			= dot( normal, halfway );
	float n_dot_h2			= n_dot_h*n_dot_h;
	float m2				= m*m;
	float r2				= roughness*roughness;
	float alpha				= r2*( r2*r2 )*0.5f + roughness*0.1f;
	float d					= alpha/( n_dot_h2*( alpha*alpha + ( 1.0f - n_dot_h2 )/n_dot_h2 ) );
	float distribution		= d*d/3.1415926f;
	float k					= sqrt( m2*( 2.0f/3.1415926f ) );
	float g_v				= n_dot_v/( n_dot_v*( 1.0f - k ) + k );
	result.specular			= saturate( ( ( n_dot_l*fresnel )*g_v )*distribution*1.2f/( 4.0f*v_dot_h ) );
	return					result;
}

#endif // #ifndef SHADERS_SM_4_0_BRDF_H_INCLUDED
