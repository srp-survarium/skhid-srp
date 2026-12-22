// Restore linear-light chromaticity after mapping luminance. Compress
// all channels by the same amount as the brightest one approaches 1.
// With P = peak and Y = mapped grey, the new peak's eighth power is
// P^8 / (1 + P^8 - Y^8). Neutral colours keep their curve exactly.
float filmic_eighth(float x)
{
    float square = x * x;
    float fourth = square * square;
    return fourth * fourth;
}

float3 filmic_gamut(float3 colour, float grey)
{
    float peak = max(colour.r, max(colour.g, colour.b));
    float excess = max(0, filmic_eighth(peak) - filmic_eighth(grey));
    return colour * pow(1 + excess, -0.125);
}

float filmic_luminance(float3 rgb)
{
    return dot(rgb, float3(0.2125, 0.7154, 0.0721));
}
