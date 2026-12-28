////////////////////////////////////////////////////////////////////////////
//	A decal's occlusion bake: the meshes seen from the decal's projection
//	(0.21d: the statics' and skinned meshes' own local position, unskinned,
//	through local_to_occlusion)
////////////////////////////////////////////////////////////////////////////

#include "material.h"
#include "vertex_input.h"

float4x4	decal_transform;
float4x4	local_to_occlusion;

vertex_output_struct main(in vertex_input_struct input)
{
	vertex_output_struct		output;
	fill_output_vertex			(input, output);
#if CONFIG_VERTEX_INPUT_TYPE>=1 && CONFIG_VERTEX_INPUT_TYPE<=6
	output.homogeneous_position	= mul( local_to_occlusion, float4( input.position.xyz, 1.f ) );
#endif
	return 						output;
}
