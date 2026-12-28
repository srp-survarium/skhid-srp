// The G-buffer's two-channel view normal, in the same world axes as the zone (as in dark.ps).
float3 surface_normal( float2 packed )
{
	float2 p	= packed*4 - 2;
	float f		= dot( p, p );
	float3 view	= float3( p*sqrt( abs( 1 - f*0.25 ) ), f*0.5 - 1 );
	float3 right = normalize( srp_demo_zone.Load( 4 ).xyz );
	float3 up	= -normalize( srp_demo_zone.Load( 5 ).xyz );
	return normalize( view.x*right + view.y*up + view.z*cross( right, up ) );
}
