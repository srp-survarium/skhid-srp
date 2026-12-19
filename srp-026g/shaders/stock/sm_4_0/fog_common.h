#ifndef FOG_COMMON_H_INCLUDED
#define FOG_COMMON_H_INCLUDED

#include "common.h"
#include "gbuffer.h"

// The fog over a view vector (from the eye): a height fog (atmosphere_parameters3: start, range,
// height falloff, base height; atmosphere_parameters2: colour, density) lit toward to_sun (the sun,
// or a light; atmosphere_parameters1.z, .w), and the scattering table's colour over distance
// (atmosphere_parameters1.x, .y; atmosphere_parameters0.w). Its colour divided by its alpha, which
// is clamped.
float4 calculate_fog( float3 view, float3 to_sun, Texture2D rayleigh_scattering )
{
	float	distance		= length( view);
	float3	direction		= normalize( view);
	float3	rayleigh		= rayleigh_scattering.SampleLevel( s_linear, min( distance/1300.f, 0.8f).xx, 0).xyz;
	float	sun				= pow( max( dot( direction, to_sun), 0.f), atmosphere_parameters1.w);
	float	scattering		= pow( abs( 1.f - exp( -max( distance - atmosphere_parameters1.x, 0.001f)/atmosphere_parameters1.y)), 1.5f);
	float3	scattered		= rayleigh*( atmosphere_parameters0.w*scattering);
	float	eye_density		= min( exp( ( eye_position.y - atmosphere_parameters3.w)*-atmosphere_parameters3.z), 1.f);
	float	fog				= ( 1.f - exp( -max( distance - atmosphere_parameters3.x, 0.001f)/atmosphere_parameters3.y))*atmosphere_parameters2.w;
	fog						= saturate( fog*eye_density);
	bool	use_height		= abs( direction.y) > 0.00001f;
	float	height_fog		= 1.f - exp( -view.y*atmosphere_parameters3.z);
	height_fog				= saturate( height_fog/( direction.y*atmosphere_parameters3.z));
	fog						= use_height ? fog*height_fog : fog;
	float3	color			= lerp( atmosphere_parameters2.xyz, sun_color*atmosphere_parameters1.z, sun)*fog;
	color					= scattered + color;
	float	alpha			= fog + atmosphere_parameters0.w*scattering;
	return	float4( color/max( alpha, 0.00001f), saturate( alpha));
}

#endif // #ifndef FOG_COMMON_H_INCLUDED
