// The fog volumes of exe patch 590 (fog_volumes.rs; docs/notes/fog-volumes.md): the fog of one screen
// pixel's ray through every volume of the frame, once, lit by the sun through its shadow maps.
//
// A volume is a box. Its fog is whole up to a height and thins out from there to the box's top, and to
// its sides; where it thins out, moving swirls take it apart, so it has no flat top and no line on what
// stands in it. The ray is walked from where it enters the fog in steps that grow, and the walk ends
// where nothing behind can be seen: thick fog costs less than thin.
#ifndef FOG_VOLUME_H
#define FOG_VOLUME_H

cbuffer static_globals
{
	float4x4	m_P;
	float4x4	m_VP;
	float3x4	m_V;
	float3x4	m_V2W;
	float4		screen_res;
	float4		atmosphere_parameters0;
	float4		atmosphere_parameters1;
	float4		atmosphere_parameters2;
	float4		atmosphere_parameters3;
	float4		near_far_invn_invf;
	float3		eye_position;
	float3		eye_direction;
	float3		to_sun_direction;
	float3		to_sun_direction_view_space;
	float3		sun_color;
	float		cascaded_shadow_map_pixel_size;
	float		scene_time;
}

#define FOG_VOLUMES 8

uniform float3		s_eye_ray_corner;
uniform float4x4	m_shadow0;
uniform float4x4	m_shadow1;
uniform float4x4	m_shadow2;
uniform float4x4	m_shadow3;
// x: the volumes; y: the sun's cascades, 0, 3 or 4; z: the greatest extinction of the volumes
uniform float4		srp_fog_frame;
// the box's low corner; the fog's extinction a metre
uniform float4		srp_fog_low[FOG_VOLUMES];
// its high corner; the height the fog is whole up to
uniform float4		srp_fog_high[FOG_VOLUMES];
// what it scatters of the sun's light; the metres it thins out over at the sides
uniform float4		srp_fog_sun[FOG_VOLUMES];
// its light in the shade; swirls a metre
uniform float4		srp_fog_shade[FOG_VOLUMES];
// how far the swirls have drifted, in swirls
uniform float4		srp_fog_drift[FOG_VOLUMES];

SamplerComparisonState	s_shmap;
uniform sampler		s_rtlinear;

Texture2D			t_position;
Texture2D			t_fog_shape;
Texture2D			t_cascaded_shadow_map0;
Texture2D			t_cascaded_shadow_map1;
Texture2D			t_cascaded_shadow_map2;
Texture2D			t_cascaded_shadow_map3;

#ifdef SRP_EXE_SLOTS
// The glass layer (patch 447): the stage draws twice then, the fog behind the panes and the fog before
// them. The exe binds these by slot; the reflection the engine reads names none of them (fog_volume_pack.py).
Texture2D			srp_glass_rule		: register( t122 );	// .z: what no pane covers is drawn; .w: glass is in the frame
Texture2D			srp_glass_nearest	: register( t123 );	// .x the view depth of the pixel's pane
Texture2D			srp_glass_pane		: register( t124 );	// .a the opacity of the pixel's pane, 0 without one
#endif

// The part of a pixel's ray whose fog this draw is: from x to y, in view depth; nothing where y <= x.
float2 fog_span( int2 pixel )
{
	float2	span	= float2( 0.f, t_position.Load( int3( pixel, 0 ) ).x );
#ifdef SRP_EXE_SLOTS
	float4	rule	= srp_glass_rule.Load( int3( 0, 0, 0 ) );
	[branch] if ( rule.w != 0.f )
	{
		if ( srp_glass_pane.Load( int3( pixel, 0 ) ).a > 0.f )
		{
			float	pane	= min( srp_glass_nearest.Load( int3( pixel, 0 ) ).x, span.y );
			if ( rule.z != 0.f )
				span.y	= pane;
			else
				span.x	= pane;
		}
		else if ( rule.z == 0.f )
			span.y		= 0.f;
	}
#endif
	return span;
}

// The swirls: a volume of 64 x 64 x 64 that repeats, two fields of it (x the large shapes, y the small),
// its slices in an 8 x 8 atlas of 66 x 66 with a border, each texel its own slice's two fields and the
// next slice's: one read is all eight corners of both.
float2 fog_shape( float3 at )
{
	at				= frac( at )*64.f;
	float	slice	= floor( at.z );
	float2	tile	= float2( fmod( slice, 8.f ), floor( slice*0.125f ) );
	float4	corners	= t_fog_shape.SampleLevel( s_rtlinear, ( tile*66.f + 1.f + at.xy )/528.f, 0 );
	return lerp( corners.xy, corners.zw, at.z - slice );
}

// A place in a volume's swirls.
float3 fog_swirl( int volume, float3 at )
{
	return at*srp_fog_shade[volume].w + srp_fog_drift[volume].xyz;
}

// The volume's fog at a place: x its part of the whole fog's extinction, y its shape there (0 to 1, half of
// it 0.5), z how far in from where it begins.
float3 fog_there( int volume, float3 at )
{
	float3	low		= srp_fog_low[volume].xyz;
	float4	high	= srp_fog_high[volume];
	float2	side	= min( at.xz - low.xz, high.xz - at.xz );
	float	body	= saturate( min( side.x, side.y )/srp_fog_sun[volume].w )
					* saturate( ( high.y - at.y )/( high.y - high.w ) );
	float3	there	= 0.f;
	[branch] if ( body > 0.f && at.y > low.y )
	{
		float3	swirl	= fog_swirl( volume, at );
		float2	large	= fog_shape( swirl );
		float2	small	= fog_shape( swirl.zxy*3.f + float3( large.y, -large.x, large.x )*0.35f - srp_fog_drift[volume].yzx*5.f );
		float	shape	= large.x*0.55f + small.x*0.25f + small.y*0.2f;
		float	inward	= max( ( shape - 1.f + body )*3.5f, 0.f );
		there			= float3( saturate( inward )*( 0.35f + 1.3f*shape ), shape, inward );
	}
	return there;
}

bool fog_inside( float3 at )
{
	return all( at > 0.002f ) && all( at < 0.998f );
}

// A ray in the four cascades' maps: where it begins and what a metre of view depth adds.
struct sun_ray
{
	float3	at0, by0, at1, by1, at2, by2, at3, by3;
};

sun_ray fog_sun_ray( float3 view )
{
	sun_ray	ray;
#define ALONG( n ) { float4 from = mul( m_shadow##n, float4( 0.f, 0.f, 0.f, 1.f ) ); ray.at##n = from.xyz; ray.by##n = mul( m_shadow##n, float4( view, 0.f ) ).xyz; }
	ALONG( 0 ) ALONG( 1 ) ALONG( 2 ) ALONG( 3 )
#undef ALONG
	return ray;
}

// Whether the sun reaches the ray at a view depth: one read of the nearest cascade that has the place.
float fog_sunlit( sun_ray ray, float depth )
{
	float3	at0		= ray.at0 + ray.by0*depth;
	float3	at1		= ray.at1 + ray.by1*depth;
	float3	at2		= ray.at2 + ray.by2*depth;
	float3	at3		= ray.at3 + ray.by3*depth;
	float	lit		= 1.f;
	[branch] if ( srp_fog_frame.y > 0.f )
	{
		[branch] if ( fog_inside( at0 ) )
			lit		= t_cascaded_shadow_map0.SampleCmpLevelZero( s_shmap, at0.xy, at0.z - 0.0002f );
		else if ( fog_inside( at1 ) )
			lit		= t_cascaded_shadow_map1.SampleCmpLevelZero( s_shmap, at1.xy, at1.z - 0.0003f );
		else if ( fog_inside( at2 ) )
			lit		= t_cascaded_shadow_map2.SampleCmpLevelZero( s_shmap, at2.xy, at2.z - 0.0006f );
		else if ( srp_fog_frame.y > 3.f && fog_inside( at3 ) )
			lit		= t_cascaded_shadow_map3.SampleCmpLevelZero( s_shmap, at3.xy, at3.z - 0.0012f );
	}
	return lit;
}

struct fog
{
	float3	light;	// what the fog sends to the eye
	float	clear;	// what it lets through of what is behind it
	float	end;	// the view depth past which nothing changes the two
};

#define FOG_STEPS 20
// Less than this of what is behind is nothing.
#define FOG_NOTHING 0.03f

// `start`: the part of a first step this pixel begins with, so that four neighbours see four places.
fog fog_of( float2 uv, float2 span, float start )
{
	fog		result;
	result.light	= 0.f;
	result.clear	= 1.f;
	result.end		= 0.f;

	float3	view	= float3( ( 1.f - uv*2.f )*s_eye_ray_corner.xy/s_eye_ray_corner.z, 1.f );
	float3	way		= mul( (float3x3)m_V2W, view );
	float	metres	= length( way );
	float3	inverse	= 1.f/( abs( way ) < 0.00001f ? 0.00001f : way );
	int		volumes	= (int)srp_fog_frame.x;

	float	from	= span.y;
	float	to		= span.x;
	for ( int i = 0; i < volumes; ++i )
	{
		float3	a		= ( srp_fog_low[i].xyz - eye_position )*inverse;
		float3	b		= ( srp_fog_high[i].xyz - eye_position )*inverse;
		float3	enter	= min( a, b );
		float3	leave	= max( a, b );
		float	first	= max( max( enter.x, enter.y ), max( enter.z, span.x ) );
		float	last	= min( min( leave.x, leave.y ), min( leave.z, span.y ) );
		if ( first < last )
		{
			from		= min( from, first );
			to			= max( to, last );
		}
	}

	[branch] if ( from < to )
	{
		result.end		= to;
		// Steps of 0.35 m that grow: 20 of them are 65 m; what is left is the last one's.
		float	at		= from;
		float	stride	= 0.35f/metres;
		// Fog sends light on more than back: it is brighter toward the sun.
		float3	sunlight	= sun_color*( 1.f + 3.8f*saturate( dot( way, to_sun_direction )/metres ) );
		sun_ray	sun			= fog_sun_ray( view );
		[loop] for ( int n = 0; n < FOG_STEPS && at < to; ++n )
		{
			float	next	= n == FOG_STEPS - 1 ? to : min( at + stride*( n == 0 ? start : 1.f ), to );
			float	middle	= ( at + next )*0.5f;
			float3	place	= eye_position + way*middle;
			// Thinner before the eye: who stands in it sees some metres.
			float	reach	= ( next - at )*metres*( 0.3f + 0.7f*smoothstep( 0.f, 8.f, middle*metres ) );
			float	quarter	= ( next - at )*0.25f;
			float	lit		= 0.f;
			bool	asked	= false;
			float	thick	= 0.f;
			float3	light	= 0.f;
			for ( int v = 0; v < volumes; ++v )
			{
				float3	there	= fog_there( v, place );
				[branch] if ( there.x > 0.f )
				{
					float	much	= there.x*srp_fog_low[v].w;
					float3	its		= srp_fog_shade[v].rgb*( 1.7f - 1.4f*there.y );
					[branch] if ( !asked )
						lit			= 0.5f*( fog_sunlit( sun, middle - quarter ) + fog_sunlit( sun, middle + quarter ) );
					asked			= true;
					[branch] if ( lit > 0.f )
					{
						// What of the sun the fog itself has let come this far: less farther in, and behind a thick swirl.
						float	before	= fog_shape( fog_swirl( v, place + to_sun_direction*1.2f ) ).x;
						its				+= srp_fog_sun[v].rgb*sunlight*( lit*exp2( -0.35f*there.z )*( 1.7f - 1.4f*before ) );
					}
					thick	+= much;
					light	+= much*its;
				}
			}
			[branch] if ( thick > 0.f )
			{
				float	through	= exp( -thick*reach );
				result.light	+= result.clear*( 1.f - through )*light/thick;
				result.clear	*= through;
				if ( result.clear < FOG_NOTHING )
				{
					result.end	= next;
					break;
				}
			}
			at			= next;
			stride		*= 1.2f;
		}
		// What is left of it is let go evenly, so the end of the walk is no edge.
		float	clear	= saturate( ( result.clear - FOG_NOTHING )/( 1.f - FOG_NOTHING ) );
		result.light	*= ( 1.f - clear )/max( 1.f - result.clear, 0.0001f );
		result.clear	= clear;
	}
	return result;
}

#endif // #ifndef FOG_VOLUME_H
