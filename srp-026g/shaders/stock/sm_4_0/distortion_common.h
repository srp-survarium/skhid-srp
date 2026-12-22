// 0.26g: the scrolled uv distortion of the particle and forward programs (offscreen_particle_lighting.ps
// with CONFIG_VARIATION_MASK): a normal map read twice, each read scrolled by its half of
// movement and both tiled, the two normals' xy summed and scaled into an offset of the uv. The family
// declares the texture and the constants itself.

#ifndef DISTORTION_COMMON_H_INCLUDED
#define DISTORTION_COMMON_H_INCLUDED

#include "psf_normal.h"

float2 distort_uv	( Texture2D distortion, float2 tc, float4 movement, float multiplier, float tile )
{
	float2 tc0				= ( tc + movement.xy*scene_time )*tile;
	float2 tc1				= ( tc + movement.zw*scene_time )*tile;
	float2 offset			= psf_tnormal( distortion, tc0 ).xy + psf_tnormal( distortion, tc1 ).xy;
	return					offset*multiplier*0.5f + tc;
}

#endif // #ifndef DISTORTION_COMMON_H_INCLUDED
