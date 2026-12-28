// The stationary, zero-output lamp supplies a raster depth cube. Read a single texel as
// distance from its centre, not the view depth of a cube face. No face yet -> zero range.
#include "dark_lamp.h"

float probe_range( float3 delta )
{
	dark_face f		= dark_face_of( delta );
	if ( f.at.z < 0.000001 )
		return 0;
	float2 uv		= f.at.xy/f.at.z*float2( 0.5, -0.5 ) + 0.5;
	float z			= 0;
	// In SM4 texture array indices must be constants.
	[unroll] for ( uint i = 0; i < 6u; i++ )
	{
		[branch] if ( f.index == i )
		{
			float2 size;
			t_faces[i].GetDimensions( size.x, size.y );
			z = t_faces[i].Load( int3( clamp( uv*size, 0, max( size - 1, 0 ) ), 0 ) );
		}
	}
	return z > 0 ? min( demo_radius(), dark_depth( z )*length( delta )/f.at.z ) : 0;
}
