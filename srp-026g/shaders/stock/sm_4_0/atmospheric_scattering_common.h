#ifndef ATMOSPHERIC_SCATTERING_COMMON_H_INCLUDED
#define ATMOSPHERIC_SCATTERING_COMMON_H_INCLUDED

// Both geometry fog passes include this file (their include records); what it held is not in their
// bytecode. The add pass's phase is put here.

// Cornette-Shanks: 3 (1 - g^2) / (2 (2 + g^2)) (1 + cos^2) / (1 + g^2 - 2 g cos)^1.5, without the 1/(4 pi).
float	mie_phase_function( float cos_angle, float g)
{
	float	g2				= g*g;
	return	1.5f*( ( 1.0f - g2)/( 2.0f + g2))*( 1.0f + cos_angle*cos_angle)/pow( abs( 1.0f + g2 - 2.0f*g*cos_angle), 1.5f);
}

#endif // #ifndef ATMOSPHERIC_SCATTERING_COMMON_H_INCLUDED
