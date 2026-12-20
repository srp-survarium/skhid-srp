#include "common.h"

float4 	main	( float4 P:	POSITION )	: SV_POSITION
{
	float4 result	= mul( m_WVP, P );
	// 0.26g: a volume reaching past the far plane is flattened onto it, 5 m short (light.vs)
	if ( result.z >= near_far_invn_invf.y - 5.0f )
		result.zw	= near_far_invn_invf.y - 5.0f;
	return			result;
}
//FXVS;
