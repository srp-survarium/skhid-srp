// Patch 634: the picture's pass of a mission's short scenes (docs/notes/client_patch.md). It draws over the whole
// frame before the post-process, twice: the shot's lamp on what the frame shows, then what is out of focus.
// compile.py makes rust/patches/src/vostok/film_shaders.rs of it; change neither one alone.

cbuffer film : register(b0)
{
    float4 lens;       // focus in metres, aperture, tangents of half the picture's width and height
    float4 frame;      // width and height in pixels, the largest circle's radius in pixels
    float4 lamp_at;    // the lamp as the camera has it (x right, y up, z ahead), how far it reaches
    float4 lamp_colour;
};

Texture2D<float4> picture : register(t0);
Texture2D<float> depth_of : register(t1);   // metres along the camera's way, 0 where nothing was drawn
Texture2D<float2> normal_of : register(t2); // the G-buffer's packed normal
Texture2D<float4> albedo_of : register(t3);
SamplerState linear_clamp : register(s0);

struct Whole
{
    float4 position : SV_Position;
    float key : KEY; // how bright the picture is, as a whole
};

float brightness(float3 colour)
{
    return dot(colour, float3(0.2126, 0.7152, 0.0722));
}

// one triangle over the whole picture
Whole whole(uint id : SV_VertexID)
{
    Whole o;
    float2 uv = float2((id << 1) & 2, id & 2);
    o.position = float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
    float sum = 0;
    for (int y = 0; y < 6; ++y)
        for (int x = 0; x < 8; ++x)
        {
            int3 at = int3((float2(x, y) + 0.5) / float2(8, 6) * frame.xy, 0);
            sum += log(brightness(picture.Load(at).rgb) + 0.01);
        }
    o.key = exp(sum / 48);
    return o;
}

float depth_at(float2 pixel)
{
    float d = depth_of.Load(int3(pixel, 0));
    return d > 0.01 ? d : 1000; // the sky
}

float4 lamp(Whole i) : SV_Target
{
    int3 p = int3(i.position.xy, 0);
    float4 colour = picture.Load(p);
    float d = depth_of.Load(p);
    if (d <= 0.01)
        return colour;
    float2 uv = i.position.xy / frame.xy;
    float3 place = d * float3((2 * uv.x - 1) * lens.z, (1 - 2 * uv.y) * lens.w, 1);
    float3 to = lamp_at.xyz - place;
    float far = length(to);
    float reach = saturate(1 - far * far / (lamp_at.w * lamp_at.w));
    if (reach <= 0)
        return colour;
    float2 f2 = normal_of.Load(p) * 4 - 2;
    float f = dot(f2, f2);
    float3 n = float3(f2 * sqrt(saturate(1 - f / 4)), f / 2 - 1);
    // it wraps a little round a face, as a lamp's light does that the walls give back
    float turned = saturate((dot(n, to / max(far, 0.001)) + 0.3) / 1.3);
    // its strength is told against how bright the whole picture is, so it looks alike by day and by night
    float key = clamp(i.key, 0.02, 0.6);
    // A night frame as a whole is near black (the key's floor), a lamp's colour is squared and a face is dark: by 60 a
    // plain lamp a metre off lights a face about as a camp fire two metres off does; by 4 it could not be seen.
    float3 given = lamp_colour.rgb * (reach * reach * turned * key * 60);
    colour.rgb += (albedo_of.Load(p).rgb + 0.02) * given;
    return colour;
}

float circle(float d)
{
    return min(lens.y * abs(1 / lens.x - 1 / d) * frame.y, frame.z);
}

static const int TAPS = 72;

float4 soften(Whole i) : SV_Target
{
    float2 here = i.position.xy;
    float4 centre = picture.Load(int3(here, 0));
    float d = depth_at(here);
    float own = circle(d);
    float3 sum = centre.rgb;
    float weights = 1;
    // taps spread evenly over the largest circle, by the golden angle
    for (int tap = 0; tap < TAPS; ++tap)
    {
        float far = sqrt((tap + 0.5) / TAPS) * frame.z;
        float s, c;
        sincos(tap * 2.39996323, s, c);
        float2 there = here + float2(c, s) * far;
        float2 at = clamp(there, 0.5, frame.xy - 0.5);
        float theirs_d = depth_at(at);
        float theirs = circle(theirs_d);
        // what is behind does not spread over what is nearer and sharper
        if (theirs_d > d)
            theirs = min(theirs, own);
        float weight = saturate(theirs - far + 1.5);
        sum += picture.SampleLevel(linear_clamp, at / frame.xy, 0).rgb * weight;
        weights += weight;
    }
    return float4(sum / weights, centre.a);
}
