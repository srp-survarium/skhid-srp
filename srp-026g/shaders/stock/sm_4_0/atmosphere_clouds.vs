#include "common.h"

uniform float4	to_sun_direction_parameter;
uniform float4	sky_clouds_parameters2;	// x - sin, y - cos of the cloud layer rotation, z - its speed, w - its scale

struct v_in
{
	float4	position	: POSITION;
	float2	tc			: TEXCOORD0;
	float3	normal		: TEXCOORD1;
	float3	tangent		: TEXCOORD2;
	float3	binormal	: TEXCOORD3;
};

struct v2p_atmosphere_clouds
{
	float4	hpos			: SV_Position;
	float3	world_position	: TEXCOORD0;
	float3	object_position	: TEXCOORD1;
	float3	view_direction	: TEXCOORD2;
	float2	tc				: TEXCOORD3;
	float3	normal			: TEXCOORD4;
	float3	tangent			: TEXCOORD5;
	float3	binormal		: TEXCOORD6;
};

void main( in v_in I, out v2p_atmosphere_clouds O )
{
	float4	position	= float4( I.position.xyz*sky_clouds_parameters2.w, 1.0f);
	float2	rotation	= sky_clouds_parameters2.yx*float2( 1.0f, -1.0f);

	float4	row_x		= float4( dot( m_W[0].xz, rotation), m_W[0].y, dot( m_W[0].xz, sky_clouds_parameters2.xy), m_W[0].w);
	float4	row_y		= float4( dot( m_W[1].xz, rotation), m_W[1].y, dot( m_W[1].xz, sky_clouds_parameters2.xy), m_W[1].w);
	float4	row_z		= float4( dot( m_W[2].xz, rotation), m_W[2].y, dot( m_W[2].xz, sky_clouds_parameters2.xy), m_W[2].w);

	float4	world		= float4( dot( row_x, position), dot( row_y, position), dot( row_z, position), 1.0f);

	O.hpos				= mul( m_VP, world);
	O.world_position	= world.xyz;
	O.object_position	= I.position.xyz;
	O.view_direction	= normalize( world.xyz - eye_position);
	O.tc				= I.tc*float2( 1.0f, 0.96f);
	O.tc.x				+= sky_clouds_parameters2.z*scene_time*0.01f;
	O.normal			= float3( dot( I.normal, row_x.xyz), dot( I.normal, row_y.xyz), dot( I.normal, row_z.xyz));
	O.tangent			= float3( dot( I.tangent, row_x.xyz), dot( I.tangent, row_y.xyz), dot( I.tangent, row_z.xyz));
	O.binormal			= float3( dot( I.binormal, row_x.xyz), dot( I.binormal, row_y.xyz), dot( I.binormal, row_z.xyz));
}
