// The viewport is the layer's screen rectangle. Pixel centres and texture
// texel centres coincide, including for a partially clipped cursor.
struct Vertex {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

Vertex vertex(uint id : SV_VertexID) {
    Vertex result;
    result.uv = float2((id << 1) & 2, id & 2);
    result.position = float4(result.uv * float2(2, -2) + float2(-1, 1), 0, 1);
    return result;
}

Texture2D<float4> image : register(t0);

float4 pixel(Vertex input) : SV_Target {
    uint width, height;
    image.GetDimensions(width, height);
    return image.Load(int3(input.uv * float2(width, height), 0));
}

SamplerState bilinear : register(s0);
cbuffer Parameters : register(b0) {
    float opacity;
};

float4 effect(Vertex input) : SV_Target {
    return image.SampleLevel(bilinear, input.uv, 0) * opacity;
}
