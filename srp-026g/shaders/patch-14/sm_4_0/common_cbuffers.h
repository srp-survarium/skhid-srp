// Patch 14. Three material fields are float4, and scene_slomo follows scene_time.
#ifndef	COMMON_CBUFFERS_H_INCLUDED
#define	COMMON_CBUFFERS_H_INCLUDED

cbuffer	dynamic_transforms
{
	float4x4		m_WVP;		// World View Projection composition
	float3x4		m_WV;
	float3x4	    m_W;
}

cbuffer	deferred_material_parameters
{
	float4			specular_fresnel_roughness_parameters;
	float4			detail_normal_parameters;
	float4			sequence_parameters;
	float4			uv_scrolling_parameters0;
	float4			uv_scrolling_parameters1;
	float3			fuzziness_parameters;
	float3			hue_matrix_component_x;
	float3			hue_matrix_component_y;
	float3			hue_matrix_component_z;
	float3			constant_diffuse_mask_color;
	float3			normal_waves_parameters;
	float3			detailed_bending_parameters;
	float3			wind_info_parameters;
	float3			vertex_blend_tiled_mask_parameters;
	float3			vertex_blend_parameters;
	float2			specular_intensity_ranges;
	float			alpha_ref_parameter;
	float			ditail_texture_tile;
	float			smoothness_multiplier;
	float			displacement_tile;
	float			displacement_scale;
	float			wind_scale;
}

cbuffer	material_parameters
{
	float4	    	solid_color_specular;		// color.xyz, specular_intensity
	float4	    	solid_material_params;		// specular_power, diffuse_power, material_param1(translucesy), material_id
	float4	    	solid_emission_color;		// emission color xyz
	float4 			ambient_color;
	float4 			specular_color_parameter;
	float4 			constant_tile_uv;
}

cbuffer	static_globals
{
	float4x4	m_P;
	float4x4	m_VP;
	float3x4	m_V;
	float3x4	m_V2W;
	float4		screen_res;		// Screen resolution (x-Width,y-Height, zw - 1/resolution)
	float4		atmosphere_parameters0;
	float4		atmosphere_parameters1;
	float4		atmosphere_parameters2;
	float4		atmosphere_parameters3;
	float4		near_far_invn_invf;
	float3		eye_position;				// in world space
	float3		eye_direction;
	float3		to_sun_direction;
	float3		to_sun_direction_view_space;
	float3		sun_color;
	float		cascaded_shadow_map_pixel_size;
	float		scene_time;
    float scene_slomo;
}

cbuffer	MOVED_FROM_static_globals
{
	float4x4 	m_texgen;
	float4x4 	mVPTexgen;
	float4		timers;
	float4		fog_plane;
	float4 		pos_decompression_params;
	float4 		pos_decompression_params2;
	float4		L_hemi_color;
	float3		L_sun_dir_w;
}


#endif	//	COMMON_CBUFFERS_H_INCLUDED
