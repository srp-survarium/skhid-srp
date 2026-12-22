#include "common.h"

struct v_in
{
	float3	position	: POSITION;
	float	temp		: TempFloat;
	uint	instance	: SV_InstanceID;
};

float4 main( v_in I, out float3 light_color : LightColor, out float light_range : LightRange, out float3 light_position : LightPosition ) : SV_Position
{
	light_color			= 0;
	light_range			= 0;
	light_position		= 0;

	return	0;
}
