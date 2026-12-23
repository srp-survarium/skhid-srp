#include "filmic_colour.h"

// The build reads the active key, floor, ceiling, exposure law and
// optional lens attenuation from the lighting pack for this quality.
struct Curve
{
    float low, high, key, falloff;
    bool reciprocal;
};

Curve curve(float low, float high, float key, float falloff, bool reciprocal)
{
    Curve p = {low, high, key, falloff, reciprocal};
    return p;
}

#include "filmic_profiles.h"

// A luminance shoulder 1 - (1 + x/8)^-8. Match the old slope at black,
// taper more gradually at high exposure. Factor the subtraction to
// retain very dark values even when 1 + x/8 rounds to 1.
float shoulder(float x)
{
    float eighth = x * 0.125;
    float t = 1 / (1 + eighth);
    float t2 = t * t;
    return eighth * t * (1 + t) * (1 + t2) * (1 + t2 * t2);
}

// The game runs 1 - exp(-c x^1.2) on red, green and blue apart. That is its
// colour: from black up a channel's gain over the light grows, so a bright
// channel draws away from a dark one. Where the curve's tangent runs through
// black (u = c x^1.2 = 0.3542, the root of 1.2 u = exp(u) - 1) the gain is at
// its highest, and past it the shoulder washes the colour out. Go on along
// that tangent instead: there the channels keep the light's own ratios.
static const float TANGENT = 0.3542073;

float3 game_colour(float3 light, float coefficient)
{
    float tangent = pow(abs(TANGENT / coefficient), 1 / 1.2);
    float3 mapped = 1 - exp(-coefficient * pow(min(light, tangent), 1.2));
    return mapped * max(1, light / tangent);
}

float3 filmic_tone(float3 colour, float average, float2 uv)
{
    Curve p = selected_curve(atmosphere_parameters3.w);
    float2 radius = (uv - 0.5) * p.falloff;
    float lens = 1 / (1 + dot(radius, radius));
    float mean = max(average, 0.001);
    float k = 1.03 - 2 / ((2 + log10(mean + 1)) * 20);
    float capped = clamp(average, p.low, p.high);
    float gain = pow(max(k / (p.reciprocal ? capped : mean), 0.0001),
                     p.reciprocal ? (1.0 / 6.0) : 0.2);
    float coefficient = p.key / (10 * capped + (p.reciprocal ? 0 : 1.000001));

    float3 light = max(0, colour) * (lens * lens * gain);
    float grey = shoulder(coefficient * pow(filmic_luminance(light), 1.2));
    float3 chroma = game_colour(light, coefficient);
    return filmic_gamut(chroma * (grey / max(1e-8, filmic_luminance(chroma))), grey);
}
