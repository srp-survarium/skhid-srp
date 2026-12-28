// A world-locked chart around the probe. Each direction has one first hit.
// The view from the probe is independent of the direction the player faces.
#ifndef SRP_SKIN_H
#define SRP_SKIN_H
#include "optics.h"
#include "matter.h"

// patina.rs. t2 stores radius in units of the zone, type (-1 if no measurement),
// diffuse brightness and available excitation. t3 is a simulation or a load table.
static const int RES = 384;
Texture2D<float4> skin : register(t2);
Texture2D<float4> action : register(t3);

float2 fold( float2 p )
{
    float2 s = float2( p.x < 0 ? -1 : 1, p.y < 0 ? -1 : 1 );
    return s*( 1 - abs( p.yx ) );
}

// Signed octahedral encoding (Cigolle et al.). Up is the centre.
// A square's outer edge adjoins its own reversed second half.
float2 address_of( float3 p )
{
    float2 q = p.xz/max( dot( abs( p ), 1 ), 1e-8 );
    if ( p.y < 0 ) q = fold( q );
    return q*0.5 + 0.5;
}

float3 facing( int2 at )
{
    float2 q = ( at + 0.5 )*( 2.0/RES ) - 1;
    float y = 1 - dot( abs( q ), 1 );
    if ( y < 0 ) q = fold( q );
    return normalize( float3( q.x, y, q.y ) );
}

int2 across_fold( int2 i )
{
    if ( i.x < 0 || i.x >= RES ) i = int2( i.x < 0 ? -1 : 2*RES - 1, RES - 1 ) - i;
    if ( i.y < 0 || i.y >= RES ) i = int2( RES - 1, i.y < 0 ? -1 : 2*RES - 1 ) - i;
    return i;
}

// The tangent frame makes a half turn at an edge. A diagonal step past
// two edges at a corner makes a full turn and retains its orientation.
float orientation( int2 i )
{
    bool x = i.x < 0 || i.x >= RES;
    bool y = i.y < 0 || i.y >= RES;
    return x != y ? -1 : 1;
}

bool plant( float k )
{
    return k == float( LEAF ) || k == float( GRASS );
}

float4 material_cell( int2 i )
{
    return skin.Load( int3( across_fold( i ), 0 ) );
}

float4 old_state( int2 i )
{
    return action.Load( int3( across_fold( i ), 0 ) );
}

// A stable grain per surface location. No frame or camera coordinates.
float granule( float3 p )
{
    float3 f = frac( floor( p )*float3( 0.1031, 0.11369, 0.13787 ) );
    f += dot( f, f.yzx + 33.33 );
    return frac( ( f.x + f.y )*f.z );
}

// Conductance vanishes across a jump in range. Allow more space between
// samples near a grazing wall, where their footprints are further apart.
float join( float r, float d )
{
    // The same threshold in both directions keeps the flux antisymmetric.
    float mean = ( r + d )*0.5;
    return ( d > 0 && r > 0 ) ? 1 - smoothstep( 0.002 + 0.020*mean, 0.006 + 0.066*mean, abs( r - d ) ) : 0;
}

struct Receiver
{
    float4 lit;
    float3 p;       // probe to this surface, in radii
    float3 v;       // to eye, unit length
    float3 l;       // to probe, unit length
    float2 uv;      // on octahedron
    float r;        // distance from probe, in radii
    float area;     // extent of one pixel at this depth, metres
    float amount;
    Matter m;
    float4 axis;
};

Receiver receive( float2 pixel )
{
    Receiver s;
    int3 at = int3( pixel, 0 );
    float2 size = picture_size();
    float2 screen = pixel/size;
    float depth = depth_at( screen );
    s.lit = t_picture.Load( at );
    float3 world = demo_world( screen, depth );
    s.p = ( world - demo_centre() )/demo_radius();
    s.r = length( s.p );
    s.l = -unit_vector( s.p );
    s.v = unit_vector( demo_eye() - world );
    s.uv = address_of( s.p );
    s.area = depth*demo_pixel( size.y );
    s.m = matter( at );
    // Derivatives must be taken before a divergent early out.
    s.axis = grain_axis( world, s.m.paint, s.area );
    s.amount = ( depth > demo_hands() && depth < demo_sky() && s.r > 0.003 ) ?
        ( 1 - smoothstep( 0.69, 1, s.r ) )*presence() : 0;
    return s;
}

// A pane and an alpha-cut blade may lie between the probe and the first
// opaque blocker. Never project onto the back of a wall. The test is per
// sample so a silhouette cannot produce an interpolated phantom surface.
float reaches( Receiver s, float hit )
{
    if ( hit <= 0 ) return 0;
    float eps = 0.005 + 0.018*s.r;
    float d = s.r - hit;
    float front = ( s.m.kind == GLASS || s.m.kind == BODY || plant( s.m.kind ) ) ? max( d, 0 ) : abs( d );
    return 1 - smoothstep( eps, eps*2.9, front );
}

struct Reading
{
    float4 value;
    float valid;
};

Reading sample_field( Receiver s )
{
    Reading f;
    f.value = 0;
    f.valid = 0;
    float2 a = s.uv*RES - 0.5;
    float2 b = frac( a );
    int2 base = int2( floor( a ) );
    [unroll] for ( int y = 0; y < 2; ++y )
    [unroll] for ( int x = 0; x < 2; ++x )
    {
        int2 i = across_fold( base + int2( x, y ) );
        float r = skin.Load( int3( i, 0 ) ).x;
        float w = ( x ? b.x : 1 - b.x )*( y ? b.y : 1 - b.y )*reaches( s, r );
        f.value += w*action.Load( int3( i, 0 ) );
        f.valid += w;
    }
    f.value /= max( f.valid, 0.0001 );
    return f;
}

float4 result( Receiver s, float3 exposed, float amount )
{
    return float4( lerp( s.lit.rgb, max( 0, exposed ), saturate( s.amount*amount ) ), s.lit.a );
}

#endif
