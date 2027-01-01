// The fog volumes of exe patch 590 (fog_volumes.rs; docs/notes/fog-volumes.md): the fog of the view, lit by the sun
// through its shadow maps, kept by depth.
//
// A volume is a box. Its fog is whole up to a height and thins out from there to the box's top, and to
// its sides; where it thins out, moving swirls take it apart, so it has no flat top and no line on what
// stands in it.
//
// The view is cut into cells of FOG_CELL pixels a side and, in depth, into FOG_SLICES slices, each FOG_GROWTH times as
// far as the one before. fog_volume.ps makes the fog of each cell's part of each slice, fog_volume_sum.ps sums
// them from the eye on, and fog_volume_apply.ps reads of that the fog up to each pixel's own depth: a blade of grass
// in the fog and the wall behind it take theirs from the same sum, each at its depth, so nothing thin is an edge.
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

// xy: the cells of a slice across and down; z: how many slices back fog_volume_sum.ps adds
uniform float4		srp_fog_grid;
// What of the slices the volumes' boxes are in, which alone is made: xy the cells across the screen, from x to before
// y; z and w the first and the last slice
uniform float4		srp_fog_made;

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
// The slices, the near ones one below the other and the far ones beside them: rgb the fog's light, a what it lets
// through.
Texture2D			srp_fog_slices		: register( t119 );
#elif !defined( srp_fog_slices )
// for the reflection, which the engine reads: the same sampler and constants, and no texture more than the program
// itself reads
#define srp_fog_slices t_position
#endif

// A cell's side in pixels; the slices; where the first one ends, in metres of view depth, and how many times farther
// each next one does. The last has all that is behind. The first ones are thin: the fog of the metre before the eye,
// in a few slices, had each blade's shadow across it as a streak.
#define FOG_CELL	16.f
#define FOG_SLICES	64.f
#define FOG_FIRST	0.3f
#define FOG_GROWTH	1.1f
// The near slices, a column of the picture; the far ones are the column beside it. Those are made once the near ones
// are summed: behind fog that lets nothing through there is nothing to make.
#define FOG_NEAR	32.f

// The slice a pixel of the slices' picture is of.
float fog_slice_at( float2 pixel )
{
	float2	tile	= floor( pixel/srp_fog_grid.xy );
	return tile.x*FOG_NEAR + tile.y;
}

// Where a slice's cell is in the picture.
float2 fog_pixel( float slice, float2 cell )
{
	return float2( floor( slice/FOG_NEAR ), fmod( slice, FOG_NEAR ) )*srp_fog_grid.xy + cell;
}
// The metres between two places the fog is read at along a ray up to which its small swirls are whole there, the
// larger of them and the finest (half as wide); at twice that they are gone. Places farther apart than a swirl is
// wide would read a noise of them, another one at every step of the eye.
#define FOG_FINE	float2( 0.125f, 0.07f )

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
	// Between two voxels the field goes as a smooth step, not as a line: read straight, the lines between the voxels
	// of a thin lit part of the fog near the eye were a grid over it.
	float3	whole	= floor( at - float3( 0.5f, 0.5f, 0.f ) );
	float3	part	= at - float3( 0.5f, 0.5f, 0.f ) - whole;
	at				= whole + part*part*( 3.f - 2.f*part ) + float3( 0.5f, 0.5f, 0.f );
	float	slice	= whole.z;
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
// it 0.5), z how far in from where it begins. `near`: how much of the small swirls is there, 0 to 1, x of the larger
// ones and y of the finest.
float3 fog_there( int volume, float3 at, float2 near )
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
		// small swirls too fine to be read where the places are far apart are their mean there
		float2	small	= 0.5f;
		[branch] if ( near.x > 0.f )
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

// How much of the sun reaches a part of a ray of the view, from `from` to `to` (places of the view, their depth along
// z): the mean of FOG_SUNS reads of the nearest cascade that has its middle, each at its own place along the part and
// `aside` of it (a place across the view for a metre of depth). A shadow's edge cuts the part of the fog a cell and a
// slice stand for: one read of it is lit or not, and the edge was steps.
#define FOG_SUNS 6
float fog_sunlit( float3 from, float3 to, float2 aside[FOG_SUNS] )
{
	float	lit		= 1.f;
	float3	middle	= ( from + to )*0.5f;
#define CASCADE( n, bias ) \
		[branch] if ( fog_inside( mul( m_shadow##n, float4( middle, 1.f ) ).xyz ) ) \
		{ \
			lit		= 0.f; \
			[unroll] for ( int i = 0; i < FOG_SUNS; ++i ) \
			{ \
				float3	at	= lerp( from, to, ( i + 0.5f )/FOG_SUNS ); \
				float3	in##n	= mul( m_shadow##n, float4( at + float3( aside[i]*at.z, 0.f ), 1.f ) ).xyz; \
				lit		+= t_cascaded_shadow_map##n.SampleCmpLevelZero( s_shmap, in##n.xy, in##n.z - bias )/FOG_SUNS; \
			} \
		} \
		else
	[branch] if ( srp_fog_frame.y > 0.f )
	{
		CASCADE( 0, 0.0002f )
		{
			CASCADE( 1, 0.0003f )
			{
				CASCADE( 2, 0.0006f )
				{
					[branch] if ( srp_fog_frame.y > 3.f )
					{
						CASCADE( 3, 0.0012f )
						{
						}
					}
				}
			}
		}
	}
#undef CASCADE
	return lit;
}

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

// The part of a ray that is in the volumes' boxes, each `wider` on every side, in view depth; nothing where y <= x.
float2 fog_reach( float3 way, float2 span, float3 wider )
{
	float3	inverse	= 1.f/( abs( way ) < 0.00001f ? 0.00001f : way );
	float2	reach	= span.yx;
	for ( int i = 0; i < (int)srp_fog_frame.x; ++i )
	{
		float3	a		= ( srp_fog_low[i].xyz - wider - eye_position )*inverse;
		float3	b		= ( srp_fog_high[i].xyz + wider - eye_position )*inverse;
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
// someone between the two would show as a hole in the smoke. So while there is a cloud the fog is laid twice, each
// ray's fog cut in two at the middle of the nearest cloud on it: what is behind before the particles, the rest
// after them. The part of `span` that is this draw's; nothing where y <= x.
float2 fog_side( float2 uv, float2 span )
{
	[branch] if ( srp_fog_clouds[0].w > 0.f )
	{
		float	split	= cloud_middle( mul( (float3x3)m_V2W, fog_view( uv ) ) );
		if ( srp_fog_clouds[0].w > 1.f )
			span	= split > 0.f ? float2( max( span.x, split ), span.y ) : 0.f;
		else if ( split > 0.f )
			span.y	= min( span.y, split );
	}
	return span;
}

// The view depths a slice lies between.
float2 fog_slice( float slice )
{
	float	end		= FOG_FIRST*pow( FOG_GROWTH, slice );
	return float2( slice > 0.f ? end/FOG_GROWTH : 0.f, slice < FOG_SLICES - 1.f ? end : 60000.f );
}

// A slice of the slices' picture at a place of the screen, in cells. Beside the cells that are made there is no fog,
// as in the outermost of them.
float4 fog_sliced( float slice, float2 cell )
{
	float2	cells	= srp_fog_grid.xy;
	cell			= clamp( cell, float2( srp_fog_made.x, 0.f ) + 0.5f, float2( srp_fog_made.y, cells.y ) - 0.5f );
	return srp_fog_slices.SampleLevel( s_rtlinear, fog_pixel( slice, cell )/( cells*float2( FOG_SLICES/FOG_NEAR, FOG_NEAR ) ), 0 );
}

// The fog from the eye to a view depth at a place of the screen, in cells: rgb its light, a what it lets through.
// Within a slice the fog is taken to be even.
float4 fog_to( float2 cell, float depth )
{
	float	slice	= clamp( floor( log( max( depth, FOG_FIRST )/FOG_FIRST )/log( FOG_GROWTH ) ) + 1.f, 0.f, FOG_SLICES - 1.f );
	if ( depth <= FOG_FIRST )
		slice		= 0.f;
	// before the first slice that is made there is no fog, and behind the last one no more
	if ( slice < srp_fog_made.z )
		return float4( 0.f, 0.f, 0.f, 1.f );
	if ( slice > srp_fog_made.w )
		return fog_sliced( srp_fog_made.w, cell );
	// the last slice is as deep as it would be with one behind it
	float2	ends	= float2( slice > 0.f ? FOG_FIRST*pow( FOG_GROWTH, slice - 1.f ) : 0.f, FOG_FIRST*pow( FOG_GROWTH, slice ) );
	float	part	= saturate( ( depth - ends.x )/( ends.y - ends.x ) );
	float4	before	= float4( 0.f, 0.f, 0.f, 1.f );
	[branch] if ( slice > srp_fog_made.z )
		before		= fog_sliced( slice - 1.f, cell );
	float4	after	= fog_sliced( slice, cell );
	float	through	= saturate( after.a/max( before.a, 0.000001f ) );
	float	partly	= pow( max( through, 0.000001f ), part );
	float	share	= through < 0.9999f ? ( 1.f - partly )/( 1.f - through ) : part;
	return float4( before.rgb + ( after.rgb - before.rgb )*share, before.a*partly );
}

// The fog between two view depths there.
float4 fog_between( float2 cell, float2 span )
{
	float4	far		= fog_to( cell, span.y );
	[branch] if ( span.x > 0.f )
	{
		float4	near	= fog_to( cell, span.x );
		float	left	= max( near.a, 0.0001f );
		far				= float4( max( far.rgb - near.rgb, 0.f )/left, saturate( far.a/left ) );
	}
	return far;
}

#endif // #ifndef FOG_VOLUME_H
