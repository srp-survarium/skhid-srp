#include "common.h"

uniform float4x4	rain_rotation_matrix;
uniform float4		rain_drops_parameters0;
uniform float4		rain_drops_parameters1;
uniform float4		rain_drops_parameters2;
uniform float4		rain_drops_parameters3;

struct vertex_input_struct
{
	float3	position	: POSITION;
	float4	drop		: TEXCOORD0;
	float2	tc			: TEXCOORD1;
};

struct v2p_rain_drops
{
	float4	hpos			: SV_Position;
	float4	color			: TEXCOORD0;
	float3	world_position	: TEXCOORD1;
	float2	tc				: TEXCOORD2;
};

v2p_rain_drops main( vertex_input_struct I )
{
	float3	half_size		= 0.5f*float3( rain_drops_parameters1.x, 5.0f, rain_drops_parameters1.x);
	float3	size			= float3( rain_drops_parameters1.x, 5.0f, rain_drops_parameters1.x);
	float3	local			= size*frac( I.position + rain_drops_parameters3.xyz - eye_position/size) - half_size;
	float3	world_position	= mul( local, (float3x3)rain_rotation_matrix) + eye_position;

	float	phase			= frac( ( I.drop.z*0.2f + 1.0f)*rain_drops_parameters0.w*scene_time + I.drop.w*3.14159265f);
	float3	velocity		= rain_drops_parameters1.y*I.drop.xyz + rain_drops_parameters0.xyz;
	float3	fall			= velocity*50.0f;
	world_position			+= fall*phase - fall*( I.drop.w + 1.0f)*0.5f;

	float3	side			= normalize( cross( normalize( eye_position - world_position), velocity));
	float3	corner			= world_position + ( ( 0.5f - I.tc.x)*rain_drops_parameters1.z*side + ( I.tc.y - 0.5f)*rain_drops_parameters1.w*velocity);

	v2p_rain_drops	O;
	O.hpos					= mul( m_VP, float4( corner, 1.0f));
	O.color					= rain_drops_parameters2;
	O.world_position		= world_position;
	O.tc					= I.tc;
	return	O;
}
