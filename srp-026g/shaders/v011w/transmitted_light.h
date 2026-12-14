// 0.11e translucency.ps. Both directions point away from their sources.
// Keep the signed backlighting term until all contributions have been added.
float4 transmitted_light( float3 normal, float3 view_ray, float3 direction,
						  float3 sun, float transmission, float attenuation )
{
	float3	light	= sun*dot( normal, direction )*attenuation*transmission + (0.1f*transmission)*sun;
	float	forward	= saturate( dot( -view_ray, direction ) );
	light			+= sun*(forward*(forward*forward))*(transmission*attenuation);
	float3	world	= mul( (float3x3)m_V2W, normal );
	float	up		= world.y*rsqrt( dot( world, world ) );
	return float4( light, 0.f ) + (saturate( -up )*transmission*(-up*eye_direction.y))*0.5f;
}
