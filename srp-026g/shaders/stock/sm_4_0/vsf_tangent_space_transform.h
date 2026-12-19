#ifndef	VSF_TANGENT_SPACE_TRANSFORM_H
#define VSF_TANGENT_SPACE_TRANSFORM_H

// the basis goes through the world-view rotation with its columns normalized: a scale of the model does
// not reach the normals
void vsf_tangent_space_transform( float3x3 world_view, float3 normal, float3 tangent, float3 bitangent, out float3 tbn_x, out float3 tbn_y, out float3 tbn_z)
{
	float3x3 rotation	= float3x3(
							normalize(float3(world_view[0][0], world_view[1][0], world_view[2][0])),
							normalize(float3(world_view[0][1], world_view[1][1], world_view[2][1])),
							normalize(float3(world_view[0][2], world_view[1][2], world_view[2][2])));

	float3x3 TBN 		= transpose( mul( float3x3(tangent.xyz, bitangent, normal.xyz), rotation ) );

	tbn_x 	 = TBN[0];
	tbn_y 	 = TBN[1];
	tbn_z 	 = TBN[2];
}

void vsf_tangent_space_transform( float3 normal, float3 tangent, float3 bitangent, out float3 tbn_x, out float3 tbn_y, out float3 tbn_z)
{
	vsf_tangent_space_transform	( (float3x3)m_WV, normal, tangent, bitangent, tbn_x, tbn_y, tbn_z );
}

#endif // VSF_TANGENT_SPACE_TRANSFORM_H
