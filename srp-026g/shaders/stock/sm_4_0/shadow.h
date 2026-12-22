// 0.26g: the cascades' matrices. The sun's shadow is drawn on the screen by sun_shadow.ps (its own
// filter); 0.10b's filters here are gone.

#ifndef	SHADOW_H
#define SHADOW_H

#include "common.h"

uniform float4x4	m_shadow0;
uniform float4x4	m_shadow1;
uniform float4x4	m_shadow2;
uniform float4x4	m_shadow3;

#endif
