#include "common.h"

struct v2p_probe_preview
{
	float4	hpos		: SV_Position;
	float3	reflection	: TEXCOORD0;
	float3	normal		: TEXCOORD1;
	float3	position	: TEXCOORD2;
};

v2p_probe_preview main( float4 position_in : POSITION )
{
	v2p_probe_preview	O;
	float4	position	= float4( position_in.xyz, 1.0f);

	O.hpos				= mul( m_WVP, position);
	O.position			= O.hpos.xyz;

	float3	world		= mul( m_W, position);
	float3	to_eye		= normalize( eye_position - world);
	float3	normal		= normalize( position_in.xyz);

	O.reflection		= -reflect( to_eye, normal);
	O.normal			= normal;
	return				O;
}
