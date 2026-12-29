#ifndef BLOCK_COMPRESSION_COMMON_H_INCLUDED
#define BLOCK_COMPRESSION_COMMON_H_INCLUDED

Texture2D		t_base_pixels;

uniform float2	base_texture_read_offset_and_scale;

struct vertex_output_struct
{
	float4 position	: SV_POSITION;
	float2 uv		: TEXCOORD0;
};

float2 get_texel_size( )
{
	uint	width, height, levels;
	t_base_pixels.GetDimensions( 0, width, height, levels );
	return	1.0f/float2( width, height );
}

float2 get_base_texture_tc( float2 tc )
{
	return	float2( base_texture_read_offset_and_scale.y, 1.0f )*tc + float2( base_texture_read_offset_and_scale.x, 0.0f );
}

void read_color_block( float2 uv, out float3 block[16] )
{
	float2	texel	= get_texel_size( );
	float2	base	= uv - texel*2.0f;
	for ( int i = 0; i < 4; ++i )
	{
		for ( int j = 0; j < 4; ++j )
			block[i*4 + j]	= t_base_pixels.SampleLevel( s_accumulator, get_base_texture_tc( float2( j, i )*texel + base ), 0 ).zyx;
	}
}

void find_min_max_colors( float3 block[16], out float3 min_color, out float3 max_color )
{
	min_color		= block[0];
	max_color		= block[0];
	for ( int i = 1; i < 16; ++i )
	{
		min_color	= min( min_color, block[i] );
		max_color	= max( max_color, block[i] );
	}
}

float color_to_565( float3 color )
{
	// 0.21d: the 565 quantization by signed division (0.26g: unsigned shifts)
	return	dot( ( float3 )( ( int3 )( color*255.0f )/int3( 8, 4, 8 ) ), float3( 2048.0f, 32.0f, 1.0f ) );
}

float color_index( float3 color, float3 origin, float3 direction, float range )
{
	float	t	= dot( color - origin, direction )/range;
	return	dot( float3( t > 1.0f/6.0f, t > 0.5f, t > 5.0f/6.0f ), float3( 2.0f, 1.0f, -2.0f ) );
}

// BC1 words: the two end points (565) and the 2-bit indices of texels 0-7 and 8-15
uint4 compress_color_block( float3 block[16] )
{
	float3	min_color, max_color;
	find_min_max_colors( block, min_color, max_color );

	float	min_value	= color_to_565( min_color );
	int		min_packed	= ( int )min_value;
	int		max_packed	= ( int )color_to_565( max_color );

	uint4	result;
	if ( min_packed != max_packed )
	{
		bool	swap		= max_packed < min_packed;
		float3	origin		= swap ? min_color : max_color;
		float3	direction	= ( swap ? max_color : min_color ) - origin;
		float	range		= length( direction );
		direction			= normalize( direction );

		uint	indices0	= 0;
		for ( int i = 0; i < 8; ++i )
			indices0		+= color_index( block[i], origin, direction, range )*( 1 << 2*i );
		uint	indices1	= 0;
		for ( int i = 8; i < 16; ++i )
			indices1		+= color_index( block[i], origin, direction, range )*( 1 << 2*( i - 8 ) );

		float	c0			= swap ? min_packed : max_packed;
		float	c1			= swap ? max_packed : min_packed;
		result.xy			= float2( c0, c1 );
		result.zw			= uint2( indices0, indices1 );
	}
	else
	{
		result.xy			= float2( min_packed + 1, min_value );
		result.zw			= 0x5555;
	}
	return	result;
}

#endif // #ifndef BLOCK_COMPRESSION_COMMON_H_INCLUDED
