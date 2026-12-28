// A moving pupil casts the far side of the room onto the near side.
// Take a small angular exposure. An opening records light, a silhouette
// blocks it, and under illumination a leaf acts as another weaker source.
#include "skin.h"

float2 exposure( float3 w )
{
    float4 cell = material_cell( int2( address_of( w )*RES ) );
    if ( cell.x == 0 ) return float2( 1, 0 );
    float value = 0.045 + 0.19*cell.x + 0.32*cell.z*cell.w;
    float pigment = saturate( cell.w*1.35 )*0.17;
    if ( plant( cell.y ) ) return float2( 0.31 + 0.49*cell.z, 0.67 + 0.33*cell.w );
    if ( cell.y == float( TIMBER ) ) return float2( value*0.51, 0.25 + 0.20*cell.w );
    if ( cell.y == float( METAL ) ) return float2( 0.028, 0.03 );
    if ( cell.y == float( BODY ) ) return float2( 0, 0 );
    return float2( value, pigment );
}

// x fresh exposure, y light contributed by the opposite material, z contrast.
float3 impression( float3 d, float r )
{
    // Inversion around the pinhole, foreshortened vertically. A slow
    // tilt allows the opposing wall and parts of the canopy to expose it.
    float t = demo_own().z;
    float a = 0.34*sin( 0.66*t );
    float3 u = float3( -d.x, -0.66*d.y + 0.11*cos( 0.72*t ), -d.z );
    float3 w = normalize( float3( u.x*cos( a ) - u.z*sin( a ), u.y, u.x*sin( a ) + u.z*cos( a ) ) );
    float3 axis = normalize( cross( w, abs( w.y ) > 0.94 ? float3( 1, 0, 0 ) : float3( 0, 1, 0 ) ) );
    float3 across = cross( axis, w );
    float size = 0.007 + 0.0025/max( 0.12, r );
    float2 mean = 0;
    float square = 0;
    [loop] for ( int j = 0; j < 7; ++j )
    {
        float angle = 2.39996323*j;
        float3 aperture = ( cos( angle )*axis + sin( angle )*across )*( size*sqrt( float( j ) ) );
        float2 sampleData = exposure( w + aperture );
        mean += sampleData;
        square += sampleData.x*sampleData.x;
    }
    mean /= 7;
    // The local second moment reveals the edges of the real stencil.
    float edge = saturate( 2.9*sqrt( max( 0, square/7 - mean.x*mean.x ) ) );
    float light = saturate( ( mean.x - 0.11 )*1.42 );
    float fresh = light + 0.74*edge;
    return float3( fresh, mean.y, edge );
}
