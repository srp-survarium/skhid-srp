// Project the plates in surface coordinates. Keep the donor normal map,
// crevice shadows, burnished spots and the facets where pigment would chip.
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <png.h>
#include <stdexcept>
#include <vector>
using namespace std;
struct Vec {
    float x, y, z;
    Vec operator+(Vec q) const { return {x + q.x, y + q.y, z + q.z}; }
    Vec operator-(Vec q) const { return {x - q.x, y - q.y, z - q.z}; }
    Vec operator*(float f) const { return {x * f, y * f, z * f}; }
    float lum() const { return x * .26f + y * .62f + z * .12f; }
};
constexpr Vec white{1, 1, 1};
float dot(Vec a, Vec b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
float sat(float x) { return min(1.f, max(0.f, x)); }
float smooth(float l, float h, float x) {
    float y = sat((x - l) / (h - l));
    return y * y * (3 - 2 * y);
}
Vec mix(Vec a, Vec b, float t) { return a + (b - a) * t; }
using Byte = uint8_t;
struct RGB {
    Byte r, g, b;
    Vec v() const { return {float(r), float(g), float(b)}; }
};
struct Plate {
    size_t w, h;
    vector<RGB> bytes;
    Plate(string path) {
        png_image p{};
        p.version = PNG_IMAGE_VERSION;
        if (!png_image_begin_read_from_file(&p, path.c_str()))
            throw runtime_error(path);
        p.format = PNG_FORMAT_RGB;
        w = p.width;
        h = p.height;
        bytes.resize(w * h);
        if (!png_image_finish_read(&p, nullptr, bytes.data(), 0, nullptr))
            throw runtime_error(p.message);
        png_image_free(&p);
    }
    Vec bilinear(float u, float v) const {
        u = clamp(u * 6 - .5f, 0.f, float(w - 1.01f));
        v = clamp(v * 6 - .5f, 0.f, float(h - 1.01f));
        int x = u, y = v;
        auto p = &bytes[y * w + x];
        return mix(mix(p->v(), p[1].v(), u - x), mix(p[w].v(), p[w + 1].v(), u - x), v - y);
    }
    Vec sample(float x, float y) const {
        const float h = .075f;
        return (bilinear(x - h, y - h) + bilinear(x + h, y - h) + bilinear(x - h, y + h) +
                bilinear(x + h, y + h)) *
               .25f;
    }
};
float noise(int x, int y) {
    uint32_t b = (uint32_t(x) * 73856093u) ^ (uint32_t(y) * 19349663u);
    b = (b ^ (b >> 16)) * 2246822519u;
    b = (b ^ (b >> 13)) * 3266489917u;
    b ^= b >> 16;
    return (b >> 8) * (2.f / 16777216) - 1;
}
float grain(float x, float y) {
    int i = floorf(x), j = floorf(y);
    float s = smooth(0, 1, x - i), t = smooth(0, 1, y - j);
    return ((1 - s) * noise(i, j) + s * noise(i + 1, j)) * (1 - t) +
           ((1 - s) * noise(i, j + 1) + s * noise(i + 1, j + 1)) * t;
}
struct Point {
    float x, y, z, nx, ny, nz, piece, shared, margin;
};
struct Native {
    RGB diffuse, gloss, fresnel;
};
#include "layouts.h"
int S = 2048;
Point atlas[2048 * 2048];
Native stock[2048 * 2048];
using Maps = array<Vec, 3>;
Maps coat[2048 * 2048];
float coverage[2048 * 2048];
struct Paint {
    Plate near, far, recto, verso, top;
    Paint(string n, Panel design)
        : near(n + "-near.png"), far(n + "-far.png"), recto(n + "-recto.png"), verso(n + "-verso.png"),
          top(n + "-crest.png"), design(design), beavers(n == "3") {}
    Panel design;
    bool beavers;
    bool adapt(const Point &p, Vec &ink, float &area, float &wear) const {
        const float x = p.x, y = p.y, z = p.z, d = abs(z);
        const int id = int(p.piece);
        auto landscape = [&](UV uv, float opacity, float width = 23, float crown = 1.f) {
            auto [u, v] = uv;
            float upper = crown * smooth(.48, .91, -p.ny);
            float under = smooth(.6, .98, p.ny);
            float edge = smooth(.53, .97, abs(p.nx));
            Vec band = top.sample(u, 24 + z * 22 / width);
            ink = (z < 0 ? far : near).sample(u, v);
            ink = mix(ink, band, upper);
            ink = mix(ink, band * .42f, .82f * under);
            area = opacity * (1 - .44f * edge) * (1 - .44f * under) *
                   (1 - .65f * smooth(.37f * width, 0, d) * (1 - upper));
            wear = .22f + .2f * edge + .23f * under;
        };
        auto pool = [&](float u, float v, float width, float opacity) {
            ink = (z < 0 ? verso : recto).sample(u, v);
            area = opacity * smooth(.43 * width, .88 * width, d) * smooth(.96, .4, abs(p.ny));
            wear = .47;
        };
        auto thread = [&](float u, float width, float opacity) {
            ink = top.sample(u, 24 + z * 22 / width);
            area = opacity * (.55f + .45f * abs(p.ny));
            wear = .64;
        };
        switch (design) {
        case Panel::Ash:
            if (id == 1 || id == 2 || id == 5) {
                auto uv = warp(x, y,
                               {{-74, 0, 43, 115, 1.27},
                                {-47, 10, 43, 115, 1.27},
                                {71, 159, 43, 115, 1.27},
                                {142, 228, 48, 93, 1.28},
                                {206, 302, 42, 66, 1.12},
                                {286, 379, 42, 66, 1.12},
                                {344, 465, 41, 68, 1.18},
                                {394, 564, 44, 55, 1.14},
                                {421, 650, 42, 46, 1},
                                {506, 735, 42, 46, 1},
                                {575, 792, 42, 46, 1}});
                float border = smooth(-75, -51, x) * smooth(579, 565, x);
                if (id == 2 && y > 79)
                    border *= 1 - .76 * smooth(184, 242, x) * smooth(79, 106, y);
                landscape(uv, border);
            } else if (id == 4) {
                pool(50 + (x - 127 - (y - 129) * .16) * .88, 3 + (y - 90) * .79, 17,
                     .94 * smooth(87, 98, y) * smooth(235, 219, y));
            } else if (id == 3 || id == 8) {
                thread(205 + (x - 190) * 1.15, 11, id == 8 ? .69 : .29);
            } else
                return false;
            break;
        case Panel::Vssk:
            if (id == 3 || id == 9 || id == 0 || id == 7) {
                auto uv = warp(x, y,
                               {{-70, 0, 47, 114, 1.25},
                                {-47, 11, 47, 114, 1.25},
                                {70, 157, 47, 114, 1.25},
                                {155, 224, 43, 89, 1.22},
                                {209, 294, 43, 65, 1.15},
                                {297, 392, 43, 65, 1.15},
                                {380, 462, 44, 67, 1.14},
                                {540, 538, 44, 60, 1.05}});
                float area = smooth(-70, -45, x) * smooth(545, 521, x);
                if (id == 3 && y > 80)
                    area *= 1 - .81 * smooth(175, 235, x) * smooth(80, 113, y);
                landscape(uv, area);
            } else if (id == 6) {
                pool(50 + (x - 129 - (y - 112) * .14) * .9, 8 + (y - 94) * 1.54, 16,
                     .91 * smooth(90, 107, y) * smooth(165, 152, y));
            } else if (id == 12)
                thread(180 + x * .4, 11, .48);
            else
                return false;
            break;
        case Panel::Reach: {
            if (id != 0)
                return false;
            // Cylindrical panorama. The picture wraps in arc length at the edges.
            float arc = atan2f(y - 39, abs(z + .29f)) * 39;
            auto uv = warp(x, arc,
                           {{548, 544, 0, 52, .96},
                            {640, 586, 0, 52, .96},
                            {720, 642, 0, 44, .68},
                            {857, 735, 0, 44, .68},
                            {933, 755, 0, 44, .8},
                            {985, 793, 0, 45, .8},
                            {1020, 838, 0, 45, .8}});
            landscape(uv, smooth(558, 579, x) * smooth(1007, 976, x), 39, .99);
            wear = .37;
            break;
        }
        case Panel::ScarRear: {
            if (id > 2)
                return false;
            float split = x + .24f * (y - 25);
            if (split < 58) {
                // A short, separate bank behind a stitched border.
                float u = 574 + x * 1.12f;
                landscape({u, 49 + (y - 28) * .96f}, smooth(-28, -20, x), 20);
                ink =
                    mix(ink, (z < 0 ? verso : recto).sample(23 + (x + 27) * .81, y - 43), smooth(40, 61, y));
            } else {
                auto uv =
                    warp(x, y, {{42, 2, 25, 112, 1.39}, {180, 183, 25, 112, 1.39}, {230, 239, 25, 92, 1.3}});
                landscape(uv, smooth(227, 206, x), 21);
            }
            if (abs(split - 58) < 19) {
                Vec braid = near.sample(773 + (split - 58) * 1.3, 9 + y * .86f);
                ink = mix(ink, braid, smooth(19, 13, abs(split - 58)));
            }
            break;
        }
        case Panel::ScarBody:
        case Panel::ScarEdge: {
            if (id != 0)
                return false;
            auto uv = warp(x, y,
                           {{214, 217, 27, 93, 1.14},
                            {248, 272, 24, 71, 1.15},
                            {278, 304, 14, 63, 1},
                            {359, 385, 14, 63, 1},
                            {439, 501, 20, 68, 1.08},
                            {486, 637, 17, 54, 1.15},
                            {498, 656, 13, 46, 1.24},
                            {561, 732, 13, 46, 1.24},
                            {613, 749, 13, 46, 1.06},
                            {656, 788, 13, 46, 1.06}});
            // The swimming kit has a longer silhouette. Nestle its face between
            // the two shadows instead of cutting through the nose.
            if (beavers && z < 0 && x > 439 && x < 613)
                uv = warp(x, y,
                          {{439, 501, 20, 68, 1.08},
                           {508, 637, 15, 51, 1.71},
                           {519, 655, 14, 46, 1.78},
                           {563, 734, 14, 46, 1.78},
                           {613, 749, 13, 46, 1.06}});
            landscape(uv, smooth(223, 240, x) * smooth(657, 650, x), 20);
            break;
        }
        case Panel::ScarPool:
            if (id != 0)
                return false;
            pool(50 + (x - 411) * 1.16, 4 + (y - 96) * 1.14, 11,
                 .98 * smooth(85, 101, y) * smooth(189, 182, y));
            break;
        case Panel::ScarShade:
            if (id != 0)
                return false;
            thread(228 + y * 1.15f, 14, .8);
            ink = ink * .27f;
            area = .87f;
            break;
        case Panel::Original:
            return false;
        }
        return area > 0;
    }

    void shade(int i) const {
        const Point &p = atlas[i];
        const float x = p.x, y = p.y, z = p.z, d = abs(z);
        int piece = int(p.piece);
        auto [diff, gloss, f0] = stock[i];
        auto &out = coat[i];
        out = {diff.v(), gloss.v(), f0.v()};
        if (p.margin > 9)
            return;
        Vec ink;
        float area = 0, wear = 0;
        const Plate &side = z < 0 ? far : near;
        if (design != Panel::Original) {
            if (!adapt(p, ink, area, wear))
                return;
        } else if (piece == 2 || piece == 11) {
            // Carry the landscape around the edges into woven ornament on top.
            float crown = smooth(.37f, .89f, -p.ny) * smooth(87, 58, y);
            float under = smooth(.45f, .97f, p.ny);
            ink = side.sample(x, y);
            float end = smooth(820, 828, x);
            Vec field = top.sample(x, z + 24);
            ink = mix(ink, field, crown);
            ink = mix(ink, field * .48f, under * .85f);
            float rim = 1 - smooth(5, 15, d);
            area = (1 - end) * smooth(9, 17, x) * (1 - .83f * rim * (1 - crown)) * (1 - .42f * under);
            if (piece == 11)
                area *= .87f;
            wear = .2f + smooth(0, 1, rim) * .15f + .3f * smooth(299, 202, x) * smooth(145, 232, x) +
                   .24f * smooth(676, 710, x);
        } else if (piece == 18) {
            float rel = x - 454 - (y - 88) * .065f;
            ink = (z < 0 ? verso : recto).sample(50 + rel, y - 83);
            area = .94f * smooth(6, 12.5f, d) * smooth(84, 91, y) * smooth(191, 185, y);
            wear = .51f;
        } else if (piece == 1 || piece == 9 || piece == 0) {
            ink = top.sample(x, z + 24);
            area = .4f * smooth(42, 72, gloss.v().lum());
            area *= piece == 0 ? .46f : 1;
            if (piece == 1)
                area *= .48f;
            wear = .75f;
        } else
            return;
        // Preserve the model's own wear and embossing. Coarser wear uses
        // physical coordinates, so a streak travels across UV boundaries.
        float a = diff.v().lum(), g = gloss.v().lum(), f = f0.v().lum();
        float local = 0;
        for (int v : {-3, 0, 3})
            for (int u : {-3, 0, 3})
                local += stock[clamp(i + S * v + u, 0, S * S - 1)].diffuse.v().lum() / 9;
        float delta = a - local;
        float fine = noise(i % S, i / S), u = x + .46f * z, v = y + .65f * z;
        float cloud = grain(u * .062f, v * .075f), grainy = grain(u * .47f, v * .51f);
        float grit = grain(u * 1.35f, v * 1.7f);
        float rub = grain(u * .092f, v * 1.44f + sin(u * .082f) * 2);
        float scuff = smooth(.87f - wear * .36f, 1.52f,
                             .42f * cloud + .62f * grainy + .49f * grit + .34f * fine + .42f * rub);
        float chip = max(smooth(13, 49, delta), smooth(175, 213, g) * smooth(7, 28, delta));
        float retain = 1 - sat(scuff * 1.68f + chip + smooth(20, 54, f) * .36f);
        float vig = smooth(.5f, 11, a) * (1 - .33f * smooth(-9, -25, delta));
        // The printed white stencils should not become part of the landscape.
        if (design == Panel::ScarBody && x > 243 && x < 487 && y > -12 && y < 36 && d > 12) {
            delta = clamp(delta, -4.f, 4.f);
            retain = 1 - sat(scuff * 1.38f);
            vig = smooth(0, 7, a);
        }
        float op = sat(area * retain * vig);
        if (op <= 0)
            return;
        float exposure = clamp(
            .967f + delta * .005f + fine * .041f + .068f * cloud + .037f * grainy + .035f * rub, .56f, 1.16f);
        float polished = smooth(85, 184, ink.lum()),
              foil = smooth(19, 95, ink.x - ink.z) * smooth(140, 224, ink.x);
        out[0] = mix(out[0], ink * exposure, op);
        out[1] = mix(out[1], white * (39 + .52f * g + 47 * polished + 46 * foil + 12 * rub + 9 * cloud), op);
        out[2] = mix(out[2], white * (.44f * f + 3.1f + polished * 4) + Vec{24, 18, 8} * foil, op);
        coverage[i] = op;
    }
};
uint16_t pack(Vec x) {
    auto q = [](float v, int l) { return int(sat(v / 255) * l + .5f); };
    return uint16_t(q(x.x, 31) << 11 | q(x.y, 63) << 5 | q(x.z, 31));
}
Vec unpack(uint16_t c) {
    int r = c >> 11, g = (c >> 5) & 63, b = c & 31;
    return {float(r * 8 + (r >> 2)), float(g * 4 + (g >> 4)), float(b * 8 + (b >> 2))};
}
// Least-squares BC1 fit, refining endpoint pairs against the actual 565 palette.
uint64_t bc1(const Vec *v) {
    Vec avg{};
    for (int i = 0; i < 16; i++)
        avg = avg + v[i] * (1.f / 16);
    Vec axis = {.32f, .58f, .1f};
    for (int k = 0; k < 4; k++) {
        Vec q{};
        for (int i = 0; i < 16; i++) {
            Vec s = v[i] - avg;
            q = q + s * dot(s, axis);
        }
        axis = q * (1 / sqrtf(max(1e-14f, dot(q, q))));
    }
    float low = 0, high = 0;
    for (int i = 0; i < 16; i++) {
        float d = dot(v[i] - avg, axis);
        low = min(low, d);
        high = max(high, d);
    }
    Vec a = avg + axis * high, b = avg + axis * low;
    float best = 1e35f;
    uint64_t result = 0;
    for (int k = 0; k < 6; k++) {
        auto c0 = pack(a), c1 = pack(b);
        if (c0 < c1)
            swap(c0, c1);
        if (c0 == c1) {
            if (c1)
                c1--;
            else
                c0++;
        }
        a = unpack(c0);
        b = unpack(c1);
        Vec palette[] = {a, b, (a * 2 + b) * (1.f / 3), (a + b * 2) * (1.f / 3)};
        float aa = 0, ab = 0, bb = 0, error = 0;
        Vec l{}, r{};
        uint64_t bits = uint64_t(c0) | (uint64_t(c1) << 16);
        for (int j = 0; j < 16; j++) {
            float e = 1e31f;
            int choice = 0;
            for (int i = 0; i < 4; i++) {
                Vec d = palette[i] - v[j];
                float err = d.x * d.x * .94f + d.y * d.y * 1.2f + d.z * d.z * .76f;
                if (err < e) {
                    choice = i;
                    e = err;
                }
            }
            error += e;
            bits |= uint64_t(choice) << (32 + 2 * j);
            const float weights[] = {1, 0, 2.f / 3, 1.f / 3};
            float s = weights[choice], t = 1 - s;
            aa += s * s;
            ab += s * t;
            bb += t * t;
            l = l + v[j] * s;
            r = r + v[j] * t;
        }
        if (error >= best)
            break;
        best = error;
        result = bits;
        float det = aa * bb - ab * ab;
        if (det < 1e-5f)
            break;
        a = (l * bb - r * ab) * (1.f / det);
        b = (r * aa - l * ab) * (1.f / det);
        if (pack(a) == c0 && pack(b) == c1)
            break;
    }
    return result;
}
void save(int ch, string name, const string &source, const string &dest) {
    string file = source + name + ".dds";
    ifstream base(file, ios::binary);
    vector<char> bytes((istreambuf_iterator<char>(base)), {});
    if (bytes.size() != (S == 2048 ? 2796329 : 699177) || string(bytes.data() + 84, 4) != "DXT1" ||
        bytes[28] != (S == 2048 ? 10 : 9))
        throw runtime_error(file);
    size_t at = 128;
    for (int w = S; w >= 4; w /= 2) {
        int stride = w / 4;
#pragma omp parallel for schedule(static)
        for (int t = 0; t < stride * stride; t++) {
            Vec block[16];
            float used = 0;
            for (int j = 0; j < 16; j++) {
                int idx = (t / stride * 4 + j / 4) * w + t % stride * 4 + j % 4;
                block[j] = coat[idx][ch];
                used += coverage[idx];
            }
            if (used > 0) {
                uint64_t bits = bc1(block);
                for (int j = 0; j < 8; j++)
                    bytes.at(at + t * 8 + j) = char(bits >> (j * 8));
            }
        }
        at += stride * stride * 8;
        for (int y = 0; y < w / 2; y++)
            for (int x = 0; x < w / 2; x++) {
                int i = y * w / 2 + x, b = 2 * y * w + 2 * x;
                Vec p{};
                float a = 0;
                for (int j : {b, b + 1, b + w, b + w + 1}) {
                    p = p + coat[j][ch];
                    a += coverage[j];
                }
                coat[i][ch] = p * .25f;
                coverage[i] = a * .25f;
            }
    }
    if (at + 1 != bytes.size())
        throw runtime_error("Wrong mip count");
    ofstream dst(dest + name + ".dds", ios::binary);
    dst.write(bytes.data(), bytes.size());
    if (!dst)
        throw runtime_error("Write error");
}
int main(int argc, char **argv) {
    if (argc != 5)
        return 1;
    string name = argv[2], source = argv[3], dest = argv[4];
    Paint paint(argv[1], panel(name));
    auto size = ifstream("surface.f32", ios::binary | ios::ate).tellg();
    if (size == sizeof(Point) * 1024 * 1024)
        S = 1024;
    else if (size != sizeof(Point) * 2048 * 2048)
        throw runtime_error(name);
    if (!ifstream("surface.f32", ios::binary).read((char *)atlas, S * S * sizeof(Point)) ||
        !ifstream("native.rgb", ios::binary).read((char *)stock, S * S * sizeof(Native)))
        return 1;
#pragma omp parallel for schedule(static)
    for (int i = 0; i < S * S; i++)
        paint.shade(i);
    vector<float> original(coverage, coverage + S * S);
    int ch = 0;
    for (string name : {"", "_smap", "_fmap"}) {
        copy(original.begin(), original.end(), coverage);
        save(ch++, name, source, dest);
    }
}
