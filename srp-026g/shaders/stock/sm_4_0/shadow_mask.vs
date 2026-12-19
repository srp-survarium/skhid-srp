// 0.26g: the sun cascades' volumes, drawn into the stencil before sun_shadow.ps (renderer-026g.md 4.6)
#include "common.h"

float4 	main	( float3 P:	POSITION )	: SV_Position
{
	float4 result	= mul( m_VP, float4( P, 1.0f ) );
	if ( result.z >= near_far_invn_invf.y - 5.0f )
		result.zw	= near_far_invn_invf.y - 5.0f;
	return			result;
}
