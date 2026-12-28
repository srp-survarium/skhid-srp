// What the programs of `srp_demo fog` share (demo_zone.rs `FogWork`, demo_zone/fog.rs): the box of cells and how the
// flow's numbers are packed. Heights are metres over the box's lowest corner.
#include "zone.h"

Texture2D<float> t_depth : register(t1);
SamplerState s_linear : register(s0);
SamplerState s_noise : register(s0);

// demo_zone/fog.rs FLOORS, DEPTHS, SPEEDS.
static const float FOG_FLOORS	= 8;
static const float FOG_DEPTHS	= 2;
static const float FOG_SPEEDS	= 4;
// The radiance of thick fog, in the scene's light, and its colours: where it is thin or dim, and where it is bright.
static const float FOG_BRIGHT	= 0.22;
static const float3 FOG_DIM		= float3( 0.07, 0.62, 0.52 );
static const float3 FOG_LIT		= float3( 0.52, 1.30, 0.62 );

float3 fog_corner()		{ return demo_own().xyz; }
float fog_cell()		{ return demo_own().w; }

float2 fog_size( Texture2D<float4> cells )
{
	float2 size;
	cells.GetDimensions( size.x, size.y );
	return		size;
}

float fog_depth_at( float2 position )
{
	return		t_depth.Load( int3( position, 0 ) );
}

// The picture's uv of a pixel of the frame.
float2 fog_uv( float2 position )
{
	float2 size;
	t_depth.GetDimensions( size.x, size.y );
	return		position/size;
}

// The noise repeats, and the sampler clamps: the four texels by hand.
float4 fog_noise( Texture2D<float4> noise, float2 at )
{
	float2 texel	= at*128 - 0.5;
	int2 low		= int2( floor( texel ) );
	float2 part		= texel - low;
	float4 upper	= lerp( noise.Load( int3( low & 127, 0 ) ), noise.Load( int3( ( low + int2( 1, 0 ) ) & 127, 0 ) ), part.x );
	float4 lower	= lerp( noise.Load( int3( ( low + int2( 0, 1 ) ) & 127, 0 ) ), noise.Load( int3( ( low + 1 ) & 127, 0 ) ), part.x );
	return			lerp( upper, lower, part.y );
}

// Noise carried along with the fog: two copies, each let go after a while, the other seen then.
float4 fog_carried( Texture2D<float4> noise, float2 place, float2 speed, float scale )
{
	const float period	= 2.6;
	float now		= demo_time()/period;
	float2 phases	= frac( float2( now, now + 0.5 ) );
	float2 drift	= demo_time()*float2( 0.05, 0.03 );
	float4 a		= fog_noise( noise, ( place - drift - speed*( phases.x - 0.5 )*period )/scale );
	float4 b		= fog_noise( noise, ( place - drift - speed*( phases.y - 0.5 )*period )/scale + 0.37 );
	return			lerp( a, b, abs( 2*phases.x - 1 ) );
}
