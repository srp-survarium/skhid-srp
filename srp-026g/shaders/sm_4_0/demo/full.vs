// One triangle over the whole target, for a demo's program (demo_zone.rs `Painting::draw`): no vertex buffer.
float4 main( uint id : SV_VertexID ) : SV_Position
{
	return		float4( id == 1 ? 3 : -1, id == 2 ? -3 : 1, 0, 1 );
}
