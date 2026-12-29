// 0.26g: the screen-space directional occlusion's result (ssdo.ps): the unoccluded direction in .xyz
// (stored * 0.5 + 0.5) and the occlusion in .w.

#ifndef SHADERS_SM_4_0_SSDO_COMMON_H_INCLUDED
#define SHADERS_SM_4_0_SSDO_COMMON_H_INCLUDED

Texture2D	t_ssdo_result;

float4 read_ssdo		( float2 tc )
{
	float4 ssdo		= t_ssdo_result.SampleLevel( s_material1, tc, 0 );
	ssdo.xyz		= ssdo.xyz*2.0f - 1.0f;
	return			ssdo;
}

// how much of a light from light_direction the occlusion lets through
float ssdo_light_occlusion	( float3 light_direction, float2 tc )
{
	float4 ssdo		= read_ssdo( tc );
	return			pow( saturate( 1.0f - ( dot( float4( light_direction, 1.0f ), ssdo )*0.5f + 0.5f ) ) + 0.5f, 6.0f );
}

#endif // #ifndef SHADERS_SM_4_0_SSDO_COMMON_H_INCLUDED
