////////////////////////////////////////////////////////////////////////////
//	The samplers and textures of the material programs (the G-buffer and
//	terrain passes, through common_material.h): it takes common_samplers.h's
//	place (the same guard), with the material textures in the order 0.26g
//	binds them (0.21d: no tiled mask; the alpha-blended diffuse and the
//	blended normal map before the translucency)
////////////////////////////////////////////////////////////////////////////

#ifndef	COMMON_SAMPLERS_H_INCLUDED
#define	COMMON_SAMPLERS_H_INCLUDED

uniform sampler 	s_linear;
uniform sampler 	s_anisotropic;
uniform sampler 	s_base;
uniform sampler 	s_detail;
uniform sampler 	s_position;
uniform sampler 	s_normal;
uniform sampler 	s_diffuse;

Texture2D 			t_height_map;
Texture2D 			t_normal_waves;
Texture2D 			t_base;
Texture2D 			t_vertex_blended_diffuse;
Texture2D 			t_detail;
Texture2D 			t_diffuse_color_mask;
Texture2D 			t_specular_intensity;
Texture2D 			t_roughness;
Texture2D 			t_fresnel;
Texture2D 			t_detail_normal;
Texture2D 			t_normal;
Texture2D 			t_alphablended_normal;
Texture2D 			t_alphablended_diffuse;
Texture2D 			t_vertex_blended_normal;
Texture2D 			t_translucency;
Texture2D 			t_transparency;

// what gbuffer.h's readers name
Texture2D			t_diffuse;
Texture2D			t_position;
Texture2D			t_decals_diffuse;
Texture2D			t_decals_normal;

#endif	//	COMMON_SAMPLERS_H_INCLUDED
