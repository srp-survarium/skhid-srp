#include "lattice.h"

// The three bodies in positions supplied by orbit.rs, each absorbing a different spectrum.
float3 body( int i )
{
	return srp_demo_zone.Load( 10 + i ).xyz;
}
