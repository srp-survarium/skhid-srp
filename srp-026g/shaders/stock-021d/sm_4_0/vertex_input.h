////////////////////////////////////////////////////////////////////////////
//	Created		: 28.01.2011
//	Author		: Nikolay Partas
//	Copyright (C) GSC Game World - 2011
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_VERTEX_INPUT_TYPE_H_INCLUDED
#define SHADERS_SM_4_0_VERTEX_INPUT_TYPE_H_INCLUDED

#include "common_defines.h"

// a family drawing the static meshes in another layout says which before it includes this (0.21d: the
// depth and shadow passes' STATIC_MESH_VERTEX_INPUT_SHADOW too)
#if CONFIG_VERTEX_INPUT_TYPE==STATIC_VERTEX_INPUT_TYPE || CONFIG_VERTEX_INPUT_TYPE==STATIC_COLORED_VERTEX_INPUT_TYPE
#	if STATIC_MESH_VERTEX_INPUT_LPV
#		include "static_mesh_vertex_input_lpv.h"
#	elif STATIC_MESH_VERTEX_INPUT_SHADOW_BATCHED
#		include "static_mesh_vertex_input_shadow_batched.h"
#	elif STATIC_MESH_VERTEX_INPUT_SHADOW
#		include "static_mesh_vertex_input_shadow.h"
#	else
#		include "static_mesh_vertex_input.h"
#	endif
#elif CONFIG_VERTEX_INPUT_TYPE==SKELETON_4_BONES_VERTEX_INPUT_TYPE
#	include "skeleton_4_bones_mesh_vertex_input.h"
#elif CONFIG_VERTEX_INPUT_TYPE==SKELETON_3_BONES_VERTEX_INPUT_TYPE
#	include "skeleton_3_bones_mesh_vertex_input.h"
#elif CONFIG_VERTEX_INPUT_TYPE==SKELETON_2_BONES_VERTEX_INPUT_TYPE
#	include "skeleton_2_bones_mesh_vertex_input.h"
#elif CONFIG_VERTEX_INPUT_TYPE==SKELETON_1_BONES_VERTEX_INPUT_TYPE
#	include "skeleton_1_bones_mesh_vertex_input.h"
#elif CONFIG_VERTEX_INPUT_TYPE==PARTICLE_VERTEX_INPUT_TYPE || CONFIG_VERTEX_INPUT_TYPE==PARTICLE_SUBUV_VERTEX_INPUT_TYPE
#	include "particle_vertex_input.h"
#elif CONFIG_VERTEX_INPUT_TYPE==PARTICLE_BEAMTRAIL_VERTEX_INPUT_TYPE
#	include "particle_beamtrail_vertex_input.h"
#elif CONFIG_VERTEX_INPUT_TYPE==DECAL_VERTEX_INPUT_TYPE
#	include "decal_vertex_input.h"
#elif CONFIG_VERTEX_INPUT_TYPE==GRASSMESH_VERTEX_INPUT_TYPE
#	include "grassmesh_vertex_input.h"
#elif CONFIG_VERTEX_INPUT_TYPE==POST_PROCESS_VERTEX_INPUT_TYPE
#	include "postprocess_vertex_input.h"
#elif CONFIG_VERTEX_INPUT_TYPE==WIRES_VERTEX_INPUT_TYPE
#	include "wires_vertex_input.h"
#elif CONFIG_VERTEX_INPUT_TYPE==USER_VERTEX_INPUT_TYPE
#	include "user_vertex_input.h"
#else // NULL_VERTEX_INPUT_TYPE
#	include "null_mesh_vertex_input.h"
#endif

#endif // #ifndef SHADERS_SM_4_0_VERTEX_INPUT_TYPE_H_INCLUDED
