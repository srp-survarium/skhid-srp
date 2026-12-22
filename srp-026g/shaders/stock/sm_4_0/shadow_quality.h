// 0.26g: the local lights' shadow filter by GLOBAL_SHADOWMAP_QUALITY: four taps one texel apart
// below 2, the 16-tap Poisson disc (spot_shadow.h) from 2.

#ifndef SHADERS_SM_4_0_SHADOW_QUALITY_H_INCLUDED
#define SHADERS_SM_4_0_SHADOW_QUALITY_H_INCLUDED

#if GLOBAL_SHADOWMAP_QUALITY >= 2
#	define LOCAL_SHADOW_KERNEL				poisson_disk
#	define LOCAL_SHADOW_KERNEL_SIZE		16
#else // #if GLOBAL_SHADOWMAP_QUALITY >= 2
#	define LOCAL_SHADOW_KERNEL				kernel_offset_4
#	define LOCAL_SHADOW_KERNEL_SIZE		4
#endif // #if GLOBAL_SHADOWMAP_QUALITY >= 2

#endif // #ifndef SHADERS_SM_4_0_SHADOW_QUALITY_H_INCLUDED
