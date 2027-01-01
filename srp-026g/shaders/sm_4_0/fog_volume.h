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
// x: the volumes; y: the sun's cascades, 0, 3 or 4; z: the greatest extinction of the volumes; w: the strength of
// the probe's light
uniform float4		srp_fog_frame;
// the box's low corner; the fog's extinction a metre
uniform float4		srp_fog_low[FOG_VOLUMES];
// its high corner; the height the fog is whole up to
uniform float4		srp_fog_high[FOG_VOLUMES];
// what it scatters of the sun's light; the metres it thins out over at the sides
uniform float4		srp_fog_sun[FOG_VOLUMES];
// what it scatters of the probe's light; swirls a metre
uniform float4		srp_fog_shade[FOG_VOLUMES];
// how far the swirls have drifted, in swirls
uniform float4		srp_fog_drift[FOG_VOLUMES];

#define CLOUDS 15
// The smoke grenades' clouds: where they lie; w 0 past the last, 2 where what is behind them is drawn, else 1.
uniform float4		srp_fog_clouds[CLOUDS];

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
// The diffuse light of the probe the volumes stand in, RGBM.
TextureCube			srp_fog_probe		: register( t118 );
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
// it 0.5), z how far in from where it begins. `near`: how much of the small swirls
// is there, 0 to 1.
float3 fog_there( int volume, float3 at, float near )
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
		float2	small	= large.x;
		[branch] if ( near > 0.f )
			small		= lerp( small, fog_shape( swirl.zxy*3.f + float3( large.y, -large.x, large.x )*0.35f - srp_fog_drift[volume].yzx*5.f ), near );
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

// How much of a step the sun reaches: of the nearest cascade that has its middle, two reads half a step apart, or
// where it is not `near` one. `phase`: where in its half of the step a read lies, 0 to 1; the neighbours read
// at their own places, so their mean has read all of the step.
float fog_sunlit( sun_ray ray, float from, float to, bool near, float phase )
{
	float	middle	= ( from + to )*0.5f;
	float	first	= lerp( from, to, near ? phase*0.5f : phase );
	float	lit		= 1.f;
#define CASCADE( n, bias ) \
		float3	at		= ray.at##n + ray.by##n*first; \
		lit		= t_cascaded_shadow_map##n.SampleCmpLevelZero( s_shmap, at.xy, at.z - bias ); \
		[branch] if ( near ) \
		{ \
			at	+= ray.by##n*( ( to - from )*0.5f ); \
			lit	= 0.5f*( lit + t_cascaded_shadow_map##n.SampleCmpLevelZero( s_shmap, at.xy, at.z - bias ) ); \
		}
	[branch] if ( srp_fog_frame.y > 0.f )
	{
		[branch] if ( fog_inside( ray.at0 + ray.by0*middle ) )
		{
			CASCADE( 0, 0.0002f )
		}
		else
		{
			[branch] if ( fog_inside( ray.at1 + ray.by1*middle ) )
			{
				CASCADE( 1, 0.0003f )
			}
			else
			{
				[branch] if ( fog_inside( ray.at2 + ray.by2*middle ) )
				{
					CASCADE( 2, 0.0006f )
				}
				else
				{
					[branch] if ( srp_fog_frame.y > 3.f && fog_inside( ray.at3 + ray.by3*middle ) )
					{
						CASCADE( 3, 0.0012f )
					}
				}
			}
		}
	}
#undef CASCADE
	return lit;
}

struct fog
{
	float3	light;	// what the fog sends to the eye
	float	clear;	// what it lets through of what is behind it
	float	end;	// the view depth past which nothing changes the two
};

// Less than this of what is behind is nothing.
#define FOG_NOTHING 0.08f

// The probe's light from the four sides, their mean: the smoke cards, which face the eye, had it from there.
float3 fog_ambient()
{
#ifdef SRP_EXE_SLOTS
	float3	sum		= 0.f;
	[unroll] for ( int i = 0; i < 4; ++i )
	{
		float	side	= i & 1 ? 1.f : -1.f;
		float4	light	= srp_fog_probe.SampleLevel( s_rtlinear, i < 2 ? float3( side, 0.f, 0.f ) : float3( 0.f, 0.f, side ), 0 );
		light			*= light;
		sum				+= light.rgb/max( light.a, 0.0001f );
	}
	return sum*0.25f*srp_fog_frame.w;
#else
	return 0.f;
#endif
}

// The part of a ray that is in the volumes' boxes, in view depth; nothing where y <= x.
float2 fog_reach( float3 way, float2 span )
{
	float3	inverse	= 1.f/( abs( way ) < 0.00001f ? 0.00001f : way );
	float2	reach	= span.yx;
	for ( int i = 0; i < (int)srp_fog_frame.x; ++i )
	{
		float3	a		= ( srp_fog_low[i].xyz - eye_position )*inverse;
		float3	b		= ( srp_fog_high[i].xyz - eye_position )*inverse;
		float3	enter	= min( a, b );
		float3	leave	= max( a, b );
		float	begin	= max( max( enter.x, enter.y ), max( enter.z, span.x ) );
		float	finish	= min( min( leave.x, leave.y ), min( leave.z, span.y ) );
		if ( begin < finish )
			reach		= float2( min( reach.x, begin ), max( reach.y, finish ) );
	}
	return reach;
}

// A pixel's ray in the view, its depth 1.
float3 fog_view( float2 uv )
{
	return float3( ( 1.f - uv*2.f )*s_eye_ray_corner.xy/s_eye_ray_corner.z, 1.f );
}

// The view depth of the middle of the nearest cloud on a ray, 0 without one. A cloud's cards reach 10 m around it and
// 6 m up (smoke_pattern.rs).
float cloud_middle( float3 way )
{
	const float3	scale	= float3( 0.1f, 0.25f, 0.1f );
	float3	along	= way*scale;
	float	a		= dot( along, along );
	float	nearest	= 0.f;
	[loop] for ( int i = 0; i < CLOUDS && srp_fog_clouds[i].w > 0.f; ++i )
	{
		float3	from	= ( eye_position - srp_fog_clouds[i].xyz - float3( 0.f, 2.f, 0.f ) )*scale;
		float	b		= dot( from, along );
		float	inner	= b*b - a*( dot( from, from ) - 1.f );
		if ( inner > 0.f )
		{
			float	root	= sqrt( inner );
			float	middle	= ( max( -b - root, 0.f ) + root - b )*0.5f/a;
			if ( root > b && ( nearest == 0.f || middle < nearest ) )
				nearest		= middle;
		}
	}
	return nearest;
}

// The smoke of a grenade is a particle, drawn over the scene before the fog. The fog behind it must not lie over it:
// someone between the two would show as a hole in the smoke. So while there is a cloud the fog is drawn twice, each
// ray's fog cut in two at the middle of the nearest cloud on it: what is behind before the particles, the rest
// after them. The part of `span` that is this draw's; nothing where y <= x.
float2 fog_side( float2 uv, float2 span )
{
	[branch] if ( srp_fog_clouds[0].w > 0.f )
	{
		bool	behind	= srp_fog_clouds[0].w > 1.f;
		float3	way		= mul( (float3x3)m_V2W, fog_view( uv ) );
		float	split	= cloud_middle( way );
		float2	reach	= fog_reach( way, span );
		if ( split > reach.x && split < reach.y )
			span	= behind ? float2( split, span.y ) : float2( span.x, split );
		else if ( behind != ( split > 0.f && split <= reach.x ) )
			span	= 0.f;
	}
	return span;
}

// The walk goes in steps of `first` metres that grow by `more`, at most `steps`; what is left then is the last
// one's. `start`: the part of a first step this pixel begins with, so that the neighbours see their own places;
// and where in each step it reads the sun's shadow (fog_sunlit): the later steps are longer than the first, and at
// one place in each a shaft of sun narrower than a step was read by all of them or by none, which showed as bands.
// Without `fine` the swirls are the large ones alone and have no light and dark side: for an edge's few pixels.
fog fog_of( float2 uv, float2 span, float start, const float first, const float more, const int steps, bool fine )
{
	fog		result;
	result.light	= 0.f;
	result.clear	= 1.f;
	result.end		= 0.f;

	float3	view	= fog_view( uv );
	float3	way		= mul( (float3x3)m_V2W, view );
	float	metres	= length( way );
	int		volumes	= (int)srp_fog_frame.x;
	// The boxes on the ray however far it goes: a ray that ends before them has seen none of their fog, and one that
	// goes on would (so its end is where nothing has changed up to, not where nothing changes past).
	float2	reach	= fog_reach( way, float2( span.x, 60000.f ) );
	float	from	= reach.x;
	float	to		= min( reach.y, span.y );
	if ( reach.x < reach.y )
		result.end		= span.y;

	[branch] if ( from < to )
	{
		result.end		= to;
		float	at			= from;
		float	stride		= first/metres;
		// Fog sends light on more than back: it is brighter toward the sun.
		float3	sunlight	= sun_color*( 1.f + 3.8f*saturate( dot( way, to_sun_direction )/metres ) );
		float3	ambient		= fog_ambient();
		sun_ray	sun			= fog_sun_ray( view );
		[loop] for ( int n = 0; n < steps && at < to; ++n )
		{
			float	next	= n == steps - 1 ? to : min( at + stride*( n == 0 ? start : 1.f ), to );
			float	middle	= ( at + next )*0.5f;
			float3	place	= eye_position + way*middle;
			// Thinner right before the eye: who stands in it sees the light around them.
			float	passed	= ( next - at )*metres*smoothstep( 0.f, 1.9f, middle*metres );
			float	thick	= 0.f;
			float3	light	= 0.f;
			float	lit		= -1.f;
			// Where little of it shows the small things go, by and by.
			float	near	= fine ? saturate( result.clear*4.f - 1.5f ) : 0.f;
			for ( int v = 0; v < volumes; ++v )
			{
				float3	there	= fog_there( v, place, near );
				[branch] if ( there.x > 0.f )
				{
					[branch] if ( lit < 0.f )
						lit			= fog_sunlit( sun, at, next, near > 0.f, start );
					// What of the light the fog itself has let come this far: the less, the thicker the swirl on its
					// way, from the sun or in the shade from above.
					float3	toward	= lerp( float3( 0.f, 1.2f, 0.f ), to_sun_direction*1.2f, saturate( lit*2.f ) );
					float	relief	= 1.f;
					[branch] if ( near > 0.f )
						relief		= lerp( 1.f, 1.7f - 1.4f*fog_shape( fog_swirl( v, place + toward ) ).x, near );
					float	much	= there.x*srp_fog_low[v].w;
					thick			+= much;
					light			+= much*relief*( srp_fog_shade[v].rgb*ambient
										+ srp_fog_sun[v].rgb*sunlight*( lit*exp2( -0.35f*there.z ) ) );
				}
			}
			[branch] if ( thick > 0.f )
			{
				float	through	= exp( -thick*passed );
				result.light	+= result.clear*( 1.f - through )*light/thick;
				result.clear	*= through;
				if ( result.clear < FOG_NOTHING )
				{
					result.end	= next;
					break;
				}
			}
			at			= next;
			stride		*= more;
		}
		// What is left of it is let go evenly, so the end of the walk is no edge.
		float	clear	= saturate( ( result.clear - FOG_NOTHING )/( 1.f - FOG_NOTHING ) );
		result.light	*= ( 1.f - clear )/max( 1.f - result.clear, 0.0001f );
		result.clear	= clear;
	}
	return result;
}

#endif // #ifndef FOG_VOLUME_H
