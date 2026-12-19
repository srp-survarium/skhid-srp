////////////////////////////////////////////////////////////////////////////
//	The forward families' own additions to the material headers (no 0.26g record
//	names this file): the bordered sequence belongs in psf_tc_modifiers.h
////////////////////////////////////////////////////////////////////////////

#ifndef FORWARD_MATERIAL_FIXES_H_INCLUDED
#define FORWARD_MATERIAL_FIXES_H_INCLUDED

// the grass's normal set again as grassmesh_vertex_input.h sets it (a no-op for every type but the
// grass): forward_lighting.ps keeps the call, without it fxc allocates the registers of 4 of its 900
// permutations otherwise (the null and user meshes with a normal map, transparency and soft edges)
void fix_material_normal( inout material_parameters parameters, vertex_output_struct input )
{
#if CONFIG_VERTEX_INPUT_TYPE==GRASSMESH_VERTEX_INPUT_TYPE
	parameters.normal 					= normalize(float3( input.tbn_x.z, input.tbn_y.z, input.tbn_z.z ));
#endif // #if CONFIG_VERTEX_INPUT_TYPE==GRASSMESH_VERTEX_INPUT_TYPE
}

// psf_tc_modifiers.h: psf_calculate_sequence_tc with the frame's border, the uv inset by border/1024
// of the frame on each side (sequence_parameters.z); the inset is computed after the frame's size
// (with a constant uv fxc keeps that order)
float2 psf_calculate_sequence_tc(float2 tc, float size_u, float size_v, float start_frame, float time, float border)
{
	const float num_images 		= 	size_u * size_v;

	const float index 			= 	num_images * frac(time + start_frame / num_images + num_images);

	const float index_v			=	floor(floor(index) / floor(size_u));
	const float index_u			=	floor(index - size_u * index_v); // %

	const float2 uv_pos			=	float2(index_u, index_v) / float2(size_u, size_v);
	const float2 uv_size		=	(1.0f).xx / float2(size_u, size_v);

	tc							=	tc * (1.f - border / 512.f) + border / 1024.f;
	return uv_pos + tc * uv_size;
}

#endif // #ifndef FORWARD_MATERIAL_FIXES_H_INCLUDED
