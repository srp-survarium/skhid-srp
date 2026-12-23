// baked_ao_shapes.h: what the things that are not in a map's bake (players, corpses, items, weapons, breakable
// fixtures) close of a point's half sphere, from their shapes and poses alone (docs/notes/baked-ao.md, 7). Patch 446
// writes the shapes of the frame's pose into t_movers; nothing here reads the picture.
//
// The arithmetic is ao-bake's `movers` module's, which `mover-check` holds against counted rays: the integral of
// the directions a shape fills is a sum over the arcs that bound it, exact for a capsule of two radii and a box;
// where the horizon cuts it, it is taken for the round cap of the same integral.
//
// t_movers, a list of float4 in rows of MOVER_ROW:
//   0        x the first tile's place; y how many things reach the whole screen; z the first of their numbers
//   a thing  xyz the centre of a ball around it, w how far from there it can close anything
//            x its capsules' place, y how many; z its boxes' place, w how many
//            x the number of the person it is, 0 none
//   a capsule  xyz, w: one end and its radius; the other
//   a box    xyz its centre, w the share of the rays through it that it stops; three half sides, w 1 / its square
//   a tile   x the first of its things' numbers, y how many
//   numbers  four a place: the things' places
// A place counts float4s; "the first of the numbers" counts single floats.

// Who a point takes the shade of: everything's, or a person's alone by its number (from 1).
#define EVERYTHING 0

// xy the frame in tiles, not whole ones (0: nothing to cast); zw the bake's rule of distance: full to, none from.
float4 baked_ao_movers;

Texture2D<float4> t_movers : register(t50);

#define MOVER_ROW 512
#define MOVER_PI 3.14159265
// The power one thing's parts are summed with (ao_grid::movers::PERSON_POWER).
#define MOVER_POWER 1.35

float4 mover_at(uint place)
{
    return t_movers.Load(int3(place % MOVER_ROW, place / MOVER_ROW, 0));
}

float mover_number(uint at)
{
    return mover_at(at / 4)[at & 3];
}

// The angle between two unit vectors over its sine: 1 for the same direction.
float over_sine(float cosine)
{
    float c = clamp(cosine, -0.99999, 0.99999);
    return acos(c) * rsqrt(1 - c * c);
}

// How far the point the ends are measured from is off the capsule, negative inside.
float capsule_distance(float4 a, float4 b)
{
    float3 along = b.xyz - a.xyz;
    float size = max(length(along), 1e-4);
    float3 axis = along / size;
    float up = -dot(a.xyz, axis);
    float beside = length(a.xyz + axis * up);
    float lean = (a.w - b.w) / size;
    float at = clamp(up + beside * lean * rsqrt(max(1 - lean * lean, 1e-4)), 0, size);
    return length(a.xyz + axis * at) - (a.w + (b.w - a.w) * at / size);
}

// One end's arc: `centre` it, of length `size` and radius over it `sine`; `tangent` where a plane through the point
// touches it; `other` the other end.
float3 capsule_end(float3 centre, float size, float sine, float3 tangent, float3 other)
{
    float3 axis = centre / size;
    float cosine = sqrt(1 - sine * sine);
    float3 outward = -normalize(other - axis * dot(other, axis));
    float c = clamp(dot(tangent, outward) / (size * cosine * sine), -1, 1);
    return axis * (acos(c) * sine * sine) - outward * (sine * cosine * sqrt(1 - c * c));
}

float3 capsule_directions(float4 a, float4 b, float distance)
{
    // Inside, the capsule shrunk until the point is on it: a mesh lies a little in or out of the one fitted to it.
    float shrink = max(1e-4 - distance, 0);
    float2 size = float2(length(a.xyz), length(b.xyz));
    float2 radius = clamp(float2(a.w, b.w) - shrink, 1e-3, 0.9999 * size);
    float2 sine = radius / size;
    float3 across = cross(a.xyz, b.xyz);
    float area = dot(across, across);
    float along = dot(a.xyz, b.xyz);
    float3 g = (a.xyz * (radius.y * along - radius.x * size.y * size.y) + b.xyz * (radius.x * along - radius.y * size.x * size.x))
             / max(area, 1e-12);
    float gg = dot(g, g);
    // Where one end is seen inside the other, the larger one alone.
    float3 f = sine.x > sine.y ? a.xyz / size.x * (MOVER_PI * sine.x * sine.x) : b.xyz / size.y * (MOVER_PI * sine.y * sine.y);
    [branch] if (area > 1e-6 * size.x * size.x * size.y * size.y && gg < 1)
    {
        // The plane through the point that touches both ends; the other mirrors it.
        float3 plane_normal = g + across * sqrt((1 - gg) / area);
        float3 ta = a.xyz + plane_normal * radius.x;
        float3 tb = b.xyz + plane_normal * radius.y;
        float2 reach = size * sqrt(1 - sine * sine);
        f = -g * acos(clamp(dot(ta, tb) / (reach.x * reach.y), -1, 1))
          + capsule_end(a.xyz, size.x, sine.x, ta, b.xyz)
          + capsule_end(b.xyz, size.y, sine.y, tb, a.xyz);
    }
    return f;
}

// `to` its centre from the point, `half_sides` its three half sides, `local` the point in them (a face at 1).
float3 box_directions(float3 to, float3x3 half_sides, float3 local)
{
    float3 sum = 0;
    [loop] for (uint edge = 0; edge < 12; ++edge)
    {
        uint axis = edge >> 2;
        uint u = axis == 2 ? 0 : axis + 1;
        uint w = axis == 0 ? 2 : axis - 1;
        float su = (edge & 1) ? 1 : -1;
        float sw = (edge & 2) ? 1 : -1;
        // On the outline when one of its two faces is seen.
        [branch] if ((su * local[u] > 1) != (sw * local[w] > 1))
        {
            float3 middle = to + half_sides[u] * su + half_sides[w] * sw;
            float3 from = normalize(middle - half_sides[axis]);
            float3 till = normalize(middle + half_sides[axis]);
            float3 arc = cross(from, till) * (0.5 * over_sine(dot(from, till)));
            sum += dot(arc, to) < 0 ? -arc : arc;
        }
    }
    return sum;
}

// The cosine-weighted share of the half sphere over `normal` that a shape of directions `f` closes.
float closed_share(float3 f, float3 normal)
{
    float size = max(length(f), 1e-9);
    float sine2 = min(size / MOVER_PI, 1);
    float sine = sqrt(sine2);
    float up = dot(f, normal) / size;
    float cot = sqrt((1 - sine2) / max(sine2, 1e-9));
    float k = sqrt(saturate(1 - up * up / max(sine2, 1e-9)));
    float cut = (up * acos(clamp(-up * cot * rsqrt(max(1 - up * up, 1e-9)), -1, 1)) - cot * k) * sine2 + atan(k / max(cot, 1e-6));
    return up >= sine ? sine2 * up : up <= -sine ? 0 : saturate(cut / MOVER_PI);
}

float in_reach(float distance)
{
    return 1 - smoothstep(baked_ao_movers.z, baked_ao_movers.w, distance);
}

// What one side of a surface takes of the things around it.
struct Side
{
    float received;     // what the bake leaves open
    float3 blocked;     // the bake's blocked directions' mean along the surface
    float left;         // the share of `received` the things leave
    float3 towards;     // the directions they close, summed (map frame)
};

// What one thing's parts close of a side: their shares' powers summed, and their directions.
struct Closed
{
    float sum;
    float3 directions;
};

void close(inout Closed closed, float3 f, float near, float3 normal)
{
    closed.sum += pow(max(closed_share(f, normal) * near, 1e-9), MOVER_POWER);
    closed.directions += f * near;
}

// Takes what a thing closes of what the bake leaves open off the side.
void take(Closed closed, inout Side side)
{
    [branch] if (dot(closed.directions, closed.directions) > 0 && side.received > 0)
    {
        float share = saturate(pow(max(closed.sum, 1e-9), 1 / MOVER_POWER));
        float3 from = normalize(closed.directions);
        // What the bake leaves open that way: the plane through its share and its blocked directions' mean.
        float open = saturate(side.received - 4 * dot(side.blocked, from));
        float taken = min(share * open, side.received);
        side.left *= 1 - taken / max(side.received, 1e-4);
        side.towards += taken * from;
    }
}

bool over(float4 a, float4 b, float3 normal)
{
    return max(dot(a.xyz, normal) + a.w, dot(b.xyz, normal) + b.w) > 0;
}

// One thing at `place`, off the side of `normal` and, with `both`, off the other's too: its shapes are the same from
// both, only the half sphere over the surface is another.
void cast_thing(uint place, float3 world, float3 normal, uint whose, const bool both, inout Side seen, inout Side other)
{
    float4 ball = mover_at(place);
    ball.xyz -= world;
    [branch] if (dot(ball.xyz, ball.xyz) < ball.w * ball.w && (whose == EVERYTHING || whose == (uint)mover_at(place + 2).x))
    {
        uint4 parts = (uint4)mover_at(place + 1);
        Closed front = (Closed)0;
        Closed back = (Closed)0;
        [loop] for (uint i = 0; i < parts.y; ++i)
        {
            float4 a = mover_at(parts.x + 2 * i);
            float4 b = mover_at(parts.x + 2 * i + 1);
            a.xyz -= world;
            b.xyz -= world;
            float distance = capsule_distance(a, b);
            float near = in_reach(distance);
            bool before = over(a, b, normal);
            bool behind = both && over(a, b, -normal);
            [branch] if (near > 0 && (before || behind))
            {
                float3 f = capsule_directions(a, b, distance);
                [branch] if (before)
                    close(front, f, near, normal);
                [branch] if (behind)
                    close(back, f, near, -normal);
            }
        }
        [loop] for (uint j = 0; j < parts.w; ++j)
        {
            uint at = parts.z + 4 * j;
            float4 centre = mover_at(at);
            float4 x = mover_at(at + 1);
            float4 y = mover_at(at + 2);
            float4 z = mover_at(at + 3);
            float3 to = centre.xyz - world;
            float3 local = -float3(dot(to, x.xyz) * x.w, dot(to, y.xyz) * y.w, dot(to, z.xyz) * z.w);
            float3 past = max(abs(local) - 1, 0);
            float near = centre.w * in_reach(length(past * rsqrt(float3(x.w, y.w, z.w))));
            [branch] if (near > 0)
            {
                float3 f = box_directions(to, float3x3(x.xyz, y.xyz, z.xyz), local);
                // Inside: all of the half sphere (no edge is on the outline there).
                bool inside = all(abs(local) < 1);
                close(front, inside ? normal * MOVER_PI : f, near, normal);
                [branch] if (both)
                    close(back, inside ? -normal * MOVER_PI : f, near, -normal);
            }
        }
        take(front, seen);
        [branch] if (both)
            take(back, other);
    }
}

// Everything of `whose` that reaches the pixel, off the side of `normal` and, with `both`, off the other's too.
void movers(float2 tc, float3 world, float3 normal, uint whose, const bool both, inout Side seen, inout Side other)
{
    [branch] if (baked_ao_movers.x > 0 && (seen.received > 0 || (both && other.received > 0)))
    {
        uint3 head = (uint3)mover_at(0).xyz;
        [loop] for (uint i = 0; i < head.y; ++i)
            cast_thing((uint)mover_number(head.z + i), world, normal, whose, both, seen, other);
        uint2 tile = (uint2)(tc * baked_ao_movers.xy);
        uint2 run = (uint2)mover_at(head.x + tile.y * (uint)ceil(baked_ao_movers.x) + tile.x).xy;
        [loop] for (uint j = 0; j < run.y; ++j)
            cast_thing((uint)mover_number(run.x + j), world, normal, whose, both, seen, other);
    }
}
