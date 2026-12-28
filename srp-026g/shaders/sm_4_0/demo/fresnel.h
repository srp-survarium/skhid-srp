// Separable near-field propagation. Complex arithmetic in two lanes, for two wavelengths.
// K(x,y) = exp(i*pi*(x^2 + y^2)/(lambda*z)). Filter the amplitude. Squaring between
// passes would lose destructive interference. A constant wave should pass unchanged.
#include "optics.h"

Texture2D<float4> t_wave : register(t2);

float4 product( float4 a, float4 b )
{
	return a.xxzz*b + a.yyww*b.yxwz*float4( -1, 1, -1, 1 );
}

float4 propagate( int2 at, int2 axis )
{
	int2 last	= (int2)demo_own().xy - 1;
	float4 sum	= t_wave.Load( int3( at, 0 ) );
	float4 dc	= float4( 1, 0, 1, 0 );
	// lambda*z in texels squared: 95.04 and 72. At the outer tap both are below Nyquist.
	// The last eight samples taper so that truncating the aperture leaves no hard edge.
	[unroll] for ( int k = 1; k <= 24; k++ )
	{
		float4 pair	= t_wave.Load( int3( clamp( at + axis*k, 0, last ), 0 ) )
					+ t_wave.Load( int3( clamp( at - axis*k, 0, last ), 0 ) );
		float2 a	= ( 3.14159265359*k*k )/float2( 95.04, 72 );
		float4 tap	= float4( cos( a.x ), sin( a.x ), cos( a.y ), sin( a.y ) )*( 1 - smoothstep( 16, 25, k ) );
		sum			+= product( tap, pair );
		dc			+= 2*tap;
	}
	return product( sum, dc*float4( 1, -1, 1, -1 ) )/float2( dot( dc.xy, dc.xy ), dot( dc.zw, dc.zw ) ).xxyy;
}
