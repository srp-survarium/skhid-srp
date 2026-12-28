// The zone of the anomaly demos (exe patch 900, docs/notes/anomaly-demos.md), for any pixel program: a demo's
// own over the finished picture, or one of the engine's. While no demo is on nothing is bound at the slot and
// every value is 0: an amount of 0 everywhere.
#ifndef SRP_DEMO_ZONE_H
#define SRP_DEMO_ZONE_H

// The rows are demo_zone.rs's `rows`.
Buffer<float4> srp_demo_zone : register(t127);

// The part of the radius over which the zone comes in from its edge (demo_zone.rs FADE).
static const float DEMO_FADE = 0.25;

float3 demo_centre()	{ return srp_demo_zone.Load( 0 ).xyz; }
float demo_radius()		{ return srp_demo_zone.Load( 0 ).w; }
// As typed: 1 when nothing was.
float demo_strength()	{ return srp_demo_zone.Load( 1 ).x; }
// demo_amount() where the eye is.
float demo_eye_amount()	{ return srp_demo_zone.Load( 1 ).y; }
// Seconds since the demo began, and since the frame before.
float demo_time()		{ return srp_demo_zone.Load( 1 ).z; }
float demo_step()		{ return srp_demo_zone.Load( 1 ).w; }
float3 demo_eye()		{ return srp_demo_zone.Load( 2 ).xyz; }
// Up to this view depth a pixel is the first person's (its hands and what they hold), from the other on it is sky.
float demo_hands()		{ return srp_demo_zone.Load( 2 ).w; }
float demo_sky()		{ return srp_demo_zone.Load( 3 ).w; }
// Frames since the demo began.
float demo_frame()		{ return srp_demo_zone.Load( 4 ).w; }
// The rows from here on are the chosen demo's own (demo_zone.rs `Art::own`), 0 where it has none. Four numbers first.
float4 demo_own()		{ return srp_demo_zone.Load( 9 ); }

// `srp_demo late`: somebody seen late, by their place in the match: where their feet really are, and their height, 0
// for nobody.
static const uint DEMO_PEOPLE = 20;
float4 demo_person( uint place )	{ return srp_demo_zone.Load( 10 + place ); }

// `srp_demo field`, all 0 while no field is on the card: its source (xyz the middle, w the radius), the box that shuts
// its door, how far that is shut (0 to 1), and where its volumes' first cell begins (xyz, w the cells' side).
float4 demo_field_source()	{ return srp_demo_zone.Load( 10 ); }
float3 demo_field_door_low()	{ return srp_demo_zone.Load( 11 ).xyz; }
float3 demo_field_door_high()	{ return srp_demo_zone.Load( 12 ).xyz; }
float demo_field_shut()		{ return srp_demo_zone.Load( 11 ).w; }
float4 demo_field_place()	{ return srp_demo_zone.Load( 13 ); }

// How much of the zone there is at a place in the world: 0 at its edge and outside, the strength in its middle.
float demo_amount( float3 world )
{
	float4 ball	= srp_demo_zone.Load( 0 );
	float inside	= saturate( ( ball.w - distance( world, ball.xyz ) )/max( ball.w*DEMO_FADE, 0.001 ) );
	return		demo_strength()*inside*inside*( 3 - 2*inside );
}

// The way the eye looks through a place of the picture (0 to 1, y down), as long as a view depth of 1 m.
float3 demo_ray( float2 uv )
{
	return		srp_demo_zone.Load( 3 ).xyz + uv.x*srp_demo_zone.Load( 4 ).xyz + uv.y*srp_demo_zone.Load( 5 ).xyz;
}

// How large a pixel is at a view depth of 1 m, in a picture so many pixels high.
float demo_pixel( float height )
{
	return		length( srp_demo_zone.Load( 5 ).xyz )/height;
}

// The place in the world of what is at `uv` at a view depth.
float3 demo_world( float2 uv, float depth )
{
	return		demo_eye() + depth*demo_ray( uv );
}

// Where the picture shows a place of the world: xy its uv, z its view depth (behind the eye: not over 0).
float3 demo_seen( float3 world )
{
	float4 at	= float4( world, 1 );
	float w		= dot( srp_demo_zone.Load( 8 ), at );
	float2 clip	= float2( dot( srp_demo_zone.Load( 6 ), at ), dot( srp_demo_zone.Load( 7 ), at ) )/w;
	return		float3( clip*float2( 0.5, -0.5 ) + 0.5, w );
}
#endif
