// What the two passes after fog_volume.ps read of the half size.
#ifndef FOG_VOLUME_HALF_H
#define FOG_VOLUME_HALF_H

#ifdef SRP_EXE_SLOTS
// Its light (evened out, for fog_volume_apply.ps) and its depths, bound by the exe as the glass layer's textures.
Texture2D	srp_fog_light	: register( t119 );
Texture2D	srp_fog_depth	: register( t120 );

// The fewest walks whose mean is taken for a pixel's fog, and what fog_volume_smooth.ps adds to what a pixel lets
// through where it had fewer: far below any mix of it with others.
#define FOG_EVEN	3.f
#define FOG_UNEVEN	-1000.f

float2 half_size()
{
	return floor( ( screen_res.xy + 1.f )*0.5f );
}

// Whether the fog of a ray that ends at depth.x, changes no more past depth.y and lets `clear` through, is that
// of a ray that ends at `end`: the most the fog between the two ends can change.
bool right( float2 depth, float clear, float end )
{
	// The shorter ray lets more through than the longer one: at most by the thickest fog all the way between.
	// A ray that ended before a surface saw all of the fog there is.
	float	change	= end < depth.y ? exp( min( ( depth.y - end )*srp_fog_frame.z*1.65f, 10.f ) ) - 1.f
					: depth.y < depth.x ? 0.f : ( end - depth.x )*srp_fog_frame.z*1.65f;
	// `clear` is what fog_of gives: nothing where less than FOG_NOTHING came through. The ray itself let that much through.
	return change*lerp( FOG_NOTHING, 1.f, clear ) < 0.12f;
}

// Whether four pixels read as one are of one surface, or of fog that hides what is behind it: as the one in
// the middle.
bool even( float2 depth, float2 middle )
{
	return abs( depth.x - middle.x ) < 0.08f*middle.x + 0.2f
		|| ( depth.y < depth.x && middle.y < middle.x && abs( depth.y - middle.y ) < 0.3f*middle.y + 0.5f );
}
#endif

#endif // #ifndef FOG_VOLUME_HALF_H
