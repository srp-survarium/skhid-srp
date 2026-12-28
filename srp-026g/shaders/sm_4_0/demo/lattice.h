// Cartesian volume in a 2D layer: successive z-slices lie side by side. Positions are
// relative to the centre, in radii. The texels of lattice.rs are CELL apart.
#include "optics.h"

static const int SIDE	= 40;
static const float CELL = 2.0/SIDE;

int3 cell_at( int2 at )
{
	return int3( at.x%uint( SIDE ), at.y, at.x/uint( SIDE ) );
}

float3 position_of( int3 cell )
{
	return ( cell + 0.5 )*CELL - 1;
}

float4 volume_at( Texture2D<float4> grid, float3 p )
{
	float3 at	= clamp( ( p + 1 )/CELL - 0.5, 0, SIDE - 1 );
	float2 size	= float2( SIDE*SIDE, SIDE );
	float2 uv	= at.xy + 0.5;
	float2 low	= float2( SIDE*floor( at.z ), 0 );
	float2 high	= float2( SIDE*ceil( at.z ), 0 );
	return lerp( grid.SampleLevel( s_linear, ( uv + low )/size, 0 ), grid.SampleLevel( s_linear, ( uv + high )/size, 0 ), frac( at.z ) );
}
