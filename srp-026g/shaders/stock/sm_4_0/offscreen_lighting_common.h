// 0.26g: the lighting of the particles drawn into the offscreen target (offscreen_particle_lighting.ps
// and its vertex shader): the probe's diffuse light, and up to CONFIG_LIGHT_TYPE lights read from
// light_parameters_buffer, five float4 a light: position (view space) and range; direction and
// attenuation power; colour and the spot's penumbra cosine; the umbra cosine, 1/(umbra - penumbra),
// the spot falloff and the intensity; the kind in .y (0 point, 1 spot, 4 the sun). Per vertex at
// particle quality 0, per pixel above.

#ifndef OFFSCREEN_LIGHTING_COMMON_H_INCLUDED
#define OFFSCREEN_LIGHTING_COMMON_H_INCLUDED

uniform int			num_lights;
uniform float4		probe_parameters0;
uniform float4		probe_parameters1;
uniform float4		probe_parameters2;
uniform float4		probe_parameters3;
uniform float4x4	world_to_outer_probe;
uniform float3		ambient_light_particle_multiplier;
uniform float		particle_screen_divider;
uniform float		solid_transparency;
uniform int			probe_geometry_type;

Texture2D			t_cascaded_shadow_map0;
Texture2D			t_cascaded_shadow_map1;
Texture2D			t_cascaded_shadow_map2;
Buffer<float4>		light_parameters_buffer;
TextureCube			t_probe_cubemap_diffuse;

#define OFFSCREEN_LIGHT_POINT		0
#define OFFSCREEN_LIGHT_SPOT		1
#define OFFSCREEN_LIGHT_SUN			4

#define OFFSCREEN_PARTICLE			( CONFIG_VERTEX_INPUT_TYPE == PARTICLE_VERTEX_INPUT_TYPE || CONFIG_VERTEX_INPUT_TYPE == PARTICLE_SUBUV_VERTEX_INPUT_TYPE )

// the size of a cascade's map at each shadow quality (the filters' steps)
#if GLOBAL_SHADOWMAP_QUALITY == 0
#	define OFFSCREEN_SHADOW_MAP_SIZE	512.f
#elif GLOBAL_SHADOWMAP_QUALITY >= 3
#	define OFFSCREEN_SHADOW_MAP_SIZE	2048.f
#else
#	define OFFSCREEN_SHADOW_MAP_SIZE	1024.f
#endif

struct offscreen_light
{
	float3	position;
	float	range;
	float3	direction;
	float	attenuation_power;
	float3	color;
	float	penumbra_half_angle_cosine;
	float	umbra_half_angle_cosine;
	float	inversed_umbra_minus_penumbra;
	float	falloff;
	float	intensity;
	float4	kind;
};

offscreen_light read_offscreen_light	( int index )
{
	offscreen_light	light;
	float4 p0		= light_parameters_buffer.Load( index*5 + 0 );
	float4 p1		= light_parameters_buffer.Load( index*5 + 1 );
	float4 p2		= light_parameters_buffer.Load( index*5 + 2 );
	float4 p3		= light_parameters_buffer.Load( index*5 + 3 );
	float4 p4		= light_parameters_buffer.Load( index*5 + 4 );
	light.position						= p0.xyz;
	light.range							= p0.w;
	light.direction						= p1.xyz;
	light.attenuation_power				= p1.w;
	light.color							= p2.xyz;
	light.penumbra_half_angle_cosine	= p2.w;
	light.umbra_half_angle_cosine		= p3.x;
	light.inversed_umbra_minus_penumbra	= p3.y;
	light.falloff						= p3.z;
	light.intensity						= p3.w;
	light.kind							= p4;
	return			light;
}

float3 rgbm			( float4 c )
{
	c				*= c;
	return			c.rgb/c.a;
}

// the probe's diffuse light toward a view-space normal
float3 offscreen_ambient	( float3 normal )
{
	float3 direction	= mul( (float3x3)m_V2W, normal );
	return				rgbm( t_probe_cubemap_diffuse.SampleLevel( s_material1, direction, 0 ) )*probe_parameters1.x*ambient_light_particle_multiplier;
}

float offscreen_attenuation	( offscreen_light light, float square_distance )
{
	return	pow( max( 1.0f - min( square_distance/( light.range*light.range ), 1.0f ), 0.001f ), light.attenuation_power );
}

float offscreen_spot_factor	( offscreen_light light, float3 position )
{
	float current_angle_cosine	= dot( normalize( position - light.position ), light.direction );
	return
		current_angle_cosine >= light.umbra_half_angle_cosine ?
			1.f :
			pow(
					max( current_angle_cosine - light.penumbra_half_angle_cosine, 0.f )
					*
					ABS_TO_REMOVE_WARNING( light.inversed_umbra_minus_penumbra ),
				light.falloff
			);
}


// a view-space position in each cascade's map
void offscreen_cascade_coordinates	( float3 position, out float3 tc0, out float3 tc1, out float3 tc2, out float3 tc3 )
{
	float4 shadow_position	= float4( position, 1.f );
	float4 projected0		= mul( m_shadow0, shadow_position );
	float4 projected1		= mul( m_shadow1, shadow_position );
	float4 projected2		= mul( m_shadow2, shadow_position );
	float4 projected3		= mul( m_shadow3, shadow_position );
	tc0						= projected0.xyz/projected0.w;
	tc1						= projected1.xyz/projected1.w;
	tc2						= projected2.xyz/projected2.w;
	tc3						= projected3.xyz/projected3.w;
}

bool inside_cascade	( float3 tc )
{
	return	tc.x >= 0.f && tc.x <= 1.f && tc.y >= 0.f && tc.y <= 1.f && tc.z >= 0.f && tc.z <= 1.f;
}

// the cascade of a view-space position: 0 to 3, 4 past them
float offscreen_cascade	( float3 position )
{
	float3 tc0, tc1, tc2, tc3;
	offscreen_cascade_coordinates( position, tc0, tc1, tc2, tc3 );
	float cascade;
	[branch]
	if ( inside_cascade( tc0 ) )
		cascade		= 0.f;
	else
		cascade		= inside_cascade( tc1 ) ? 1.f : inside_cascade( tc2 ) ? 2.f : inside_cascade( tc3 ) ? 3.f : 4.f;
	return			cascade;
}

// 3 x 3 taps three texels apart
float offscreen_vertex_cascade_shadow	( Texture2D shadow_map, float3 tc )
{
	float shadow	= 0.f;
	for ( int i = -1; i <= 1; ++i )
		for ( int j = -1; j <= 1; ++j )
			shadow	+= shadow_map.SampleCmpLevelZero( s_shmap, tc.xy + float2( i, j )*( 3.f/OFFSCREEN_SHADOW_MAP_SIZE ), tc.z ).x;
	return			shadow/9.f;
}

float offscreen_vertex_sun_shadow	( float cascade, float3 tc0, float3 tc1, float3 tc2 )
{
	float shadow;
	if ( cascade == 0.f )
		shadow	= offscreen_vertex_cascade_shadow( t_cascaded_shadow_map0, tc0 );
	else if ( cascade == 1.f )
		shadow	= offscreen_vertex_cascade_shadow( t_cascaded_shadow_map1, tc1 );
	else if ( cascade == 2.f )
		shadow	= offscreen_vertex_cascade_shadow( t_cascaded_shadow_map2, tc2 );
	else
		shadow	= 1.f;
	return		shadow;
}

// n.l wrapped over the whole sphere into [0, 0.5], less its Schlick reflection (f0 0)
float offscreen_wrapped_diffuse	( float3 light_direction, float3 normal )
{
	float n_dot_l	= saturate( ( dot( light_direction, normal ) + 1.f )*0.25f );
	return			n_dot_l*( 1.f - pow5( 1.f - n_dot_l ) );
}

// the lights at a vertex (view space), shadowed, and the probe's light
float3 offscreen_vertex_lighting	( float3 position, float3 world_normal )
{
	float3 tc0, tc1, tc2, tc3;
	offscreen_cascade_coordinates( position, tc0, tc1, tc2, tc3 );
	float cascade	= offscreen_cascade( position );
	float3 normal	= mul( (float3x3)m_V, world_normal );
	float3 lighting	= 0.f;
	for ( int i = 0; i < CONFIG_LIGHT_TYPE; ++i )
	{
		offscreen_light light	= read_offscreen_light( i );
		float attenuation;
		float shadow;
		float diffuse;
		if ( light.kind.y == OFFSCREEN_LIGHT_POINT )
		{
			float3 to_light			= light.position - position;
			float square_distance	= dot( to_light, to_light );
			float3 light_direction	= to_light/sqrt( square_distance );
			attenuation				= offscreen_attenuation( light, square_distance );
			diffuse					= offscreen_wrapped_diffuse( light_direction, normal )*attenuation;
			shadow					= 1.f;
		}
		else if ( light.kind.y == OFFSCREEN_LIGHT_SPOT )
		{
			float3 to_light			= light.position - position;
			float square_distance	= dot( to_light, to_light );
			float3 light_direction	= to_light/sqrt( square_distance );
			attenuation				= offscreen_attenuation( light, square_distance );
			diffuse					= offscreen_wrapped_diffuse( light_direction, normal )*attenuation;
			float spot				= offscreen_spot_factor( light, position );
			attenuation				*= spot;
			diffuse					*= spot;
			shadow					= 1.f;
		}
		else
		{
			if ( light.kind.y == OFFSCREEN_LIGHT_SUN )
			{
				diffuse				= offscreen_wrapped_diffuse( -light.direction, normal );
				shadow				= offscreen_vertex_sun_shadow( cascade, tc0, tc1, tc2 );
			}
			else
			{
				shadow				= 1.f;
				diffuse				= 0.f;
			}
			attenuation				= 1.f;
		}
		lighting				+= shadow*( light.color*light.intensity*diffuse + max( dot( normal, normalize( position - light.position ) ), 0.f )*0.25f*light.color*light.intensity*attenuation );
	}
	return			lighting + offscreen_ambient( normal )*0.25f;
}

#endif // #ifndef OFFSCREEN_LIGHTING_COMMON_H_INCLUDED
