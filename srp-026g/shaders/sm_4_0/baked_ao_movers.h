// baked_ao_movers.h: the shade of what is not in the map's bake, from what the frame shows of it (patch 446,
// docs/notes/baked-ao.md 7). Shared by the half-resolution search (baked_ao_movers.ps) and by the draw after it
// (baked_ao_resolve.ps), for a pixel none of whose searched neighbours is on its surface.
//
// A pixel is in the bake when its triangle's record is not 0 (ao_grid::surface): its shade on others is in the
// texels and grids already, and it is passed over here. Of the rest the class (patch 450, the object motion
// target's third channel) leaves out two: the first person, drawn through a projection of its own at the front of
// the depth range, so where the depth puts it is not where it is; and grass, which casts none. What is left is a
// player, a prop, a door, a breakable lamp: an occluder this search counts and the bake does not.
//
// Each tap that lands on one is a piece of a real surface: its place by its depth, the way it faces by its normal,
// its size by the ring of the view the tap stands for. It takes from the receiver the share of the cosine-weighted
// half sphere such a piece covers (a disc's form factor), less with distance by the bake's own rule. Nothing is
// supposed of what the view does not show: a piece blocks light whichever of its sides is seen. A closed body
// covers the same directions with the side towards the receiver as with the side away from it, so the two sides are
// summed apart and the larger is the answer; their sum would count the body twice.

float4 baked_ao_stitch;         // x 1 to search, y and z the bake's distances: closed within, open from

#define TAPS 24
#define FIRST_PERSON 3
#define GRASS 4
#define PI 3.14159265

Texture2D<uint> t_surface_id : register(t44);
Texture2D<float4> t_class : register(t50);

uint class_at(int3 pixel)
{
    return uint(t_class.Load(pixel).z + 0.5);
}

// The view-space point at the centre of pixel `at`, `z` ahead (x right, y up).
float3 place_at(float2 at, float z, float2 size)
{
    float2 ndc = (at + 0.5) / size * float2(2, -2) + float2(-1, 1);
    return float3(ndc / float2(m_P[0][0], m_P[1][1]), 1) * z;
}

// The G-buffer's normal (Lambert azimuthal, view space, z negated), as ssao_contact.ps decodes it.
float3 facing_at(int3 pixel)
{
    float2 e = t_normal.Load(pixel).xy * 4 - 2;
    float f = dot(e, e);
    return normalize(float3(e * sqrt(abs(1 - f * 0.25)), -(1 - f * 0.5)));
}

// Adds what one cell (of 16) of the pattern finds around pixel `at`, the surface point `p` of normal `n`: the
// blocked share (w) and its mean direction times it (xyz), for the pieces seen from their side towards `p` and for
// those seen from the other. A ring of the view to a tap, their turns the golden angle; the cells turn and shift it.
void search(float2 at, float3 p, float3 n, uint cell, float2 size, inout float4 towards, inout float4 away)
{
    float turn = (((7 * cell) & 15) + 0.5) * (2 * PI / 16);
    float jitter = (((11 * cell) & 15) + 0.5) / 16;
    // The view plane one metre ahead: how far the reach goes on it, and pixels to its metre.
    float reach = baked_ao_stitch.z / p.z;
    float2 pixels = float2(m_P[0][0], -m_P[1][1]) * 0.5 * size;
    [loop] for (int k = 0; k < TAPS; ++k)
    {
        float inner = k / float(TAPS);
        float outer = (k + 1) / float(TAPS);
        float along = (k + jitter) / float(TAPS);
        float a = turn + k * 2.3999632;
        float2 tap = floor(at + 0.5 + float2(cos(a), sin(a)) * (along * along * reach) * pixels);
        // Past the view's edge nothing is known.
        [branch] if (all(tap >= 0) && all(tap < size) && any(tap != at))
        {
            int3 pixel = int3(tap, 0);
            [branch] if (t_surface_id.Load(pixel) == 0)
            {
                float z = t_position.Load(pixel).x;
                uint kind = class_at(pixel);
                [branch] if (z > 0 && kind != FIRST_PERSON && kind != GRASS)
                {
                    float3 q = place_at(tap, z, size);
                    float3 way = q - p;
                    float d2 = max(dot(way, way), 1e-6), d = sqrt(d2);
                    way /= d;
                    float3 m = facing_at(pixel);
                    // The ring's share of the plane one metre ahead, laid on the surface at q. An edge-on piece is
                    // taken as if seen 6 degrees off its plane: its normal is not finer than that.
                    float ring = PI * reach * reach * (outer * outer * outer * outer - inner * inner * inner * inner);
                    float area = ring * z * z * z / max(abs(dot(m, q)), 0.1 * length(q));
                    float turned = dot(m, way);
                    float covered = saturate(dot(n, way)) * abs(turned) * area / (PI * d2 + area)
                                  * (1 - smoothstep(baked_ao_stitch.y, baked_ao_stitch.z, d));
                    float4 share = float4(way, 1) * covered;
                    towards += turned < 0 ? share : 0;
                    away += turned < 0 ? 0 : share;
                }
            }
        }
    }
}

// The larger of the two sides of `cells` searched cells, at most the whole half sphere.
float4 found(float4 towards, float4 away, float cells)
{
    float4 larger = (towards.w > away.w ? towards : away) / cells;
    return larger / max(larger.w, 1);
}
