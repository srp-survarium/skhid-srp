////////////////////////////////////////////////////////////////////////////
//	Terrain parallax (CONFIG_PARALLAX)
////////////////////////////////////////////////////////////////////////////

#ifndef	PSF_PARALLAX_TERRAIN_H
#define PSF_PARALLAX_TERRAIN_H

float						constant_parallax_scale;
#if CONFIG_PARALLAX
float4						min_t_height_map;
float4						max_t_height_map;
#endif // #if CONFIG_PARALLAX

#if CONFIG_PARALLAX && GLOBAL_SHADING_QUALITY == 3
// a layer's steep parallax (renderer-026g.md 3.4): its height map stepped along the eye ray in tangent space,
// 1 / lerp(24, 10, z) a step, the gradients of the layer's own uv; faded out from 8 to 200 m
float2 parallax_layer( Texture2D height_map, float2 tc, float3x3 tangent_to_viewspace, float3 view_position )
{
	float2 tc_ddx = ddx( tc ), tc_ddy = ddy( tc );
	[branch] if ( view_position.z < 200.f )
	{
		float3 eye					= normalize( mul( transpose( tangent_to_viewspace ), -view_position ) );
		float step					= 1.f / lerp( 24.f, 10.f, eye.z );
		float2 delta				= eye.xy * -0.039f;
		delta						*= clamp( 1.f - eye.z, 0.5f, 1.f );
		float2 parallax_tc			= tc;
		float height				= 0.f;
		float bound					= 1.f;
		[loop]
		for ( ; height < bound; bound -= step )
		{
			parallax_tc				+= step * delta;
			height					= height_map.SampleGrad( s_base, parallax_tc, tc_ddx, tc_ddy ).x;
		}
		parallax_tc					-= step * delta;
		float previous				= height_map.SampleGrad( s_base, parallax_tc, tc_ddx, tc_ddy ).x;
		float delta2				= ( bound + step ) - previous;
		float delta1				= bound - height;
		float amount				= ( bound * delta2 - ( bound + step ) * delta1 ) / ( delta2 - delta1 );
		float fade					= smoothstep( 200.f, 8.f, view_position.z );
		tc							+= delta * ( ( 1.f - amount ) * fade );
	}
	return tc;
}
#endif // #if CONFIG_PARALLAX && GLOBAL_SHADING_QUALITY == 3

#endif // PSF_PARALLAX_TERRAIN_H
