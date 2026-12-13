// 0.11e aberration.ps. Distance from the centre controls the offset in
// pixels. The two outer channels move in opposite directions.
float3 radial_aberration(float2 uv, float edge, float centre, float power)
{
    float2 centred = uv - 0.5f;
    float falloff = min(pow(dot(centred, centred), power), 1.f);
    float amount = lerp(centre, edge, falloff);
    float3 colour = t_frame_color.SampleLevel(s_material1, uv, 0).rgb;
    float light = pow(dot(colour, colour), 0.2f) + 0.5f;
    float2 direction = normalize(0.5f - uv) * screen_res.zw;
    float2 offset = (direction * light) * amount;
    return float3(t_frame_color.SampleLevel(s_material1, uv - offset * (1.f / 0.7f), 0).r,
                  colour.g, t_frame_color.SampleLevel(s_material1, uv + offset * (1.f / 0.7f), 0).b);
}
