////////////////////////////////////////////////////////////////////////////
//	Created		: 13.10.2010
//	Author		: Nikolay Partas
//	Copyright (C) GSC Game World - 2010
////////////////////////////////////////////////////////////////////////////
// $DEFINES$: CONFIG_TNORMAL

#ifndef	FB_NORMAL_H
#define FB_NORMAL_H

#include "gbuffer.h"

// the tangent-space normal of a normal map: x in alpha, y (flipped) in green
float3	psf_tnormal( Texture2D _t_normal, float2 tc)
{
	float3 normal;
	normal.xy = _t_normal.Sample( s_anisotropic, tc).wy * 2.f - 1.f;
	normal.z  = sqrt( max(1.0f - dot(normal.xy, normal.xy), 0.f));
	normal.y  = -normal.y;
	return normalize( normal);
}

#endif // FB_NORMAL_H
