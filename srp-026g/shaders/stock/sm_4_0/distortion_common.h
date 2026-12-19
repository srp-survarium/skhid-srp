////////////////////////////////////////////////////////////////////////////
//	The forward materials' uv distortion (CONFIG_TNORMAL): the uv moved by two
//	scrolled reads of a normal map
////////////////////////////////////////////////////////////////////////////

#ifndef DISTORTION_COMMON_H_INCLUDED
#define DISTORTION_COMMON_H_INCLUDED

#include "psf_normal.h"

float4		uv_distortion_movement;
float		uv_distortion_multiplier;
float		uv_distortion_tile;

Texture2D	t_uv_distortion;

float2 apply_uv_distortion( float2 tc )
{
	float4 distortion_tc	= ( tc.xyxy + uv_distortion_movement * scene_time ) * uv_distortion_tile;
	float3 distortion		= psf_tnormal( t_uv_distortion, distortion_tc.xy ) + psf_tnormal( t_uv_distortion, distortion_tc.zw );
	return tc + distortion.xy * uv_distortion_multiplier * 0.5f;
}

#endif // #ifndef DISTORTION_COMMON_H_INCLUDED
