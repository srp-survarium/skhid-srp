// Patch 428. The game's final 3D resolve and the movies both output
// display-encoded RGB. Keep their usual blend space in the FP16 buffer.
// The extra range belongs to the scene alone. UI white stays at 1.
Texture2D<float4> image : register(t0);
cbuffer Display : register(b0)
{
    float paper; // white and peak in scRGB units (1 is 80 cd/m^2)
    float peak;
    float expansion; // at most one extra encoded unit
    float inverse_expansion;
};

float4 draw_screen(uint id : SV_VertexID) : SV_Position
{
    return float4(id == 1 ? 3 : -1, id == 2 ? -3 : 1, 0, 1);
}

float brightest(float3 c)
{
    return max(c.r, max(c.g, c.b));
}

// Before Scaleform. The game's exposure, temporal filtering, colour
// grading, gamma and resolution changes are already in the input.
// Use at most the top quarter. With little headroom, preserve the
// spacing between bright codes by limiting the extra encoded range.
// The inverse used for SDR captures is in hdr_output.rs.
float4 scene(float4 position : SV_Position) : SV_Target
{
    float4 src = image.Load(int3(position.xy, 0));
    float3 c = saturate(src.rgb);
    float m = brightest(c);
    float shoulder = saturate(4 * m - 3);
    return float4(c * (1 + expansion * shoulder * shoulder / max(m, 0.75)), src.a);
}

// After the movies. A full white UI pixel has replaced all three
// channels with 1. Partly transparent UI fades the extra brightness
// continuously. Keep the hue of bright coloured lights.
float4 output_color(float4 position : SV_Position) : SV_Target
{
    float3 c = clamp(image.Load(int3(position.xy, 0)).rgb, 0, 2);
    float m = max(1, brightest(c));
    c /= m;
    float3 linear_rgb = c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055, 2.4);
    // Keep exact white even when the log/exp approximation rounds down.
    linear_rgb = c >= 1 ? 1 : linear_rgb;
    float fraction = saturate((m - 1) * inverse_expansion);
    return float4(linear_rgb * lerp(paper, peak, fraction), 1);
}
