////////////////////////////////////////////////////////////////////////////
//	Created		: 28.04.2012
//	Author		: Dmitriy Iassenev
//	Copyright (C) Vostok Games - 2012
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_GAMMA_CORRECTION_H_INCLUDED
#define SHADERS_SM_4_0_GAMMA_CORRECTION_H_INCLUDED

#include "debug.h"

// 0.21d: the encode raises the colour as it is (no abs)

static const float  gamma_value				= 2.4h;

half3 convert_to_linear_space( in half3 color )
{
	return	pow( ( ABS_TO_REMOVE_WARNING(color) + 0.055h ) / 1.055h, gamma_value );
}

half3 convert_from_linear_space( in half3 color )
{
	return	pow( color, 1.f/gamma_value ) * 1.055h - 0.055h;
}

half3 convert_from_linear_space( in half3 color, half gamma_correction_factor )
{
	return	pow( color, 1.f/(gamma_correction_factor*gamma_value) ) * 1.055h - 0.055h;
}

#endif // #ifndef SHADERS_SM_4_0_GAMMA_CORRECTION_H_INCLUDED