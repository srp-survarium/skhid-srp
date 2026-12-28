// Two lobes of returned light on the first surface in each direction.
// Reconstruct *after* depth comparison so a nearby rail and a distant
// wall cannot combine to create a bright phantom strip in between.
Texture2D<float4> indirect : register(t4);

float3 spill( Receiver s, float3 primary, float3 secondary )
{
    float2 q = s.uv*( RES/3 ) - 0.5;
    float2 u = frac( q );
    float2 flux = 0;
    [unroll] for ( int y = 0; y < 2; ++y )
    [unroll] for ( int x = 0; x < 2; ++x )
    {
        int2 ix = int2( floor( q ) ) + int2( x, y );
        uint2 at = uint2( across_fold( ix*3 + 1 ) )/3u;
        float4 f = indirect.Load( int3( at, 0 ) );
        float w = ( x ? u.x : 1 - u.x )*( y ? u.y : 1 - u.y );
        float d = abs( s.r - f.w );
        float visible = 1 - smoothstep( 0.012 + 0.039*s.r, 0.077 + 0.11*s.r, d );
        flux += w*f.xy*visible;
    }
    flux /= 1 + 1.8*flux;
    float side = dot( s.m.n, s.l );
    float response = 0.28 + 0.73*saturate( side ) + backlight( s.m, side );
    if ( s.m.kind == GLASS ) response *= 0.38;
    return ( flux.x*primary + flux.y*secondary )*response*( 0.085 + 1.6*s.m.paint );
}
