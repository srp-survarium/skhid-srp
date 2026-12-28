// Distances in zone radii. Time zero is the first arrival at the eye from the source.
// Pulses repeat slowly, with enough separation to hear a wall a second time.
#include "optics.h"
#include "probe.h"

static const int RETURNS = 32;
static const float INTERVAL = 2.64;

float elapsed()
{
	return 0.63*demo_time() + 0.26;
}

float lag( float length_of_path )
{
	float x = ( elapsed() - length_of_path )/INTERVAL;
	return ( frac( x + 0.25 ) - 0.25 )*INTERVAL;
}

// A sharp front and a short exposure behind it.
float gate( float difference, float width )
{
	float d = difference/width;
	return exp( -1.7*d*d ) + 0.29*exp( -max( 0, d )*0.47 )*smoothstep( -0.5, 0.65, d );
}
