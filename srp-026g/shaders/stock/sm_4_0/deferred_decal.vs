cbuffer	dynamic_transforms
{
	float4x4		m_WVP;
	float3x4		m_WV;
	float3x4		m_W;
}

struct vertex_input_struct
{
	float3 position	: POSITION;
};

struct vertex_output_struct
{
	float4 position	: SV_Position;
};

vertex_output_struct main ( vertex_input_struct input )
{
	vertex_output_struct 	output;
	output.position 		= mul( m_WVP, float4( input.position, 1.0f ) );
	return output;
}
