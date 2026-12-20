#ifndef FOG_COMMON_H_INCLUDED
#define FOG_COMMON_H_INCLUDED

// 0.21d's fog over a view vector (from the eye): the scattering colour atmosphere_parameters0.xyz (no
// table), a linear distance fog from atmosphere_parameters2.w over atmosphere_parameters3.x with the
// height falloff atmosphere_parameters3.y, lit toward to_sun; its colour divided by its alpha, which is
// clamped.
float4 calculate_fog( float3 view, float3 to_sun )
{
	float3	direction		= normalize( view);
	float	sun				= pow( max( dot( direction, to_sun), 0.f), atmosphere_parameters1.w);
	float	distance		= length( view);
	float	scattering		= pow( 1.f - min( exp( -( distance - atmosphere_parameters1.x)/atmosphere_parameters1.y), 1.f), 1.5f);
	float3	scattered		= atmosphere_parameters0.xyz*( atmosphere_parameters0.w*scattering);
	float	inv_range		= 1.f/atmosphere_parameters3.x;
	float	eye_density		= exp( -atmosphere_parameters3.y*eye_position.y);
	float	fog				= max( distance*inv_range - atmosphere_parameters2.w*inv_range, 0.f)*eye_density;
	bool	use_height		= abs( direction.y) > 0.00001f;
	float	height			= direction.y*atmosphere_parameters3.y;
	float	height_fog		= ( 1.f - exp( -height))/height;
	fog						= saturate( use_height ? fog*height_fog : fog);
	float3	color			= lerp( atmosphere_parameters2.xyz, sun_color*atmosphere_parameters1.z, sun)*fog;
	color					= ( scattered + color)*0.2f;
	float	alpha			= fog + atmosphere_parameters0.w*scattering;
	return	float4( color/max( alpha, 0.001f), saturate( alpha));
}

#endif // #ifndef FOG_COMMON_H_INCLUDED
