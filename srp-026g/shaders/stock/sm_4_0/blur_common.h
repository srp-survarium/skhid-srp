#ifndef BLUR_COMMON_H_INCLUDED
#define BLUR_COMMON_H_INCLUDED

#include "gbuffer.h"

uniform float3	s_eye_ray_corner;

// The surface under a pixel: its normal from the derivatives of its view position, its tangent across
// the view (the normal crossed with the ray to the eye), and how far a blur along it reaches: 100 times
// the square of its facing the eye and the square of its surface parameters' y.
void blur_surface( float2 tc, out float3 normal, out float3 tangent, out float reach )
{
	float3	eye_ray;
	eye_ray.xy		= ( 1 - tc*2 )*s_eye_ray_corner.xy;
	float	depth	= gbuffer_read_frame_depth( tc );
	eye_ray.xy		/= s_eye_ray_corner.z;
	eye_ray.z		= 1;
	float3	position	= eye_ray*depth;

	normal			= normalize( cross( ddx( position ), ddy( position ) ) );
	float3	view	= normalize( position );
	tangent			= cross( normal, -view );
	float	facing	= saturate( dot( normal, -view ) );
	reach			= facing*facing*100.f;
	float	parameter	= t_parameters.SampleLevel( s_accumulator, tc, 0 ).y;
	reach			*= parameter*parameter;
}

#endif // #ifndef BLUR_COMMON_H_INCLUDED
