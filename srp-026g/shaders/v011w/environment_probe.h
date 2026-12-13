// 0.11e environment_probe_lighting.ps on the 0.26g probe loop.
// The mask, volumes and alpha blend belong to the engine. Diffuse AO is
// applied once by 0.26g after the loop. Composition reads linear light.
#include "common.h"

Texture2D t_parameters;
Texture2D t_ssao_accumulator;
TextureCube t_probe_cubemap;
float3 s_eye_ray_corner;
float4 color_parameters;
#if BOX
float4x4 world_to_outer_probe;
float3 outer_cube_side_sizes;
float3 inner_cube_side_sizes;
#else
float3 probe_location;
float inner_radius;
cbuffer positional_lights_constants
{
    float3 light_position;
    float light_attenuation_power;
    float light_range;
}
#endif
// The cone directions of 0.11e's environment_probe_lighting.ps, scaled
// to unit x. Cubemap sampling depends only on the ratio between axes.
static const float2 cone[8] = {
    float2(0.068099, -0.029749), float2(-0.333219, -0.031481),
    float2(0.484993, -0.106742), float2(0.140918, 0.672336),
    float2(0.005538, -0.785597), float2(-0.633421, 0.527250),
    float2(-0.744960, -0.458875), float2(0.870996, 0.392627)
};
float3 decode_probe(float4 texel)
{
    return pow(abs(texel.rgb / texel.a), 2.2f);
}

float3 diffuse_probe(float3 normal, float mip)
{
    float3 light = 0;
    [loop] for (int i = 0; i < 8; ++i)
    {
        float3 v = float3(1, cone[i].yx);
        float3 direction = mul(float3x3(v, v.zxy, v.yzx), normal);
        light += decode_probe(t_probe_cubemap.SampleLevel(s_material1, direction, mip));
    }
    return light * 0.125f;
}

struct light_accumulator
{
    float4 diffuse : SV_Target0;
    float4 specular : SV_Target1;
};

float reflection_visibility(float3 position, float3 direction, float depth)
{
    // Project the specular ray back into the original depth buffer.
    float reach = 1.f + depth * 0.02f;
    float4 projected = mul(m_VP, float4(position + direction * reach, 1.f));
    float2 clip = projected.xy / projected.w;
    float2 uv = clip * float2(0.5f, -0.5f) + 0.5f;
    float delta = t_position.SampleLevel(s_position, uv, 0).x - depth;
    if (projected.w > 0 && all(abs(clip) <= 1.f) && abs(delta) > 2.f * reach)
        return 1.f;
    return saturate(delta * 0.3f);
}

float specular_factor(float nv, float nl, float vh, float fresnel, float roughness)
{
    if (nv <= 0.f || nl <= 0.f)
        return 0.f;
    float power = 255.f * (1.f - roughness);
    float alpha2 = pow(abs(2.f / (power + 2.f) - 0.00778f), 0.96f);
    float geometry = saturate(2.f * min(nl, nv) / max(vh, 0.00001f));
    float denominator = 3.141593f * alpha2 * 4.f * max(vh, 0.00001f) * nv;
    return saturate(fresnel * geometry / denominator) * fresnel;
}

light_accumulator main(float4 position_on_screen : SV_POSITION)
{
    // Alpha counts the full mip chain from the face size. 0.26g supplies
    // the last stored index, which excludes the missing tail.
    uint width, height;
    t_probe_cubemap.GetDimensions(width, height);
    float num_mips = log2((float)width) + 1.f;

    float2 tc = position_on_screen.xy * screen_res.zw;
    float2 e = t_normal.SampleLevel(s_normal, tc, 0).xy * 4.f - 2.f;
    float f = dot(e, e);
    float3 view_normal = normalize(float3(e * sqrt(abs(1.f - f * 0.25f)), f * 0.5f - 1.f));
    float3 normal = normalize(mul((float3x3)m_V2W, view_normal));
    float depth = t_position.SampleLevel(s_position, tc, 0).x;
    float3 ray = float3(s_eye_ray_corner.xy * (1.f - tc * 2.f) / s_eye_ray_corner.z, 1.f);
    float3 position = mul(m_V2W, float4(ray * depth, 1.f));
    float4 parameters = t_parameters.SampleLevel(s_accumulator, tc, 0);
    float roughness = parameters.y;
    float3 view = normalize(eye_position - position);
    float3 reflected = -reflect(view, normal);
    float3 direction = lerp(normalize(normal + reflected), reflected, pow(1.f - roughness, 0.8f));
    float3 mirror = normalize(direction);
    float3 light = lerp(mirror, normalize(normal + mirror), roughness);
    float vh = saturate(dot(view, normalize(light + view)));
    float fresnel = parameters.x + (1.f - parameters.x) * pow(1.f - vh, 5.f);
    float3 diffuse = min(diffuse_probe(normal, num_mips - 2.f) * color_parameters.x, 10.f);
    diffuse *= 1.f - fresnel * (1.f - roughness);

    float nv = dot(normal, view);
    float nl = dot(normal, light);
    float spec = dot(direction, normal) < 0.f ? 1.f : specular_factor(nv, nl, vh, fresnel, roughness);
    float mip = (1.f - sqrt(2.f / (roughness + 2.f))) * 4.f * pow(saturate(nv), 0.2f) * num_mips;
    // Interpolate after decoding each texel, as in the original shader.
    float3 lower = decode_probe(t_probe_cubemap.SampleLevel(s_base, direction, floor(mip)));
    float3 upper = decode_probe(t_probe_cubemap.SampleLevel(s_base, direction, floor(mip) + 1.f));
    float3 radiance = lerp(lower, upper, frac(mip));
    float visibility = reflection_visibility(position, direction, depth);
    // Decode 0.11e visibility. The native apply pass multiplies diffuse
    // by the filtered R8 sample after all probes. Specular is separate.
    diffuse *= 2.5f;
    float ao = saturate(t_ssao_accumulator.SampleLevel(s_linear, tc, 0).x * 2.5f);
    float3 specular = radiance * spec * (1.f - roughness * roughness * roughness)
                    * lerp(roughness, 1.f, visibility) * pow(ao, 5.f) * color_parameters.y;

#if BOX
    float3 p = mul(world_to_outer_probe, float4(position, 1.f)).xyz;
    float3 s = 1.f - smoothstep(inner_cube_side_sizes, outer_cube_side_sizes, outer_cube_side_sizes * abs(p));
    float weight = s.x * s.y * s.z;
#else
    // 0.26g scales the radius by 0.98 before upload (0x180EEF).
    // Applying the scale again inverts the 300 m rain probe's falloff.
    float weight = 1.f - smoothstep(inner_radius, light_range, length(probe_location - position));
#endif
    light_accumulator result;
    result.diffuse = float4(diffuse, weight);
    result.specular = float4(min(specular, 4.f), weight);
    return result;
}
