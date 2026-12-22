// The 0.11 weathers' glass bricks (ported/v011w/tiled/window/glass_tile) drawn in the forward pass
// and lit there as those scenes light a G-buffer surface (#4472, pack vostok-glass): the surface as
// gbuffer_pass.ps writes it, its probes as v011w/environment_probe.h lights and the ambient stage
// blends them, its sun as v011w/composition_v011w.ps, its fog as 0.11e's two geometry passes.
//
// As one-layer glass (use_olta) the G-buffer kept the bricks on odd rows and what is behind them on
// even rows, and every pass that reads a pixel with its neighbours or with its depth (the AO, the
// contact shadows, the reflections, the temporal AA's reprojection, motion blur) mixed the two
// layers row by row: the lines. Forward, the G-buffer holds what is behind them on every row and
// the bricks are drawn over the lit frame once, whole.
//
// Every pass of the material adds one term of a(albedo D + specular S), a the brick's opacity, the
// base pass having left (1 - a) of what is behind: a probe pass one probe's part of the ambient
// light, the sun pass the sun, a light pass its light. The ambient stage draws the visible probes
// largest first, each over the others by its weight; exe patch 445 draws the brick's probe pass once
// for each of them and sends its volume and those of the probes drawn after it (srp_pane_probe_<n>),
// so the pass adds its probe times its weight times what the later ones leave of it.

#ifndef VOSTOK_GLASS_H_INCLUDED
#define VOSTOK_GLASS_H_INCLUDED

// A program's constant table holds 32 used constants (shader_constant_table 0x3BB800: 300h bytes of
// 18h-byte records; parse_constant_buffer 0x3D79D0 makes one for every used variable), and a
// constant is written only by its material, by a registered binding, or by a stage's setter while
// this program is bound (set_ps_constant 0x132A90). So these programs read the constants and maps
// the game's own programs of the same pass read, and patch 445's: nothing a stage sets for its own
// programs (the G-buffer's smoothness_multiplier, the atmosphere's inscatter_parameters).
float4		probe_parameters1;				// the probe's diffuse and specular multipliers (stage_lights, in the probe pass)

// Patch 445's bindings, sent to every program that reads them: what stage_gbuffer sends a G-buffer
// program as smoothness_multiplier this frame (the scene's wetness, or 1), and the 0.11 weather's
// inscatter distance (0 before a 0.11 weather's fog was drawn: no fog).
float		srp_pane_gloss;
float		srp_pane_inscatter;

// Patch 445's probe volumes, sent in the probe pass, a matrix each (a matrix is one constant; the
// table takes row_major ones with four columns only): 0 the pass's own probe, 1 to 7 the probes the
// ambient stage draws after it (zeros where there is none).
// A box (row 3 w = 1): rows 0 to 2 take a world point to the probe's cube (|p| <= 1 inside), row 3
// xyz the inner box's share of each side. A sphere (w = 2): row 0 the centre and the drawn radius,
// row 1 x the inner radius, y the range.
row_major float4x4	srp_pane_probe_0, srp_pane_probe_1, srp_pane_probe_2, srp_pane_probe_3;
row_major float4x4	srp_pane_probe_4, srp_pane_probe_5, srp_pane_probe_6, srp_pane_probe_7;

TextureCube	t_probe_cubemap;
Texture2D	t_rayleigh_scattering;

static const float vostok_glass_pi = 3.141593f;

float vostok_glass_square( float x )	{ return x*x; }
float vostok_glass_pow5( float x )	{ return x*vostok_glass_square( vostok_glass_square( x ) ); }
float vostok_glass_unorm( float x )	{ return round( saturate( x )*255.f )/255.f; }

// What gbuffer_pass.ps writes for the material, its 8-bit channels as stored.
struct vostok_glass_surface
{
	float3	albedo;
	float	opacity;
	float3	normal;			// view space
	float	fresnel;
	float	gloss;			// the channel 0.11e's resolve reads as its roughness coordinate
	float	specular;
};

vostok_glass_surface vostok_glass_surface_of( material_parameters parameters )
{
	vostok_glass_surface s;
	float2 tc			= parameters.tc;
	s.albedo			= t_base.Sample( s_anisotropic, tc ).rgb;		// the tile's constant_diffuse is 1
	s.opacity			= t_base.Sample( s_linear, tc ).a;
	s.normal			= normalize( mul( parameters.tangent_to_viewspace, psf_tnormal( t_normal, tc ) ) );
	float roughness		= specular_fresnel_roughness_parameters.z
						+ specular_fresnel_roughness_parameters.w*t_roughness.Sample( s_anisotropic, tc ).g;
	float fresnel		= specular_fresnel_roughness_parameters.x;
#if CONFIG_TFRESNEL
	fresnel				+= specular_fresnel_roughness_parameters.y*t_fresnel.Sample( s_anisotropic, tc ).g;
#endif
	s.fresnel			= vostok_glass_unorm( fresnel );
	s.gloss				= vostok_glass_unorm( ( 1.f - roughness )*srp_pane_gloss );
	s.specular			= vostok_glass_unorm( specular_color_parameter.x );
	return s;
}

// 0.11e's encoding of one light into its accumulator, and its resolve's decoding of the sum.
float3 vostok_glass_encode( float3 light )	{ return sqrt( saturate( light*0.125f ) ); }
float3 vostok_glass_decode( float3 sum )	{ sum = saturate( sum ); return sum*sum*8.f; }

struct vostok_glass_light
{
	float3	diffuse;
	float3	specular;
};

// A probe's weight at a world point, as its program writes it to the accumulators' alpha
// (v011w/environment_probe.h) inside the volume the ambient stage draws for it.
float vostok_glass_volume( float4x4 volume, float3 position )
{
	[branch] if ( volume[3].w == 1.f )
	{
		float4 world	= float4( position, 1.f );
		float3 p		= abs( float3( dot( volume[0], world ), dot( volume[1], world ), dot( volume[2], world ) ) );
		float3 s		= 1.f - smoothstep( volume[3].xyz, 1.f, p );
		return s.x*s.y*s.z;
	}
	[branch] if ( volume[3].w == 2.f )
	{
		float distance	= length( volume[0].xyz - position );
		return distance < volume[0].w ? 1.f - smoothstep( volume[1].x, volume[1].y, distance ) : 0.f;
	}
	return 0.f;
}

// The pass's probe's share of the ambient light at the point: its weight, times what the probes
// drawn after it leave.
float vostok_glass_probe_share( float3 position )
{
	float share		= vostok_glass_volume( srp_pane_probe_0, position );
	share			*= 1.f - vostok_glass_volume( srp_pane_probe_1, position );
	share			*= 1.f - vostok_glass_volume( srp_pane_probe_2, position );
	share			*= 1.f - vostok_glass_volume( srp_pane_probe_3, position );
	share			*= 1.f - vostok_glass_volume( srp_pane_probe_4, position );
	share			*= 1.f - vostok_glass_volume( srp_pane_probe_5, position );
	share			*= 1.f - vostok_glass_volume( srp_pane_probe_6, position );
	share			*= 1.f - vostok_glass_volume( srp_pane_probe_7, position );
	return share;
}

// environment_probe.h's light of the pass's probe, the AO at 0.11e's unoccluded value (2.5 x 0.4)
// and the reflection unoccluded.
vostok_glass_light vostok_glass_probe( vostok_glass_surface s, material_parameters parameters )
{
	vostok_glass_light result = (vostok_glass_light)0;
	uint width, height, levels;
	t_probe_cubemap.GetDimensions( 0, width, height, levels );
	float num_mips		= log2( (float)width ) + 1.f;

	float3 normal		= normalize( mul( (float3x3)m_V2W, s.normal ) );
	float3 view			= normalize( eye_position - parameters.world_position );
	float roughness		= s.gloss;
	float3 reflected	= -reflect( view, normal );
	float3 direction	= lerp( normalize( normal + reflected ), reflected, pow( 1.f - roughness, 0.8f ) );
	float3 mirror		= normalize( direction );
	float3 light		= lerp( mirror, normalize( normal + mirror ), roughness );
	float vh			= saturate( dot( view, normalize( light + view ) ) );
	float fresnel		= s.fresnel + ( 1.f - s.fresnel )*pow( 1.f - vh, 5.f );

	static const float2 cone[8] = {
		float2( 0.068099, -0.029749 ), float2( -0.333219, -0.031481 ),
		float2( 0.484993, -0.106742 ), float2( 0.140918, 0.672336 ),
		float2( 0.005538, -0.785597 ), float2( -0.633421, 0.527250 ),
		float2( -0.744960, -0.458875 ), float2( 0.870996, 0.392627 )
	};
	float3 cone_light	= 0;
	[unroll] for ( int i = 0; i < 8; ++i )
	{
		float3 v		= float3( 1, cone[i].yx );
		float4 texel	= t_probe_cubemap.SampleLevel( s_material1, mul( float3x3( v, v.zxy, v.yzx ), normal ), num_mips - 2.f );
		cone_light		+= pow( abs( texel.rgb/texel.a ), 2.2f );
	}
	float3 diffuse		= min( cone_light*0.125f*probe_parameters1.x, 10.f );
	diffuse				*= ( 1.f - fresnel*( 1.f - roughness ) )*2.5f*0.4f;

	float nv			= dot( normal, view );
	float nl			= dot( normal, light );
	float spec			= 0.f;
	if ( dot( direction, normal ) < 0.f )
		spec			= 1.f;
	else if ( nv > 0.f && nl > 0.f )
	{
		float power		= 255.f*( 1.f - roughness );
		float alpha2	= pow( abs( 2.f/( power + 2.f ) - 0.00778f ), 0.96f );
		float geometry	= saturate( 2.f*min( nl, nv )/max( vh, 0.00001f ) );
		float denominator = vostok_glass_pi*alpha2*4.f*max( vh, 0.00001f )*nv;
		spec			= saturate( fresnel*geometry/denominator )*fresnel;
	}
	float mip			= ( 1.f - sqrt( 2.f/( roughness + 2.f ) ) )*4.f*pow( saturate( nv ), 0.2f )*num_mips;
	float4 lower		= t_probe_cubemap.SampleLevel( s_base, direction, floor( mip ) );
	float4 upper		= t_probe_cubemap.SampleLevel( s_base, direction, floor( mip ) + 1.f );
	float3 radiance		= lerp( pow( abs( lower.rgb/lower.a ), 2.2f ), pow( abs( upper.rgb/upper.a ), 2.2f ), frac( mip ) );
	float3 specular		= radiance*spec*( 1.f - roughness*roughness*roughness )*probe_parameters1.y;

	result.diffuse		= diffuse;
	result.specular		= min( specular, 4.f );
	return result;
}

// composition_v011w.ps's sun at lighting quality 3, before its shadow: light the sun's colour times
// its intensity (the forward pass sends the two apart), to_light toward the sun, in view space.
vostok_glass_light vostok_glass_sun( vostok_glass_surface s, float3 position, float3 to_light, float3 light )
{
	float3 n			= s.normal;
	float3 view			= normalize( -position );
	float3 halfway		= normalize( view + to_light );
	float vh			= saturate( dot( view, halfway ) );
	float nl			= saturate( dot( n, to_light ) );
	float fresnel		= s.fresnel + ( 1.f - s.fresnel )*vostok_glass_pow5( 1.f - vh );
	float diffuse		= nl*( fresnel > 0.99f ? 1.f : 1.f - fresnel );

	float power			= 255.f*( 1.f - s.gloss );
	float alpha2		= pow( abs( 2.f/( power + 2.f ) - 0.00778f ), 0.96f );
	float cos2			= saturate( vostok_glass_square( dot( n, halfway ) ) );
	float tan2			= ( 1.f - cos2 )/max( cos2, 0.00001f );
	float distribution	= exp( -tan2/alpha2 )/( vostok_glass_pi*alpha2*max( vostok_glass_square( cos2 ), 0.00001f ) );
	float visibility	= saturate( 2.f*sqrt( cos2 )*min( nl, dot( n, view ) )/max( vh, 0.00001f ) );
	float specular		= fresnel*nl*visibility*distribution/( 4.f*max( vh, 0.00001f ) );

	vostok_glass_light result;
	result.diffuse		= light*diffuse;
	result.specular		= light*specular;
	return result;
}

// What a pass adds before the opacity: albedo times diffuse light plus the specular scale times
// specular light, as the composition adds them (its debug multipliers at 1).
float3 vostok_glass_colour( vostok_glass_surface s, vostok_glass_light l )
{
	return s.albedo*l.diffuse + s.specular*l.specular;
}

// 0.11e's fog of the geometry at this point (atmospheric_scattering_on_geometry_mul/_add.ps with
// the geometry stage's zenith for the sun direction, which leaves the Rayleigh table's ambient
// term): the frame times .w, plus .rgb. Without the Mie table's part: no program of this pass
// reads that table, so nothing binds it here.
float4 vostok_glass_fog( float3 world_position, float depth )
{
	float distance_limit	= srp_pane_inscatter;
	[flatten] if ( distance_limit <= 0.f )
		return float4( 0.f, 0.f, 0.f, 1.f );
	float near_depth		= min( depth, distance_limit );
	float multiply			= 1.f - saturate( near_depth*0.1f/distance_limit );

	float3 direction		= world_position - eye_position;
	float view_distance		= length( direction );
	float elevation			= 0.5f - direction.y/max( view_distance, 0.00001f )*0.5f;
	float3 rayleigh			= t_rayleigh_scattering.SampleLevel( s_material1, float2( atan( min( view_distance, 350.0f )*0.002f ), elevation ), 0 ).xyz;
	float3 ambient			= saturate( near_depth/distance_limit )*rayleigh*0.75f;
	float near_amount		= saturate( near_depth/( distance_limit*0.25f ) );
	return float4( ambient*near_amount, multiply );
}

#endif // #ifndef VOSTOK_GLASS_H_INCLUDED
