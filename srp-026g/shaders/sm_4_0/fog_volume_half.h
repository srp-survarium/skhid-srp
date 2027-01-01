// What the two passes after fog_volume.ps read of the half size.
#ifndef FOG_VOLUME_HALF_H
#define FOG_VOLUME_HALF_H

#ifdef SRP_EXE_SLOTS
// Its light (evened out, for fog_volume_apply.ps) and its depths, bound by the exe as the glass layer's textures.
Texture2D	srp_fog_light	: register( t119 );
Texture2D	srp_fog_depth	: register( t120 );

// The fewest walks of a row, and the fewest rows, whose mean is taken for a pixel's fog, and what
// fog_volume_smooth.ps adds to what a pixel lets through where it had fewer: far below any mix of it with others.
#define FOG_EVEN	2.f
#define FOG_UNEVEN	-1000.f
// What some pixels read as one let through where none of them met any fog: 1, as the half-size targets keep it.
#define FOG_ALL_CLEAR	0.9999f

float2 half_size()
{
	return floor( ( screen_res.xy + 1.f )*0.5f );
}

// Whether the fog of a ray that ends at depth.x, changes no more past depth.y and lets `clear` through, is that
// of a ray that ends at `end`: the most the fog between the two ends can change. Of one pixel's depths, never of
// some read as one: a twig's before the fog and the ground's behind it, read as one, are those of fog that ended
// before a surface, which is right for every ray, and the twig's none went into the fog around it (a bright rim
// where smoke lay behind the fog).
bool right( float2 depth, float clear, float end )
{
	// The shorter ray lets more through than the longer one: at most by the thickest fog all the way between.
	// A ray that ended before a surface saw all of the fog there is.
	float	change	= end < depth.y ? exp( min( ( depth.y - end )*srp_fog_frame.z*1.65f, 10.f ) ) - 1.f
					: depth.y < depth.x ? 0.f : ( end - depth.x )*srp_fog_frame.z*1.65f;
	// `clear` is what fog_of gives: nothing where less than FOG_NOTHING came through. The ray itself let that much through.
	return change*lerp( FOG_NOTHING, 1.f, clear ) < 0.12f;
}
#endif

#endif // #ifndef FOG_VOLUME_HALF_H
