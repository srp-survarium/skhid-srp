////////////////////////////////////////////////////////////////////////////
//	The mesh unwrapped onto its uv (bakes into the model's own texture space)
////////////////////////////////////////////////////////////////////////////

#include "material.h"
#include "vertex_input.h"

vertex_output_struct main(in vertex_input_struct input)
{
	vertex_output_struct		output;
	fill_output_vertex			(input, output);
#if CONFIG_VERTEX_INPUT_TYPE==1 || ( CONFIG_VERTEX_INPUT_TYPE>=3 && CONFIG_VERTEX_INPUT_TYPE<=6 )
	float2 uv					= frac( output.tc.xy );
	uv.x						= frac( uv.x );
	output.tc.xy				= uv;
	float2 position				= uv * 2.f - 1.f;
	output.homogeneous_position	= float4( position.x, -position.y, 0.1f, 1.f );
#endif
	return 						output;
}
