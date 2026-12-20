// 0.26g: the vertex shader of the particles' offscreen lighting (offscreen_particle_lighting.ps): every
// vertex type's own output; the particles add their fog, and their lighting (particle quality 0) or
// their view-space position and cascade (offscreen_lighting_common.h, particle_vertex_input.h).
/*	$DEFINES$:
		GLOBAL_PARTICLE_QUALITY,
		GLOBAL_SHADOWMAP_QUALITY,
		CONFIG_VERTEX_INPUT_TYPE,
		CONFIG_USE_SUBUV,
		CONFIG_LIGHT_TYPE,				// 0.26g: the number of lights
		CONFIG_SHADOWED_LIGHT,
		CONFIG_LOD_INDEX,
		CONFIG_USE_INSTANCING,
		CONFIG_USE_DISPLACEMENT,
		CONFIG_WIND_MOTION,
*/

#include "shadow.h"
#include "light_ps_helper.h"
#include "point_light.h"
#include "spot_light.h"
#include "parallel_light.h"
#include "offscreen_lighting_common.h"
#include "common.h"
#include "material.h"
#include "vertex_input.h"

void main(in vertex_input_struct input, out vertex_output_struct output)
{
	fill_output_vertex			(input, output);
}
