// The White Falcon material, baked in the shared frame of the game's UV islands.
#include <algorithm>
#include <cmath>
#include <cstdint>

namespace {
struct Color {
    float r, g, b;
    Color operator*(float v) const { return {r * v, g * v, b * v}; }
    Color operator+(Color a) const { return {r + a.r, g + a.g, b + a.b}; }
};

struct Texel {
    uint8_t r, g, b;
    Color color() const { return {float(r), float(g), float(b)}; }
    static uint8_t channel(float v) { return uint8_t(std::clamp(std::round(v), 0.f, 255.f)); }
    static Texel encode(Color c) { return {channel(c.r), channel(c.g), channel(c.b)}; }
};
static_assert(sizeof(Texel) == 3);
Color mix(Color a, Color b, float f) { return a * (1 - f) + b * f; }

struct Plate {
    const Texel *pixels;
    int w, h;
    Color at(float s, float t) const {
        float x = std::clamp(s, 0.f, 1.f) * (w - 1), y = std::clamp(t, 0.f, 1.f) * (h - 1);
        int i = std::min(int(x), w - 2), j = std::min(int(y), h - 2);
        auto p = pixels + j * w + i;
        return mix(mix(p[0].color(), p[1].color(), x - i), mix(p[w].color(), p[w + 1].color(), x - i), y - j);
    }
};
constexpr Color brass{211, 137, 64}, jade{36, 148, 147}, lacquer{38, 15, 19}, scarlet{152, 28, 18};
float ramp(float v) { return std::clamp(v, 0.f, 1.f); }

// Distance along a painted band. Two gold fillets enclose a line of turquoise.
Color band(float d, Color ground) {
    d = std::abs(d);
    if (d < 0.92f)
        return jade;
    if (d < 1.6f || (d > 2.9f && d < 3.6f))
        return brass;
    return d < 4.2f ? lacquer : ground;
}
} // namespace

extern "C" void project_lacquer(int page, int count, const float *grid, Texel *albedo, Texel *rough,
                                Texel *fresnel, const Plate *story, const Plate *wing) {
    for (int i = 0; i < count; i++, grid += 8) {
        if (grid[7] > 14)
            continue;
        const float y = grid[1] * 1000, z = grid[2] * 1000, x = grid[0] * 1000;
        const int shape = int(grid[6]);
        Color paint = lacquer;
        switch (page) {
        case 1:
            if (shape == 2 || shape == 19 || shape == 8) {
                // Both profiles share the gaze. The eyes clear the horizontal seam.
                paint = story->at((z + 57) / 273, (94 - y) / 86);
                if (y < 11)
                    paint = brass;
                if (y > 75)
                    paint = mix(paint, wing->at((z + 48) / 278, .12f + x / 161), ramp((y - 75) / 9));
            } else if (shape == 1) {
                const float v = (12 - y) / 193, u = (z - 97 - 55 * v * v - 9 * v) / 76;
                paint = wing->at(u, v);
                if (y < -85)
                    paint = band(y + 157 - .60f * (z - 185), paint);
            } else if (shape == 0) {
                paint = band(z - 205, wing->at((z - 184) / 86, .14f + (y - 78) / 184));
            } else
                continue;
            break;
        case 2:
            if (shape != 0)
                continue;
            paint = band(y + 79, wing->at((z + 14 - y * .36f) / 53, (10 - y) / 246) * .76f);
            break;
        case 3:
            if (shape != 0 || y > 83)
                continue;
            paint = wing->at(.19f + .81f * (z - 218) / 175, (92 - y) / 306);
            paint = band(z - 234, band(z - 382, paint));
            break;
        case 4:
            if (shape > 1 || std::abs(z - 354) > 4.2f)
                continue;
            paint = band(z - 354, lacquer);
            break;
        case 6:
            if (z > -59)
                continue;
            paint = wing->at((-z - 48) / 254, (57 - y) / 366) * .86f;
            paint = band(z + 235, band(z + 148, paint));
            if (z < -261 && (shape == 1 || shape == 100))
                paint = band(y - 8, mix(lacquer, scarlet, .19f));
            break;
        default:
            continue;
        }
        // Keep the factory edge wear, stamped details and underlying roughness.
        const auto base = albedo[i].color();
        float l = (base.r + base.g + base.b) / 3;
        float wear = ramp((l - 113) / 92);
        float relief = .81f + .25f * ramp(l / 62);
        const auto c = paint * relief;
        const bool gilded = c.r > 146 && c.g > 72 && c.g < c.r * .81f && c.b < 100;
        float gloss = gilded ? 72 : 120;
        albedo[i] = Texel::encode(mix(c, base, wear));
        rough[i] = Texel::encode(mix({gloss, gloss, gloss}, rough[i].color(), .22f + .78f * wear));
        fresnel[i] =
            Texel::encode(mix(gilded ? Color{56, 34, 13} : Color{17, 15, 14}, fresnel[i].color(), wear));
    }
}
