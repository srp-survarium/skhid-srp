////////////////////////////////////////////////////////////////////////////
//	Created		: 13.05.2011
//	Author		: Dmitriy Iassenev
//	Copyright (C) GSC Game World - 2011
////////////////////////////////////////////////////////////////////////////
// 0.26g: GGX in place of 0.10b's Beckmann (renderer-026g.md 14): Schlick fresnel on v.h for the
// specular and on n.l for the diffuse, the Schlick-Smith geometry with k = roughness/2, alpha =
// roughness^6/2 + roughness/10, the distribution clamped to 1000.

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
	float3 halfway			= normalize( light_direction + view_direction );
	float v_dot_h			= dot( view_direction, halfway );
	float n_dot_v			= saturate( dot( normal, view_direction ) );
	float n_dot_l			= saturate( dot( light_direction, normal ) );
	float n_dot_h			= dot( normal, halfway );

	float fresnel_h			= f0 + ( 1.0f - f0 )*pow5( 1.0f - v_dot_h );
	float fresnel_l			= f0 + ( 1.0f - f0 )*pow5( 1.0f - n_dot_l );
	float visibility		= min( 1.0f/( max( n_dot_v*n_dot_l, 0.000001f )*4.0f ), 1.0f );
	float r2				= roughness*roughness;
	float alpha				= r2*( r2*r2 )*0.5f + roughness*0.1f;
	float alpha2			= alpha*alpha;
	float d					= ( n_dot_h*alpha2 - n_dot_h )*n_dot_h + 1.0f;
	float distribution		= alpha2/( pi*d*d );
	float k					= roughness*0.5f;
	float g_v				= n_dot_v/( n_dot_v*( 1.0f - k ) + k );
	float g_l				= n_dot_l/( n_dot_l*( 1.0f - k ) + k );
	float geometry			= saturate( ( g_v*g_l )*visibility );

	light_factors			result;
	result.diffuse			= saturate( n_dot_l*( 1.0f - fresnel_l ) );
	result.specular			= ( ( fresnel_h*min( distribution, 1000.0f ) )*geometry )*n_dot_l;
	return					result;
}

#endif // #ifndef SHADERS_SM_4_0_BRDF_H_INCLUDED
