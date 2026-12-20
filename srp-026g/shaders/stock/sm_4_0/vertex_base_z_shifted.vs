////////////////////////////////////////////////////////////////////////////
//	vertex_base.vs with the far geometry pulled a little toward the camera
////////////////////////////////////////////////////////////////////////////

#include "common.h"
#include "material.h"
#include "vertex_input.h"

vertex_output_struct main(in vertex_input_struct input)
{
	vertex_output_struct		output;
	fill_output_vertex			(input, output);
	float depth					= output.homogeneous_position.z;
	output.homogeneous_position.z	= depth > 50.f ? depth - 0.0002f : depth;
	return 						output;
}
