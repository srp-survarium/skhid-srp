// The same material surface in every view. The window at t13 is written alongside
// the G-buffer, after alpha testing. See vostok/baked_surface/materials.rs.
// t10..14 are private to the anomaly's surface draw. t2..9 stay free for fields.
#ifndef SRP_MATTER_H
#define SRP_MATTER_H
#include "surface.h"
Texture2D<float2> skin_normal : register(t10);
Texture2D<float4> skin_paint : register(t11);
Texture2D<float4> skin_coeff : register(t12);
Texture2D<uint>   skin_record : register(t13);
Texture2D<uint>   skin_chart : register(t14);

static const uint PLAIN = 0, LEAF = 1, GRASS = 2, TIMBER = 3;
static const uint METAL = 4, BODY = 5, GLASS = 6, STONE = 7;

struct Matter
{
    float3 n;
    float3 paint;
    float4 coeff;  // Fresnel, smoothness, translucency and specular intensity
    uint kind;
};

uint substrate( int3 at )
{
    if ( srp_demo_zone.Load( 5 ).w > 0 ) return GLASS;
    uint w, h;
    skin_record.GetDimensions( w, h );
    if ( w == 0 ) return PLAIN;
    uint raw = skin_record.Load( at );
    uint record = ( raw & 0x80000000u ) ? ~raw : raw;
    // Wind-borne fragments. The grass and G-buffer particles share no model window.
    if ( record == 0 ) return GRASS;
    skin_chart.GetDimensions( w, h );
    if ( w == 0 ) return record - 1;
    // ao_grid::surface. The 64 records immediately below FIRST_PERSON are people.
    if ( record >= 0x7FFFFFBDu && record < 0x7FFFFFFDu ) return BODY;
    if ( record >= 0x7FFFFFBCu ) return PLAIN;
    uint chart = ( record & 0x1FFFFFFFu ) - 1;
    return skin_chart.Load( int3( chart%w, chart/w, 0 ) );
}

Matter matter( int3 at )
{
    Matter m;
    m.n = surface_normal( skin_normal.Load( at ) );
    m.paint = skin_paint.Load( at ).rgb;
    m.coeff = skin_coeff.Load( at );
    m.kind = substrate( at );
    return m;
}

float energy_y( float3 color )
{
    return dot( color, float3( 0.2126, 0.7152, 0.0722 ) );
}

float3 unit_vector( float3 d )
{
    return d*rsqrt( max( dot( d, d ), 1e-10 ) );
}

float2 direction_pair( float3 n, float3 l, float3 v )
{
    return float2( dot( n, l ), abs( dot( v, n ) ) );
}

// Wang et al. Eq. 1 separates transmission from reflection on the same blade.
// The leaf's own translucency texture carries its ribs. No fitted leaf scans here.
float backlight( Matter m, float nl )
{
    float thin = m.kind == GRASS ? 0.34 : 0.12;
    return ( m.kind == LEAF || m.kind == GRASS ) ?
           ( thin + ( 1 - thin )*m.coeff.z )*saturate( -nl ) : 0;
}

// Estevez & Kulla's sine-power normal distribution, r=1/4, without its
// normalizer. The half-vector is grazing on fibres facing away from a source.
float nap( Matter m, float3 l, float3 v )
{
    float nh = dot( m.n, unit_vector( l + v ) );
    float s = saturate( 1 - nh*nh );
    return s*s;
}

// A circular polariscope. The caller supplies optical path difference in
// green wavelengths (Bussler et al., Eqs. 1-2). Three spectral samples.
float3 retardance( float waves )
{
    return 0.5 - 0.5*cos( (6.2831853*waves)*float3( 0.84615385, 1, 1.19565217 ) );
}

// Tangent to an actual albedo contour on the triangle. Suppress this term on
// unresolved or flat grain and at a depth discontinuity. A colour contour is a
// proxy for local grain direction, not a reconstruction of fibre tilt in the wood.
float4 grain_axis( float3 p, float3 paint, float footprint )
{
    float3 dx = ddx( p ), dy = ddy( p );
    float a = energy_y( paint );
    float2 g = float2( ddx( a ), ddy( a ) );
    float3 along = g.y*dx - g.x*dy;
    float reach = max( dot( dx, dx ), dot( dy, dy ) )/max( footprint*footprint, 1e-10 );
    float valid = ( 1 - smoothstep( 6, 26, reach ) )*smoothstep( 0.002, 0.028, length( g ) );
    return float4( unit_vector( along ), valid );
}

// Subsurface fibre cone (Marschner et al., sec. 4). In the refracting medium
// the sum of the incident and exit angles about the fibre is near zero.
float fibres( Matter m, float3 l, float3 v, float4 axis )
{
    float2 nv = saturate( direction_pair( m.n, l, v ) );
    float2 s = clamp( float2( dot( l, axis.xyz ), dot( v, axis.xyz ) )/1.49, -1, 1 );
    float2 a = asin( s );
    float2 transmission = 1 - pow( 1 - nv, 5 );
    float spread = ( a.x + a.y )/0.145;
    float falloff = cos( 0.5*( a.x - a.y ) );
    return axis.w*transmission.x*transmission.y*exp( -0.5*spread*spread )/max( 0.3, falloff*falloff );
}
#endif
