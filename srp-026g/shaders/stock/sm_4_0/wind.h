////////////////////////////////////////////////////////////////////////////
//	Wind motion of static meshes (CONFIG_WIND_MOTION)
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_WIND_H_INCLUDED
#define SHADERS_SM_4_0_WIND_H_INCLUDED

// the whole object sways: the farther up and out a vertex is, the farther it goes
#if SRP_MOTION_DATA
// the wind (xyz) and scene_time (w) both functions below take: this frame's, or the frame
// before's for the motion pass
void add_base_wind_motion_at(in float4 wind, in float3 local_position, in float3 object_position, inout float3 position)
{
	float dist  				= length(local_position) * local_position.y * wind.z * 0.00035625f;

	const float period			= 0.25f;
	float time					= wind.w + wind.w;

	float s						= sin(time + object_position.x * period);
	float c						= cos(time + object_position.z * period);

	position.x 					+= dist * s;
	position.z 					+= dist * c;
}
#endif

void add_base_wind_motion(in float3 local_position, in float3 object_position, inout float3 position)
{
	float dist  				= length(local_position) * local_position.y * wind_info_parameters.z * 0.00035625f;

	const float period			= 0.25f;
	float time					= scene_time + scene_time;

	float s						= sin(time + object_position.x * period);
	float c						= cos(time + object_position.z * period);

	position.x 					+= dist * s;
	position.z 					+= dist * c;
}

float4 triangle_wave(float4 x)
{
	return abs(frac(x + 0.5f) * 2.f - 1.f);
}

// leaves and branches flutter: the vertex colour weighs the edges (r), the phase (g) and the branch (b)
#if SRP_MOTION_DATA
void add_detailed_bending_at(in float4 wind, in float3 normal, in float4 color, inout float3 position)
{
	float object_phase			= dot(position, 0.25f);
	float branch_phase			= object_phase + color.g;
	float vertex_phase			= dot(position, branch_phase);

	float4 waves				= (frac((float2(vertex_phase, branch_phase).xxyy + wind.w) * float4(1.975f, 0.793f, 0.375f, 0.193f)) * 2.f - 1.f);
	waves						= triangle_wave(waves * (detailed_bending_parameters.x * 3.f) * (wind.z * 0.05f));

	float2 waves_sum			= waves.xz + waves.yw;

	float edge_attenuation		= color.r * detailed_bending_parameters.y;
	float branch_attenuation	= (1.f - color.b) * detailed_bending_parameters.z;

	position					+= waves_sum.xyx * float3(edge_attenuation * normal.x, branch_attenuation, edge_attenuation * normal.z);
}
#endif

void add_detailed_bending(in float3 normal, in float4 color, inout float3 position)
{
	float object_phase			= dot(position, 0.25f);
	float branch_phase			= object_phase + color.g;
	float vertex_phase			= dot(position, branch_phase);

	float4 waves				= (frac((float2(vertex_phase, branch_phase).xxyy + scene_time) * float4(1.975f, 0.793f, 0.375f, 0.193f)) * 2.f - 1.f);
	waves						= triangle_wave(waves * (detailed_bending_parameters.x * 3.f) * (wind_info_parameters.z * 0.05f));

	float2 waves_sum			= waves.xz + waves.yw;

	float edge_attenuation		= color.r * detailed_bending_parameters.y;
	float branch_attenuation	= (1.f - color.b) * detailed_bending_parameters.z;

	position					+= waves_sum.xyx * float3(edge_attenuation * normal.x, branch_attenuation, edge_attenuation * normal.z);
}

#endif // #ifndef SHADERS_SM_4_0_WIND_H_INCLUDED
