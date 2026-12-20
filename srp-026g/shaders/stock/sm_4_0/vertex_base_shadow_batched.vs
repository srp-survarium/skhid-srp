////////////////////////////////////////////////////////////////////////////
//	Created		: 01.01.2011
//	Author		: Nikolay Partas
//	Copyright (C) GSC Game World - 2011
////////////////////////////////////////////////////////////////////////////

#define STATIC_MESH_VERTEX_INPUT_SHADOW_BATCHED	1

#include "common.h"
#include "material.h"
#include "vertex_input.h"

vertex_output_struct main(in vertex_input_struct input)
{
	vertex_output_struct		output;
	fill_output_vertex			(input, output);
	return 						output;
}
