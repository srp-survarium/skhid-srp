"""The figures of the painting as SVG, in local units (y down): brush strokes as closed polygons, the
grey wolf and Ivan engraved in silver and gold, the firebird, and the silhouettes the strokes of
flow.py bend round (the raven, the apple tree, its apples). Each element is (layer, svg) with layer
'paint', 'gold' (inlay) or 'glow' (paint that also glows)."""
import re
import numpy as np

GOLD = "#d4a54e"; SILVER = "#b9bcc0"; INK = "#0b0a0c"
FIRE = "#d8471d"; EMBER = "#f08a2c"; FLAME = "#f6c453"; CURL = "#d2a24c"


# ------------------------------------------------------------------ brush geometry
def cr(points, n=64):
    """A Catmull-Rom curve through points."""
    P = np.asarray(points, float)
    ext = np.vstack([2 * P[0] - P[1], P, 2 * P[-1] - P[-2]])
    per = max(4, n // (len(P) - 1)); out = []
    for i in range(len(P) - 1):
        p0, p1, p2, p3 = ext[i:i + 4]
        t = np.linspace(0, 1, per, endpoint=False)[:, None]
        out.append(0.5 * (2 * p1 + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t ** 2 + (-p0 + 3 * p1 - 3 * p2 + p3) * t ** 3))
    out.append(P[-1:])
    return np.vstack(out)


def pts(a):
    return " ".join(f"{x:.3f},{y:.3f}" for x, y in a)


def brush(points, w0, w1=0.0, kind="taper", n=72):
    """A brush stroke along a Catmull-Rom curve, as a closed polygon."""
    c = cr(points, n)
    d = np.gradient(c, axis=0); d /= np.maximum(np.linalg.norm(d, axis=1, keepdims=True), 1e-9)
    nrm = np.c_[-d[:, 1], d[:, 0]]
    t = np.linspace(0, 1, len(c))
    if kind == "taper": w = w0 + (w1 - w0) * t
    elif kind == "lens": w = w0 * np.sin(np.pi * t) ** 0.8 + w1
    elif kind == "even": w = np.full(len(t), w0)
    elif kind == "plume": w = w0 * (0.25 + 0.75 * np.sin(np.pi * np.clip(t * 0.9, 0, 1)) ** 0.7) * (1 - 0.3 * t) + w1
    w = np.maximum(w, 0.01)
    left = c + nrm * w[:, None]; right = c - nrm * w[:, None]
    return "M" + pts(left) + " L" + pts(right[::-1]) + " Z"


def line(points, w=0.35, n=48):
    return brush(points, w, kind="even", n=n)


def circle(cx, cy, r):
    return f"M{cx - r:.3f},{cy:.3f} a{r:.3f},{r:.3f} 0 1,0 {2 * r:.3f},0 a{r:.3f},{r:.3f} 0 1,0 {-2 * r:.3f},0 Z"


def ellipse(cx, cy, rx, ry):
    return f"M{cx - rx:.3f},{cy:.3f} a{rx:.3f},{ry:.3f} 0 1,0 {2 * rx:.3f},0 a{rx:.3f},{ry:.3f} 0 1,0 {-2 * rx:.3f},0 Z"


def curl(g, c, r0, turns, a0, w, fill):
    a = a0 + np.linspace(0, 2 * np.pi * turns, 60)
    r = np.geomspace(r0, r0 * 0.18, 60)
    p = np.c_[c[0] + r * np.cos(a), c[1] + r * np.sin(a)]
    g.add("gold", brush(p, w, w * 0.35), fill)


# ------------------------------------------------------------------ engraving
_ids = [0]


def _id():
    _ids[0] += 1
    return f"c{_ids[0]}"


def shift_path(d, dx, dy):
    """Translate an absolute path (M/L/C/Z with x,y pairs); relative arcs keep their offsets."""
    out = []; rel = False
    for tok in re.findall(r"[MLCZa]|-?\d+\.?\d*(?:e-?\d+)?,-?\d+\.?\d*(?:e-?\d+)?|-?\d+\.?\d*", d):
        if tok in "MLCZ": rel = False; out.append(tok)
        elif tok == "a": rel = True; out.append(tok)
        elif "," in tok and not rel:
            x, y = map(float, tok.split(",")); out.append(f"{x + dx:.3f},{y + dy:.3f}")
        else: out.append(tok)
    return " ".join(out)


def hatch_lines(box, spacing, angle):
    x0, y0, x1, y1 = box
    c = np.array(((x0 + x1) / 2, (y0 + y1) / 2)); R = np.hypot(x1 - x0, y1 - y0) / 2 + 1
    a = np.radians(angle); d = np.array((np.cos(a), np.sin(a))); n = np.array((-d[1], d[0]))
    segs = []
    for k in np.arange(-R, R, spacing):
        p0 = c + n * k - d * R; p1 = c + n * k + d * R
        segs.append(f"M{p0[0]:.3f},{p0[1]:.3f} L{p1[0]:.3f},{p1[1]:.3f}")
    return " ".join(segs)


class Scene:
    def __init__(self): self.items = []
    def group(self, t): return G(self, t)


class G:
    """Draw into the scene through an SVG transform."""
    def __init__(self, scene, t): self.scene, self.t = scene, t

    def add(self, layer, d, fill, extra=""):
        self.scene.items.append((layer, f'<path d="{d}" fill="{fill}" transform="{self.t}" {extra}/>'))

    def stroke(self, layer, d, colour, w):
        self.add(layer, d, "none", f'stroke="{colour}" stroke-width="{w}" stroke-linejoin="round" stroke-linecap="round"')

    def engrave(self, d, box, metal, w, shade=(1.6, 1.6), spacing=1.0):
        """A figure engraved: its contour, hatching in its shaded crescent (away from the light, up-left)."""
        lw = w * 0.45
        a, b = _id(), _id()
        both = d + " " + shift_path(d, -shade[0], -shade[1])
        clip = (f'<defs><clipPath id="{a}"><path d="{d}"/></clipPath>'
                f'<mask id="{b}" maskUnits="userSpaceOnUse" x="-2000" y="-2000" width="4000" height="4000">'
                f'<path fill="white" fill-rule="evenodd" d="{both}"/></mask></defs>'
                f'<g clip-path="url(#{a})"><g mask="url(#{b})">'
                f'<path d="{hatch_lines(box, spacing, 35)}" fill="none" stroke="{metal}" stroke-width="{lw}"/></g></g>')
        self.scene.items.append(("gold", f'<g transform="{self.t}">{clip}</g>'))
        self.stroke("gold", d, metal, w)


# ------------------------------------------------------------------ the grey wolf and Ivan Tsarevich on its back
WOLF = ("M4,20 C2,14 6,8 14,9 C20,10 26,12 32,13 C44,11 58,10 70,11 C76,10 80,7 84,5 L86,1 L88.5,-3 "
        "L90,2 L92.5,-1.5 L93,4 C97,5.5 101,8.5 104,11.5 C107,12.5 110,13.5 112,14.5 L111,16.5 "
        "C108,17.5 104,18 100,18 C97,18.5 94,19.5 91,20.5 C88,23 85,25 82,26 C84,29 89,32 97,34 "
        "L100,36.5 L96,37.4 C88,36 82,33.5 77,31 C76,34.5 74,38 70.5,41 L66.5,40.8 C68.5,37 69,33 69,29.5 "
        "C61,30.5 51,30.5 43,29.5 C38,32.5 30,35.5 20,37.5 L17.5,35 C25,32 30,29 32,25.5 "
        "C27,25 22,24 18,22.5 C13,22.5 8,22 4,20 Z")
IVAN_BODY = "M55,12.5 C55.5,4 59,-3.5 64.5,-7.5 C68.5,-9 72.5,-7 72.5,-2.5 C72,3 70,8 69,12.5 Z"
IVAN_LEG = "M65,6 C68,10 71,15 72.5,21 L75.5,22.5 L75,24.5 L70,24 C68,19 65,14 62,10 Z"
IVAN_HEAD = circle(70.8, -11.2, 3.1)
IVAN_CAP = "M66.5,-12.6 C66.8,-17.4 74,-19 75.8,-14.2 L75,-12.6 Z"
IVAN_ARM = [(69, -2), (75, 1.5), (80, 5.5)]              # his hand in the wolf's scruff


def wolf(g):
    metal, w, spacing = SILVER, 0.5, 1.0
    g.engrave(WOLF, (0, -5, 115, 42), metal, w=w, spacing=spacing)
    for k in range(8):  # fur along the back and the flank
        x = 34 + k * 5.5
        g.stroke("gold", line([(x, 14.5 + (k % 2)), (x - 4, 18.5 + (k % 3))], 0.01), metal, w * 0.5)
    for k in range(4):
        g.stroke("gold", line([(10 + k * 3, 12 + k * 0.8), (6 + k * 3, 17 + k * 0.6)], 0.01), metal, w * 0.45)
    g.add("gold", circle(99.5, 10.5, 0.9), metal)
    g.add("paint", circle(99.7, 10.4, 0.45), INK)
    g.stroke("gold", line([(104, 16.3), (110, 15.5)], 0.01), metal, w * 0.5)  # mouth


def ivan(g):
    metal, w = GOLD, 0.45
    g.engrave(IVAN_BODY, (50, -12, 76, 14), metal, w=w, spacing=0.9, shade=(1.2, 1.2))
    g.stroke("gold", line([(56.5, 6), (70.5, 6)], 0.01), metal, w * 1.4)  # sash
    g.engrave(IVAN_LEG, (60, 4, 78, 26), metal, w=w, spacing=0.9, shade=(1.0, 1.0))
    g.stroke("gold", line(IVAN_ARM, 0.01), metal, w * 2.2)
    g.engrave(IVAN_HEAD, (66, -16, 76, -6), metal, w=w, spacing=0.8, shade=(0.8, 0.8))
    g.add("gold", IVAN_CAP, metal)
    g.stroke("gold", line([(66.2, -12.4), (75.4, -12.6)], 0.01), SILVER, w * 2.4)  # fur trim
    g.add("paint", circle(72.6, -11.2, 0.45), INK)


def wolf_shape(g):
    g.add("paint", WOLF, "#000")


def ivan_shape(g):
    for d in (IVAN_BODY, IVAN_LEG, IVAN_HEAD, IVAN_CAP, brush(IVAN_ARM, 1.1, kind="even")):
        g.add("paint", d, "#000")


# ------------------------------------------------------------------ the raven, the apple tree, the firebird
def raven_shape(g):
    for d in ("M20,26 C26,20 38,18 46,20 L56,16 C60,14 64,15 66,18 L71,19 L66,21 C64,24 60,25 56,25 C50,28 42,30 34,30 L22,36 L24,30 Z",
              "M34,22 C36,10 44,0 58,-6 C54,2 50,10 48,20 Z", "M30,24 C26,12 20,4 8,0 C14,8 18,16 24,25 Z"):
        g.add("paint", d, "#000")


BOUGHS = ((44, 1, 14), (30, -1, 13), (16, 1, 13), (2, -1, 11), (-9, 1, 10))   # (height, side, length)


def tree_shape(g):
    g.add("paint", brush([(0, 76), (-2, 55), (2, 35), (-1, 15), (0, -12)], 3.4, 1.6, kind="taper"), "#000")
    for y0, side, ln in BOUGHS:
        g.add("paint", brush([(0, y0), (side * ln * 0.5, y0 - ln * 0.2), (side * ln * 0.9, y0 - ln * 0.7)], 1.6, 0.5), "#000")


def apples_shape(g):
    """An apple under each bough, and more carried on along the stock's top beam."""
    for y0, side, ln in BOUGHS:
        g.add("paint", circle(side * ln * 0.55, y0 + 3.8, 2.6), "#000")
    for k, x in enumerate(np.arange(-270, -60, 26)):
        g.add("paint", circle(x + 306, -18 + (k % 2) * 2.5, 2.2), "#000")


def firebird(g):
    """In flight toward the muzzle (+x): two short tail plumes, the raised wing, body, neck and crest;
    its fire in the 'glow' layer, its gold in 'gold', its eye in 'paint'."""
    L = "glow"
    for pl, w, col in (([(78, 2), (66, -2), (54, -9), (46, -16)], 1.9, EMBER),
                       ([(78, 7), (68, 14), (58, 21), (52, 28)], 1.9, EMBER)):
        c = cr(pl, 80)
        g.add(L, brush(pl, w, 0.5, kind="plume"), col)
        g.add("gold", brush(pl, 0.22, 0.06), FLAME)
        for j in range(4, len(c) - 4, 5):  # barbs, fine, swept back
            dvec = c[j - 1] - c[j + 1]; dvec /= np.linalg.norm(dvec); nv = np.array((-dvec[1], dvec[0]))
            ww = w * (0.4 + 0.6 * np.sin(np.pi * j / len(c)))
            for s in (-1, 1):
                g.add("gold", line([c[j], c[j] + dvec * ww * 0.9 + nv * s * ww * 0.8], 0.07), GOLD)
    for k in range(7):  # the wing: long primaries in a fan
        a = np.radians(196 + k * 12.5)
        base = np.array((92, -3)); ln = 30 - 2.2 * k
        tip = base + ln * np.array((np.cos(a), np.sin(a)))
        mid = base + 0.55 * ln * np.array((np.cos(a + 0.12), np.sin(a + 0.12)))
        g.add(L, brush([base, mid, tip], 2.3 - 0.15 * k, 0.25, kind="lens"), (EMBER, FIRE)[k % 2])
        g.add("gold", brush([base, mid, tip], 0.22, 0.04), GOLD)
    g.add(L, "M78,5 C80,-4 92,-8 102,-6 C108,-4.5 110,1 106,5.5 C100,10.5 86,11.5 78,5 Z", FIRE)
    for i in range(5):  # scales
        for j in range(3):
            x = 84 + i * 4 + j * 1.6; y = -1.5 + j * 3.2
            g.add("gold", f"M{x},{y} C{x + 1.4},{y + 0.6} {x + 1.4},{y + 2} {x},{y + 2.3}", "none", f'stroke="{FLAME}" stroke-width="0.3"')
    g.add(L, "M101,-5 C105,-12 108,-18 113,-20 C117,-21.5 120,-19.5 119.8,-16.6 L125,-15.6 L119.6,-14 C116.5,-12 112,-9 106,-1 Z", FIRE)
    g.add("gold", "M119.6,-17 L125.4,-15.6 L119.6,-14.1 Z", GOLD)  # beak
    for k, (dx, dy) in enumerate(((-4, -6.5), (-1, -8.5), (2.5, -7))):  # crest
        base = np.array((114.5 + k * 1.2, -20.5)); tip = base + (dx, dy)
        g.add("gold", brush([base, base + (dx * 0.4, dy * 0.6), tip], 0.7, 0.2, kind="lens"), FLAME)
        curl(g, tip + (0.8, 0), 1.0, turns=1.0, a0=np.pi, w=0.28, fill=CURL)
    g.add("paint", ellipse(115.6, -17.2, 1.35, 1.15), "#0b0d12")  # the eye, like oriental crystal
    g.add(L, circle(115.9, -17.2, 0.5), EMBER)
    g.add("gold", circle(115.2, -17.7, 0.28), "#f4efe6")
