////////////////////////////////////////////////////////////////////////////
//	What the forward families need of the material and vertex-input headers that
//	those do not have yet (no 0.26g record names this file): each part belongs in
//	the header named above it, and this file goes once it is there
////////////////////////////////////////////////////////////////////////////

#ifndef FORWARD_MATERIAL_FIXES_H_INCLUDED
#define FORWARD_MATERIAL_FIXES_H_INCLUDED

// vertex input headers: get_material_parameters' normal of the beam trails (the view-space normal,
// as the particles') and of the grass (the basis' third column, normalized), as 0.26g has them (the
// forward and G-buffer programs of both types read them so)
void fix_material_normal( inout material_parameters parameters, vertex_output_struct input )
{
#if CONFIG_VERTEX_INPUT_TYPE==PARTICLE_BEAMTRAIL_VERTEX_INPUT_TYPE
	parameters.normal 					= mul(m_V, float4(input.normal, 0.0f)).xyz;
#elif CONFIG_VERTEX_INPUT_TYPE==GRASSMESH_VERTEX_INPUT_TYPE
	parameters.normal 					= normalize(float3( input.tbn_x.z, input.tbn_y.z, input.tbn_z.z ));
#endif // #if CONFIG_VERTEX_INPUT_TYPE==PARTICLE_BEAMTRAIL_VERTEX_INPUT_TYPE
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
