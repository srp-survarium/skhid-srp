// fxc 9.29 chooses between div_sat and div followed by min for a
// nonnegative quotient. It makes the same choice for the edge fade.
// Literal initializers in the inlined program affect both decisions.
// These are source forms found by compiling against stock (README,
// "Particle clamps"). They select no different lighting model.
//
// Keep this in the pixel program. The vertex shader shares the light
// helpers and already produces its own shipped instructions.
#if GLOBAL_PARTICLE_QUALITY == 2 && CONFIG_LIGHT_TYPE > 0

#define LIGHTS CONFIG_LIGHT_TYPE
#define DISTORT CONFIG_VARIATION_MASK
#define FADE CONFIG_TALPHABLENDED_DIFFUSE
#define NORMAL_MAP CONFIG_TNORMAL
#define DIFFUSE_MAP CONFIG_TDIFFUSE
#define QUALITY GLOBAL_SHADOWMAP_QUALITY

#if CONFIG_VERTEX_INPUT_TYPE == STATIC_VERTEX_INPUT_TYPE
#	if LIGHTS == 1 && DIFFUSE_MAP && NORMAL_MAP && DISTORT && FADE
#		define CLAMP_WITH_SATURATE
#		define RANGE_SQUARED
#	endif
#elif CONFIG_VERTEX_INPUT_TYPE == STATIC_COLORED_VERTEX_INPUT_TYPE
#	if NORMAL_MAP && !FADE && ((LIGHTS == 1 && DISTORT) || (LIGHTS == 3 && !DISTORT))
#		define CLAMP_WITH_SATURATE
#		define RANGE_SQUARED
#		if LIGHTS == 3
#			define INITIAL_SHADOW
#		endif
#	endif
#elif CONFIG_VERTEX_INPUT_TYPE >= SKELETON_4_BONES_VERTEX_INPUT_TYPE && CONFIG_VERTEX_INPUT_TYPE <= SKELETON_1_BONES_VERTEX_INPUT_TYPE
#	if LIGHTS == 2 && DIFFUSE_MAP && NORMAL_MAP && DISTORT && FADE
#		define CLAMP_BOUNDS
#		define RANGE_SQUARED
#		define SKIP_MATERIAL_FILL
#	endif
#elif OFFSCREEN_PARTICLE
#	if LIGHTS == 1 && NORMAL_MAP && !DISTORT && FADE && QUALITY == 0
#		define CLAMP_WITH_SATURATE
#	elif (LIGHTS == 1 && NORMAL_MAP && !DISTORT && !FADE && QUALITY < 2) || \
		  (LIGHTS == 2 && NORMAL_MAP && !FADE && QUALITY == 1) || \
		  (LIGHTS == 3 && DIFFUSE_MAP && !NORMAL_MAP && !DISTORT && !FADE && QUALITY == 0)
#		define CLAMP_BOUNDS
#	elif (LIGHTS == 2 && DIFFUSE_MAP && !NORMAL_MAP && !DISTORT && !FADE && QUALITY >= 2) || \
		  (LIGHTS == 3 && DIFFUSE_MAP && NORMAL_MAP && DISTORT && FADE && QUALITY < 2)
#		define CLAMP_WITH_SATURATE
#		define RANGE_SQUARED
#	elif LIGHTS == 2 && !DIFFUSE_MAP && !NORMAL_MAP && DISTORT && !FADE && QUALITY == 1
#		define CLAMP_POSITIVE
#		define SKIP_MATERIAL_FILL
#	elif LIGHTS == 2 && DIFFUSE_MAP && NORMAL_MAP && DISTORT && FADE && QUALITY == 0
#		define CLAMP_POSITIVE
#	endif
#elif CONFIG_VERTEX_INPUT_TYPE == PARTICLE_BEAMTRAIL_VERTEX_INPUT_TYPE
#	if LIGHTS == 1 && DIFFUSE_MAP && !NORMAL_MAP && !DISTORT && !FADE
#		define CLAMP_POSITIVE
#	elif LIGHTS == 1 && NORMAL_MAP && !DISTORT && FADE
#		define CLAMP_WITH_SATURATE
#		define RANGE_SQUARED
#	elif LIGHTS == 3 && NORMAL_MAP && !DISTORT && FADE
#		define CLAMP_BOUNDS
#	endif
#elif CONFIG_VERTEX_INPUT_TYPE == DECAL_VERTEX_INPUT_TYPE
#	if LIGHTS == 2 && NORMAL_MAP && DISTORT && !FADE
#		define CLAMP_WITH_SATURATE
#		define RANGE_SQUARED
#	endif
#elif CONFIG_VERTEX_INPUT_TYPE == GRASSMESH_VERTEX_INPUT_TYPE
#	if LIGHTS == 1 && NORMAL_MAP && DISTORT && !FADE
#		define CLAMP_BOUNDS
#		define RANGE_SQUARED
#		define SKIP_MATERIAL_FILL
#	elif LIGHTS == 3 && DIFFUSE_MAP && !NORMAL_MAP && !DISTORT && !FADE
#		define CLAMP_BOUNDS
#		define RANGE_SQUARED
#	elif LIGHTS == 3 && !DIFFUSE_MAP && !NORMAL_MAP && DISTORT && !FADE
#		define CLAMP_POSITIVE
#		define RANGE_SQUARED
#	endif
#elif CONFIG_VERTEX_INPUT_TYPE == POST_PROCESS_VERTEX_INPUT_TYPE
#	if LIGHTS == 3 && DIFFUSE_MAP && !NORMAL_MAP && !DISTORT && !FADE
#		define CLAMP_BOUNDS
#		define INITIAL_SHADOW
#		define INITIAL_ATTENUATION
#	elif LIGHTS == 3 && NORMAL_MAP && DISTORT && !FADE
#		define CLAMP_WITH_SATURATE
#	endif
#elif CONFIG_VERTEX_INPUT_TYPE == WIRES_VERTEX_INPUT_TYPE
#	if LIGHTS == 2 && DIFFUSE_MAP && NORMAL_MAP && DISTORT && FADE
#		define CLAMP_POSITIVE
#	endif
#endif
#undef QUALITY
#undef DIFFUSE_MAP
#undef NORMAL_MAP
#undef FADE
#undef DISTORT
#undef LIGHTS
#endif

#if defined(CLAMP_WITH_SATURATE)
#	define PIXEL_CLAMP(x) saturate(x)
#elif defined(CLAMP_BOUNDS)
#	define PIXEL_CLAMP(x) clamp(x, 0.f, 1.f)
#elif defined(CLAMP_POSITIVE)
#	define PIXEL_CLAMP(x) saturate(max(x, 0.f))
#else
#	define PIXEL_CLAMP(x) min(x, 1.f)
#endif
