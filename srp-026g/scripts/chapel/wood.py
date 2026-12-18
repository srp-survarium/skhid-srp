"""Grain strips and cross-sections on the two stock timber atlases."""

from structure import BOARDS, OAK

# The dark lines between planks vary in spacing on both 1024 px atlases.
# Keep the sides of each beam inside one plank, even on coarser mip levels.
OAK_TYPES = (OAK, 'level/chapel/truss', 'level/chapel/fruitwood')
OAK_ROWS = (133, 205, 284, 359, 462, 526, 608, 697, 770, 849)
DECK_ROWS = (35, 110, 181, 254, 325, 403, 499, 585, 672, 755)
PLANK_COLUMNS = (70, 157, 253, 339, 410, 459, 498, 548, 656, 742, 798, 857, 946)
END_CENTRES = ((81, 65), (213, 65), (347, 65), (481, 70), (634, 69), (774, 66), (910, 66))


def grain(material, row, width):
    """Return the strip edges and the grain repeat length in metres."""
    if material == BOARDS:
        edges = PLANK_COLUMNS
    elif material in OAK_TYPES:
        edges = OAK_ROWS
    else:
        edges = DECK_ROWS
    strips = list(zip(edges, edges[1:]))
    widest = max(strips, key=lambda pair: pair[1] - pair[0])
    # Wide posts lose most of their detail when squeezed into a narrow
    # rafter strip. Reserve the widest for the largest gallery posts.
    if width > 0.235:
        a, b = widest
    else:
        # Keep at least 360 texels/m across the timber where the atlas
        # allows it, plus a five-pixel guard at either edge.
        minimum = min(360 * width + 10, widest[1] - widest[0])
        if edges is OAK_ROWS and width >= 0.19:
            minimum = max(79, minimum)
        choices = [(a, b) for a, b in strips if b - a >= minimum]
        a, b = choices[row % len(choices)]
    center = (a + b) / 2048
    # Thin battens can use the native 1.65 m repeat. For a broad beam,
    # match the lengthwise scale to the available grain across its face.
    span = min((b - a - 10) / 1024, width / 1.65)
    return center - span / 2, center + span / 2, min(2.95, width / span)


def cut_uv(seed, s, t):
    """Map a 0..1 cross-section to the heart of a log in wood_cut_01."""
    x, y = END_CENTRES[seed % len(END_CENTRES)]
    return (x + (s - 0.5) * 80) / 1024, (y + (t - 0.5) * 80) / 1024
