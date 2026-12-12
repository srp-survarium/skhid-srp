// Tie the horizon of the engraving to points on each silhouette. Coordinates
// run along and down the visible surface. Keep a constant scale over the animals.
enum class Panel { Original, Ash, Vssk, Reach, ScarRear, ScarBody, ScarEdge, ScarPool, ScarShade };
Panel panel(string s) {
    for (auto [name, value] : initializer_list<pair<string, Panel>>{{"socom16", Panel::Original},
                                                                    {"ash_12", Panel::Ash},
                                                                    {"vssk", Panel::Vssk},
                                                                    {"vssk_barrel", Panel::Reach},
                                                                    {"scar_h_stock", Panel::ScarRear},
                                                                    {"scar_h_receiver", Panel::ScarBody},
                                                                    {"scar_h_handguard", Panel::ScarEdge},
                                                                    {"scar_h_mag", Panel::ScarPool},
                                                                    {"scar_h_grip", Panel::ScarShade}})
        if (name == s)
            return value;
    throw runtime_error(s);
}
struct Anchor {
    float x, u, center, v, scale;
};
struct UV {
    float u, v;
};
UV warp(float x, float y, initializer_list<Anchor> guide) {
    auto b = guide.begin() + 1;
    while (b < guide.end() - 1 && b->x < x)
        ++b;
    auto a = b - 1;
    float t = (x - a->x) / (b->x - a->x);
    auto interp = [t](float l, float r) { return (r - l) * t + l; };
    return {interp(a->u, b->u),
            interp(a->v, b->v) + (y - interp(a->center, b->center)) * interp(a->scale, b->scale)};
}
