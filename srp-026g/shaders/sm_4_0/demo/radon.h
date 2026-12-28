// A parallel-beam scanner. One row per angle, a detector covers the whole screen diagonal.
// demo_own(): first row to expose, number to expose, position of the moving head in rows.
#include "optics.h"

static const int BINS	= 512;
static const int ANGLES	= 64;
static const float PI	= 3.14159265359;

void expose( int angle )
{
	int from = ( angle - (int)demo_own().x ) & ( ANGLES - 1 );
	clip( demo_own().y - from - 0.5 );
}

float2 detector( int j )
{
	float a = ( j + 0.25 )*( PI/ANGLES );
	return float2( cos( a ), sin( a ) );
}

float2 extent()
{
	float2 size = picture_size();
	return BINS*size/length( size );
}

float scan_weight( float2 uv )
{
	return smoothstep( 0, 0.65, in_glass( uv, depth_at( uv ) ) );
}

// RMS residuals in units of measured image area. Give the first moment a
// longer lever arm. The lower threshold absorbs grain and quadrature noise.
float inconsistency( float2 error )
{
	return smoothstep( 0.00034, 0.00185, length( error*float2( 1, 2.5 ) ) );
}
