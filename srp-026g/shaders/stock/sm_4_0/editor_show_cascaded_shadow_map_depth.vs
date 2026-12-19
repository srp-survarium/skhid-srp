#include "common.h"

struct vertex_input
{
	float4	position	: POSITION;
	float2	uv			: TEXCOORD0;
};

struct vertex_output
{
	float4	position	: SV_POSITION;
	float2	uv			: TEXCOORD0;
};

vertex_output main(vertex_input input)
{
	vertex_output	output;
	output.position	= input.position;
	output.uv		= input.uv;
	return output;
}
