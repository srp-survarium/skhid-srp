// The local lights' shadow filter by GLOBAL_SHADOWMAP_QUALITY: the 16-tap Poisson disc (spot_shadow.h)
// at 2 and 3, four taps one texel apart otherwise. The same version as 0.26g's (the include records'
// mtime); 0.21d also compiles quality -1 (shading quality 3 with shadows off), which takes the four
// taps: fxc's preprocessor reads that -1 as unsigned, so the test names 2 and 3.

#ifndef SHADERS_SM_4_0_SHADOW_QUALITY_H_INCLUDED
#define SHADERS_SM_4_0_SHADOW_QUALITY_H_INCLUDED

#if GLOBAL_SHADOWMAP_QUALITY == 2 || GLOBAL_SHADOWMAP_QUALITY == 3
#	define LOCAL_SHADOW_KERNEL				poisson_disk
#	define LOCAL_SHADOW_KERNEL_SIZE		16
#else // #if GLOBAL_SHADOWMAP_QUALITY == 2 || GLOBAL_SHADOWMAP_QUALITY == 3
#	define LOCAL_SHADOW_KERNEL				kernel_offset_4
#	define LOCAL_SHADOW_KERNEL_SIZE		4
#endif // #if GLOBAL_SHADOWMAP_QUALITY == 2 || GLOBAL_SHADOWMAP_QUALITY == 3

#endif // #ifndef SHADERS_SM_4_0_SHADOW_QUALITY_H_INCLUDED
