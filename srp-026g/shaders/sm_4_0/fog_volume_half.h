// What the two passes after fog_volume.ps read of the half size.
#ifndef FOG_VOLUME_HALF_H
#define FOG_VOLUME_HALF_H

#ifdef SRP_EXE_SLOTS
// Its light (evened out, for fog_volume_apply.ps) and its depths, bound by the exe as the glass layer's textures.
Texture2D	srp_fog_light	: register( t119 );
Texture2D	srp_fog_depth	: register( t120 );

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
	return change*clear < 0.08f;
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
