// The light pattern of three petalled screens. One sector per screen suffices
// by rotational and mirror symmetry. Radius along x, polar angle along y.
static const float2 OCCULTER = float2( 256, 64 );
static const float SPAN = 2.45;
static const float PI = 3.14159265359;

float petals( int i )
{
	return 3 + 2*i;
}
