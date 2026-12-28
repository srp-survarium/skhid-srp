// A place between the flow's cells: the cells around it that are of its floor, so that nothing is mixed over a
// wall or an edge.
#include "fog.h"

Texture2D<float4> t_floor : register(t2);
Texture2D<float4> t_state : register(t3);
Texture2D<float4> t_speed : register(t4);
Texture2D<float4> t_marks : register(t5);
Texture2D<float4> t_noise : register(t6);

struct FogPlace
{
	// Metres; the depth is 0 where the storey has no floor near.
	float ground;
	float top;
	float depth;
	float2 speed;
	float pushed;
	// What falls here from a higher floor, and from what height.
	float falling;
	float edge;
};

FogPlace fog_place( float2 cell, uint storey )
{
	int2 middle		= int2( floor( cell ) );
	float2 part		= cell - middle - 0.5;
	float3 wx		= float3( 0.5*( 0.5 - part.x )*( 0.5 - part.x ), 0.75 - part.x*part.x, 0.5*( 0.5 + part.x )*( 0.5 + part.x ) );
	float3 wy		= float3( 0.5*( 0.5 - part.y )*( 0.5 - part.y ), 0.75 - part.y*part.y, 0.5*( 0.5 + part.y )*( 0.5 + part.y ) );
	// The floor meant: the cell's own, or inside a wall the nearest beside it.
	float own		= t_floor.Load( int3( middle, 0 ) )[storey];
	if ( own == 0 )
	{
		int2 step	= int2( part.x < 0 ? -1 : 1, part.y < 0 ? -1 : 1 );
		bool across	= abs( part.x ) > abs( part.y );
		own			= t_floor.Load( int3( middle + ( across ? int2( step.x, 0 ) : int2( 0, step.y ) ), 0 ) )[storey];
		if ( own == 0 )
			own		= t_floor.Load( int3( middle + ( across ? int2( 0, step.y ) : int2( step.x, 0 ) ), 0 ) )[storey];
		if ( own == 0 )
			own		= t_floor.Load( int3( middle + step, 0 ) )[storey];
	}
	FogPlace place	= (FogPlace)0;
	float weights	= 0;
	[unroll] for ( int y = 0; y < 3; ++y )
	{
		[unroll] for ( int x = 0; x < 3; ++x )
		{
			int3 at			= int3( middle + int2( x, y ) - 1, 0 );
			float4 floors	= t_floor.Load( at );
			float ground	= floors[storey];
			float4 state	= t_state.Load( at );
			float4 marks	= t_marks.Load( at );
			float4 speeds	= t_speed.Load( at );
			float weight	= wx[x]*wy[y];
			if ( storey == 0 )
			{
				place.falling	+= weight*marks.z;
				place.edge		= max( place.edge, floors.z*FOG_FLOORS );
			}
			weight			*= ground > 0 && abs( ground - own )*FOG_FLOORS < 0.55;
			weights			+= weight;
			place.ground	+= weight*ground*FOG_FLOORS;
			place.depth		+= weight*state[storey]*FOG_DEPTHS;
			place.pushed	+= weight*marks[storey];
			place.speed		+= weight*( storey == 0 ? speeds.xy : speeds.zw )*FOG_SPEEDS;
		}
	}
	float share		= weights > 0 ? 1/weights : 0;
	place.ground	*= share;
	place.depth		*= share;
	place.pushed	*= share;
	place.speed		*= share;
	place.top		= place.ground + place.depth;
	return			place;
}
