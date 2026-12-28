// The interval in metres where a view can meet the zone before the first opaque surface.
// Only the view direction and the game's depth are needed. Never sample outside the depth texture.
#ifndef SRP_DEMO_OPTICS_H
#define SRP_DEMO_OPTICS_H
#include "picture.h"

float2 through_ball( float3 toward, float3 direction, float radius, float limit )
{
	float middle	= dot( toward, direction );
	float3 offset	= toward - middle*direction;
	float chord		= sqrt( max( 0, radius*radius - dot( offset, offset ) ) );
	return			float2( max( 0, middle - chord ), min( limit, middle + chord ) );
}

// Distance through the visible part of the zone in radii. Zero also on hands, however close the zone.
float in_glass( float2 uv, float depth )
{
	float3 ray		= demo_ray( uv );
	float stretch	= length( ray );
	float2 cuts		= through_ball( demo_centre() - demo_eye(), ray/stretch, demo_radius(), depth*stretch );
	return			depth > demo_hands() ? max( 0, cuts.y - cuts.x )/demo_radius() : 0;
}

// A control with headroom above the default, with a bound even at strength 10.
float presence()
{
	return 1 - exp( -1.65*demo_strength() );
}
#endif
