// The dark spot's own lamp (`srp_demo dark`, #5077; client-patches' vostok/demo_lamp.rs): a point light of the
// engine's in the zone's middle, its range the zone's radius, that gives no light and keeps the shadow maps of its six
// faces. What such a map has no surface before is open to the spot; what a wall hides from it is not.
#ifndef SRP_DEMO_DARK_LAMP_H
#define SRP_DEMO_DARK_LAMP_H

// +X, -X, +Y, -Y, +Z, -Z. A face not drawn yet is not bound and reads 0, a surface at the lamp itself: nothing is open.
Texture2D<float> t_faces[6] : register(t4);

// The faces' projection (stage_lights 0x193AC3: 90 degrees, this near plane, the lamp's range).
static const float DARK_NEAR = 0.025;

struct dark_face
{
	uint	index;
	// In the face's view: x right, y up, z its depth, metres.
	float3	at;
};

// The faces' axes are the engine's (0xA95070, view matrix 0xEF030).
dark_face dark_face_of( float3 from_lamp )
{
	float3 size	= abs( from_lamp );
	float3 p	= from_lamp;
	dark_face	face;
	if ( size.x >= size.y && size.x >= size.z ) {
		face.index	= p.x < 0 ? 1 : 0;
		face.at		= float3( p.x < 0 ? p.z : -p.z, p.y, size.x );
	} else if ( size.y >= size.z ) {
		face.index	= p.y < 0 ? 3 : 2;
		face.at		= float3( p.x, p.y < 0 ? p.z : -p.z, size.y );
	} else {
		face.index	= p.z < 0 ? 5 : 4;
		face.at		= float3( p.z < 0 ? -p.x : p.x, p.y, size.z );
	}
	return		face;
}

// How far the lamp sees in a texel's direction, as a depth in its face's view, metres.
float dark_depth( float stored )
{
	float far	= max( demo_radius(), 0.1 );
	return		far*DARK_NEAR/( far - stored*( far - DARK_NEAR ) );
}

// The part of `width` x `width` texels around a place that the lamp sees past `depth`, the outer ones weighted by how
// much of them the place's square covers: no step from one texel to the next.
#define DARK_OPEN( map, width ) \
	{ \
		float2 size; \
		map.GetDimensions( size.x, size.y ); \
		float2 at		= ( face.at.xy/face.at.z*float2( 0.5, -0.5 ) + 0.5 )*size - 0.5*( width - 1 ); \
		float2 first	= floor( at ); \
		float2 part		= at - first; \
		[unroll] for ( int y = 0; y < width; y++ ) \
			[unroll] for ( int x = 0; x < width; x++ ) { \
				float2 texel	= clamp( first + float2( x, y ), 0, max( size - 1, 0 ) ); \
				float2 weight	= float2( x == 0 ? 1 - part.x : x == width - 1 ? part.x : 1, y == 0 ? 1 - part.y : y == width - 1 ? part.y : 1 ); \
				open	+= weight.x*weight.y*( face.at.z <= dark_depth( map.Load( int3( texel, 0 ) ) ) + 0.01 ); \
			} \
	}

#define DARK_OPEN_FACES( width ) \
	{ \
		[branch] if ( face.index == 0 ) DARK_OPEN( t_faces[0], width ) \
		else [branch] if ( face.index == 1 ) DARK_OPEN( t_faces[1], width ) \
		else [branch] if ( face.index == 2 ) DARK_OPEN( t_faces[2], width ) \
		else [branch] if ( face.index == 3 ) DARK_OPEN( t_faces[3], width ) \
		else [branch] if ( face.index == 4 ) DARK_OPEN( t_faces[4], width ) \
		else DARK_OPEN( t_faces[5], width ) \
	}

// A place in the air.
float dark_open_air( float3 from_lamp )
{
	dark_face face	= dark_face_of( from_lamp );
	float open		= 0;
	DARK_OPEN_FACES( 2 )
	return		open;
}

// A place on a surface with this normal: lifted off it by what the filter's own texels need (the pack lamp-shadow's
// start, renderer-026g.md 4.4), so that a surface does not hide itself.
float dark_open_surface( float3 from_lamp, float3 normal )
{
	float3 size		= abs( from_lamp );
	float texel		= 2*max( size.x, max( size.y, size.z ) )/256;
	float3 slant	= abs( normal );
	// The two axes across the face.
	float across	= size.x >= size.y && size.x >= size.z ? slant.y + slant.z : size.y >= size.z ? slant.x + slant.z : slant.x + slant.y;
	dark_face face	= dark_face_of( from_lamp + normal*2*texel*( across + 0.4 ) );
	float open		= 0;
	DARK_OPEN_FACES( 4 )
	return		open/9;
}
#endif
