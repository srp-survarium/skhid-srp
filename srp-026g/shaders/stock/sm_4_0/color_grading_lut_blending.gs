#include "common.h"

struct vertex_output_struct
{
	float4	position	: POSITION;		// xyz - the texel in the lut, w - its slice
	float4	uv			: TEXCOORD0;	// the clip-space position
};

struct geometry_output_struct
{
	float4	position	: SV_Position;
	float3	uv			: TEXCOORD0;
	uint	slice		: SV_RenderTargetArrayIndex;
};

[maxvertexcount(3)]
void main( triangle vertex_output_struct input[3], inout TriangleStream<geometry_output_struct> stream )
{
	for ( int i = 0; i < 3; ++i)
	{
		geometry_output_struct	output;
		output.position		= input[i].uv;
		output.uv			= input[i].position.xyz;
		output.slice		= (uint)input[i].position.w;
		stream.Append		( output);
	}
	stream.RestartStrip		( );
}
