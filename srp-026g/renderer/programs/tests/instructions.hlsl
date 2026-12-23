// One small program for each instruction, for instructions.rs. compile.sh turns every line that starts with
// PS( or VS( into tests/compiled/<name>.dxbc, with the game's own compiler:
//   PS(name, model, type of the result, expression)
#define PS(name, model, type, expression) type name() : SV_Target { return expression; }

cbuffer given
{
    float4 a, b, c;
    uint4 i, j, k;
    float4 rows[3];
};

static const float4 numbers[4] = { { 1, 2, 3, 4 }, { 5, 6, 7, 8 }, { 9, 10, 11, 12 }, { 13, 14, 15, 16 } };

Texture2D flat;
Texture3D volume;
TextureCube cube;
Texture2DArray layers;
Buffer<float4> list;
Texture2D<float> depths;
SamplerState plain;
SamplerComparisonState comparing;

PS(p_add, ps_4_0, float4, a + b)
PS(p_mul, ps_4_0, float4, a * b)
PS(p_mad, ps_4_0, float4, a * b + c)
PS(p_div, ps_4_0, float4, a / b)
PS(p_min, ps_4_0, float4, min(a, b))
PS(p_max, ps_4_0, float4, max(a, b))
PS(p_dp2, ps_4_0, float4, dot(a.xy, b.xy))
PS(p_dp3, ps_4_0, float4, dot(a.xyz, b.xyz))
PS(p_dp4, ps_4_0, float4, dot(a, b))
PS(p_square, ps_4_0, float4, dot(a.xyz * b.x + c.xyz, a.xyz * b.x + c.xyz))
PS(p_exp, ps_4_0, float4, exp2(a))
PS(p_log, ps_4_0, float4, log2(a))
PS(p_sqrt, ps_4_0, float4, sqrt(a))
PS(p_rsq, ps_4_0, float4, rsqrt(a))
PS(p_rcp, ps_5_0, float4, rcp(a))
PS(p_frc, ps_4_0, float4, frac(a))
PS(p_round_ne, ps_4_0, float4, round(a))
PS(p_round_ni, ps_4_0, float4, floor(a))
PS(p_round_pi, ps_4_0, float4, ceil(a))
PS(p_round_z, ps_4_0, float4, trunc(a))
PS(p_mul_sat, ps_4_0, float4, saturate(a * b))
PS(p_mov, ps_4_0, float4, a.wzyx)
PS(p_mov_signs, ps_4_0, float4, float4(-a.x, abs(a.y), -abs(a.z), -a.w))
PS(p_movc, ps_4_0, float4, i ? a : b)

PS(p_lt, ps_4_0, uint4, a < b ? 0xffffffff : 0)
PS(p_ge, ps_4_0, uint4, a >= b ? 0xffffffff : 0)
PS(p_eq, ps_4_0, uint4, a == b ? 0xffffffff : 0)
PS(p_ne, ps_4_0, uint4, a != b ? 0xffffffff : 0)
PS(p_ieq, ps_4_0, uint4, i == j ? 0xffffffff : 0)
PS(p_ine, ps_4_0, uint4, i != j ? 0xffffffff : 0)
PS(p_ilt, ps_4_0, uint4, (int4) i < (int4) j ? 0xffffffff : 0)
PS(p_ige, ps_4_0, uint4, (int4) i >= (int4) j ? 0xffffffff : 0)
PS(p_ult, ps_4_0, uint4, i < j ? 0xffffffff : 0)
PS(p_uge, ps_4_0, uint4, i >= j ? 0xffffffff : 0)

PS(p_and, ps_4_0, uint4, i & j)
PS(p_or, ps_4_0, uint4, i | j)
PS(p_xor, ps_4_0, uint4, i ^ j)
PS(p_not, ps_4_0, uint4, ~i)
PS(p_ishl, ps_4_0, uint4, i << j)
PS(p_ishr, ps_4_0, uint4, (int4) i >> (int4) j)
PS(p_ushr, ps_4_0, uint4, i >> j)
PS(p_iadd, ps_4_0, uint4, i + j)
PS(p_isub, ps_4_0, uint4, i - j)
PS(p_imul, ps_4_0, uint4, (int4) i * (int4) j)
PS(p_imad, ps_4_0, uint4, (int4) i * (int4) j + (int4) k)
PS(p_ineg, ps_4_0, uint4, -(int4) i)
PS(p_imin, ps_4_0, uint4, min((int4) i, (int4) j))
PS(p_imax, ps_4_0, uint4, max((int4) i, (int4) j))
PS(p_umin, ps_4_0, uint4, min(i, j))
PS(p_umax, ps_4_0, uint4, max(i, j))
PS(p_udiv, ps_4_0, uint4, i / j)
PS(p_udiv_rest, ps_4_0, uint4, i % j)
PS(p_ftoi, ps_4_0, uint4, (int4) a)
PS(p_ftou, ps_4_0, uint4, (uint4) a)
PS(p_itof, ps_4_0, float4, (int4) i)
PS(p_utof, ps_4_0, float4, i)

// Reads by a computed index: constants, the numbers in the code, an array of registers.
PS(p_row, ps_4_0, float4, rows[i.x])
PS(p_table, ps_4_0, float4, numbers[i.x])
float4 filled()
{
    float4 kept[3];
    for (uint n = 0; n < 3; ++n)
        kept[n] = a * n;
    return kept[i.x];
}
PS(p_array, ps_4_0, float4, filled())

PS(p_sample_l, ps_4_0, float4, flat.SampleLevel(plain, a.xy, a.z, int2(-3, 5)).wzyx)
PS(p_sample_d, ps_4_0, float4, volume.SampleGrad(plain, a.xyz, b.xyz, c.xyz))
PS(p_sample_c_lz, ps_4_0, float4, depths.SampleCmpLevelZero(comparing, a.xy, a.z))
PS(p_ld, ps_4_0, float4, flat.Load(i.xyz, int2(1, -2)))
PS(p_ld_buffer, ps_4_0, float4, list.Load(i.x))
PS(p_ld_layers, ps_4_0, float4, layers.Load(i, int2(1, -2)))
uint4 extent()
{
    uint width, height, levels;
    flat.GetDimensions(i.x, width, height, levels);
    return uint4(width, height, levels, 0);
}
PS(p_resinfo, ps_4_0, uint4, extent())

// Inputs, and what differs between the pixels of a quad.
#undef PS
#define PS(name, model, type, expression) \
    type name(float4 position : SV_Position, float4 t : TEXCOORD0, float2 s : TEXCOORD1, bool front : SV_IsFrontFace) : SV_Target \
    { return expression; }

PS(p_inputs, ps_4_0, float4, float4(position.x, t.y, s.x, s.y))
PS(p_front, ps_4_0, float4, front ? a : b)
PS(p_deriv_rtx, ps_4_0, float4, ddx(t))
PS(p_deriv_rty, ps_4_0, float4, ddy(t))
PS(p_sample, ps_4_0, float4, cube.Sample(plain, t.xyz))
PS(p_sample_b, ps_4_0, float4, flat.SampleBias(plain, t.xy, a.x))

float4 waves(float x)
{
    float s, c;
    sincos(x, s, c);
    return float4(s, c, 0, 0);
}
PS(p_sincos, ps_4_0, float4, waves(t.x))

float4 dropped(float4 t)
{
    if (t.x < 0)
        discard;
    return t.x;
}
PS(p_discard, ps_4_0, float4, dropped(t))

// Whether a pixel is kept, and which way it goes, hang on a logarithm that is no whole number.
float4 undecided(float4 t)
{
    float x = log2(t.x);
    if (x < t.y)
        discard;
    [branch] if (x < t.z)
        return rows[i.x];
    return rows[j.x];
}
PS(p_open, ps_4_0, float4, undecided(t))

float4 branched(float4 t)
{
    float4 sum = 0;
    [branch] if (t.x < 1)
    {
        [loop] for (int n = 0; n < 8; ++n)
            sum += rows[n % 3] * t.y;
    }
    else
        sum = t.x;
    return sum;
}
PS(p_if, ps_4_0, float4, branched(t))

// Leaves the inner loop, the outer one and the program after a number of turns that each pixel chooses.
float4 turned(float4 t)
{
    float turns = 0;
    [loop] for (int outer = 0; outer < 4; ++outer)
    {
        [loop] for (int inner = 0; inner < 4; ++inner)
        {
            if (turns >= t.y)
                return float4(turns, 1, outer, inner);
            if (inner >= t.x)
                break;
            ++turns;
        }
        turns += 16;
        if (outer >= t.z)
            break;
    }
    return float4(turns, 0, 0, 0);
}
PS(p_loop, ps_4_0, float4, turned(t))

struct deep
{
    float4 colour : SV_Target;
    float depth : SV_Depth;
};
#undef PS
#define PS(name, model, type, expression) type name(float4 t : TEXCOORD0) { return expression; }
deep deepened(float4 t)
{
    deep result = { t, t.x };
    return result;
}
PS(p_depth, ps_4_0, deep, deepened(t))

#define VS(name, model, type, expression) type name(float4 at : POSITION, uint number : SV_InstanceID) : SV_Position { return expression; }
VS(v_instance, vs_4_0, float4, at + rows[number])
