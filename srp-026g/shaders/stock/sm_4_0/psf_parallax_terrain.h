////////////////////////////////////////////////////////////////////////////
//	Terrain parallax (CONFIG_PARALLAX)
////////////////////////////////////////////////////////////////////////////

#ifndef	PSF_PARALLAX_TERRAIN_H
#define PSF_PARALLAX_TERRAIN_H

float						constant_parallax_scale;
#if CONFIG_PARALLAX
float4						min_t_height_map;
float4						max_t_height_map;
#endif // #if CONFIG_PARALLAX

#endif // PSF_PARALLAX_TERRAIN_H
