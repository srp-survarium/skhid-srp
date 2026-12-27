// What a demo's program over the finished picture reads (demo_zone.rs `Painting::draw`): the picture as the screen
// shows it (display values, not light), without the screen displays, the view depth in metres, and the zone.
#include "zone.h"

Texture2D<float4> t_picture : register(t0);
Texture2D<float> t_depth : register(t1);
// From t2 on the demo's own layers. No sampler is bound, which is a linear one that clamps.
SamplerState s_linear : register(s0);

float2 picture_size()
{
	float2 size;
	t_picture.GetDimensions( size.x, size.y );
	return		size;
}

// The view depth at a place of the picture: at some render scales it has another size.
float depth_at( float2 uv )
{
	float2 size;
	t_depth.GetDimensions( size.x, size.y );
	return		t_depth.Load( int3( min( uv*size, size - 1 ), 0 ) );
}
