////////////////////////////////////////////////////////////////////////////
//	Created		: 01.01.2011
//	Author		: Nikolay Partas
//	Copyright (C) GSC Game World - 2011
////////////////////////////////////////////////////////////////////////////

#define SKELETON_MESH_POSITION_ONLY				1
// 0.21d: the static meshes in the depth layout (static_mesh_vertex_input_shadow.h)
#define STATIC_MESH_VERTEX_INPUT_SHADOW			1

#include "common.h"
#include "material.h"
#include "vertex_input.h"

vertex_output_struct main(in vertex_input_struct input)
{
	vertex_output_struct		output;
	fill_output_vertex			(input, output);
	return 						output;
}
