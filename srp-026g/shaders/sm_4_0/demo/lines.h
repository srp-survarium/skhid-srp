// The smoothed field at t3 encodes a double angle. Decode a line with an
// arbitrary sign, then choose a consistent sign along each streamline.
float2 tangent_axis( float2 l )
{
    float norm = length( l );
    if ( norm < 0.0001 ) return float2( 0, 1 );
    return normalize( l.x > 0 ? float2( norm + l.x, l.y ) : float2( l.y, norm - l.x ) );
}

float4 line_at( float2 pixel )
{
    float2 dim = ceil( picture_size()*0.5 );
    return action.SampleLevel( s_linear, pixel*0.5/dim, 0 );
}
