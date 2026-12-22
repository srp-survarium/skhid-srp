#include "common.h"

struct vertex_input_struct
{
	float4 position	: POSITION;
	float4 uv		: TEXCOORD0;
};

vertex_input_struct main ( vertex_input_struct input )
{
	return	input;
}
