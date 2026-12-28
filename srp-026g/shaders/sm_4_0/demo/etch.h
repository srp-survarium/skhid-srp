#ifndef SRP_ETCH_H
#define SRP_ETCH_H
#include "skin.h"

// Each conductor remembers the edge linking it to its parent, code 5
// for a root. Decode in the child's local orientation at a fold.
float2 parent( float code )
{
    code = floor( code );
    float y = floor( ( code - 1 )/3 );
    return float2( code - 2 - 3*y, y - 1 );
}

// A channel link lives in the whole part of y. Up to 112 distinct
// return currents fit alongside even the largest code in a half float.
float current( float link )
{
    return frac( link )*( 8.0/7 );
}

float radiance( float4 f )
{
    // A leader cools. Current flowing back from its descendants relights it.
    float q = current( f.y );
    return exp( -0.052*f.z ) + 1.13*q*( 0.36 + 0.64*q );
}

float spark_random( int2 at, float salt )
{
    // A permutation of 32 bit coordinates, with 24 bits used for a float.
    uint u = uint( at.x )*1664525u + uint( at.y )*1013904223u + uint( salt )*747796405u;
    u = ( u ^ ( u >> 16 ) )*0x7feb352du;
    u = ( u ^ ( u >> 15 ) )*0x846ca68bu;
    return float( ( u ^ ( u >> 16 ) ) >> 8 )*( 1.0/16777216.0 );
}
#endif
