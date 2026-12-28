// The room field (docs/notes/room-field.md): how strong it is at a place of the world. A cell of a volume holds the
// square root of the strength in its middle (x), and for each axis where the way from there to the next cell's
// middle meets a wall (y, z, w: 0 at its own middle, 254/255 at the other's, 1: nowhere).
//
// A texture's own filter mixes the eight cells around a place whatever stands between them, and a field would shine
// through every wall thinner than a cell. So the eight are read one by one, and two of them are mixed only where the way
// between them is open; of two with a wall between them the one on the place's side is taken. The same, step for
// step, is crates/room-field's `Volume::read`, which is held to the map's walls there.
#ifndef SRP_DEMO_FIELD_H
#define SRP_DEMO_FIELD_H

// Whether the place `t` of the way between two cells is on the second one's side.
bool field_side( float cut, float t )
{
	return		cut < 1 ? t*( 254.0/255.0 ) > cut : t > 0.5;
}

float field_mix( float cut, float t, float a, float b )
{
	return		cut < 1 ? ( field_side( cut, t ) ? b : a ) : lerp( a, b, t );
}

// Along x: the mix, and the ways to y and z beside the place.
float3 field_row( Texture3D<float4> cells, int3 at, float t )
{
	float4 a	= cells.Load( int4( at, 0 ) );
	float4 b	= cells.Load( int4( at + int3( 1, 0, 0 ), 0 ) );
	return		float3( field_mix( a.y, t, a.x, b.x ), field_side( a.y, t ) ? b.zw : a.zw );
}

float2 field_sheet( Texture3D<float4> cells, int3 at, float2 t )
{
	float3 a	= field_row( cells, at, t.x );
	float3 b	= field_row( cells, at + int3( 0, 1, 0 ), t.x );
	return		float2( field_mix( a.y, t.y, a.x, b.x ), field_side( a.y, t.y ) ? b.z : a.z );
}

// 0 to 1, the source's own; 0 outside the volume.
float field_read( Texture3D<float4> cells, float3 world )
{
	float4 place	= demo_field_place();
	float3 at	= ( world - place.xyz )/place.w - 0.5;
	int3 low	= int3( floor( at ) );
	float3 t	= at - floor( at );
	float2 a	= field_sheet( cells, low, t.xy );
	float2 b	= field_sheet( cells, low + int3( 0, 0, 1 ), t.xy );
	float root	= field_mix( a.y, t.z, a.x, b.x );
	return		root*root;
}
#endif
