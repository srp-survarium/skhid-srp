"""Three engraving plates for Рэшта. Clip the printed animals along their outlines."""

import hashlib
from math import cos, sin, pi, exp
import random
import shutil
import subprocess

SCANS = {
    "Belarus-1992-Bill-1-Obverse.jpg": "721b51ee12f12d0c830e4cc683546f64bec2378ccf71ae7ff905fb7c2601cb5c",
    "Belarus-1992-Bill-0.5-Obverse.jpg": "fdbd5a93ed89876b9ef92455b7d7368b14554f9b85951fc9e0d637fd04ad0ca0",
}

# Outlines in a 1200-unit scan viewport, following the original ink, including
# the space between the squirrel's forelegs and the tips of the hare's toes.
HARE = """M451 524L455 514 468 505 453 497 455 489 477 478 514 466 545 451 586 437
Q576 363 601 328 L579 311 568 292 574 283 Q611 251 649 245
L646 203 648 169 658 152 666 151 672 165 670 194
Q684 151 693 154 Q719 173 686 252 L684 300 700 307
Q729 296 765 293 Q793 290 828 274 Q868 255 913 273
Q942 270 946 295 L940 308 949 328 952 298 960 301 983 332 1002 319
L1013 331 1033 355 1067 385 1078 403 1075 420 1046 416
Q1020 396 994 363 L988 371 996 405 987 404 972 385
Q937 416 915 414 L869 395 845 391 777 430 710 456 653 457
L633 475 553 499 494 528 476 529 467 525 Z"""
SQUIRREL = """M609 511L626 496 656 490 Q645 459 668 422
Q598 413 563 369 L541 356 539 340 552 328 564 320 567 313
Q530 300 545 284 L548 278 Q536 266 575 222
L575 211 Q556 185 564 152 L585 167 583 135 606 148 631 178 645 207
Q649 223 680 238 L732 274 794 287 Q768 193 816 146 L851 118
L882 110 901 100 913 120 908 163 Q883 226 922 258
Q1018 318 998 419 Q992 492 931 514 Q873 525 788 520
L698 518 650 523 639 518 613 518 Z M583 319L598 350 610 342 606 318Z"""
pine = "#102f32"
cold = "#22716c"
jade = "#50ac93"
hot = "#b64735"
red = "#e36043"
gold = "#d4a467"
paper = "#eddba5"


def inkfilter(name, low, high, lo, hi, channel=1):
    rows = []
    for a, b in zip(low, high):
        f = (b - a) / (hi - lo)
        row = [0.0] * 4 + [(a - lo * f) / 255]
        row[channel] = f
        rows.append(" ".join(f"{v:.5f}" for v in row))
    return f'<filter id="{name}" color-interpolation-filters="sRGB"><feColorMatrix type="matrix" values="{" ".join(rows)} 0 0 0 1 0"/></filter>'


def rectangle(x, y, X, Y):
    return f"M{x} {y}H{X}V{Y}H{x}Z"


class Plate:
    """One SVG in model coordinates, with its own definitions and drawing order."""

    def __init__(self):
        self.lines = []

    def add(self, s):
        self.lines.append(s)

    def path(self, d, c, w=0, o=1):
        rule = f'fill="none" stroke="{c}" stroke-width="{w}"' if w else f'fill="{c}"'
        self.add(f'<path d="{d}" {rule} opacity="{o}"/>')

    def points(self, seq, c, w=0, o=1, close=False):
        self.path("M" + " ".join(f"{x:.2f},{y:.2f}" for x, y in seq) + ("Z" if close else ""), c, w, o)

    def circle(self, x, y, r, c, width=0, o=1):
        rule = f'fill="none" stroke="{c}" stroke-width="{width}"' if width else f'fill="{c}"'
        self.add(f'<circle cx="{x}" cy="{y}" r="{r}" {rule} opacity="{o}"/>')

    def group(self, transform="", o=1):
        self.add(f'<g transform="{transform}" opacity="{o}">')

    def end(self):
        self.add("</g>")

    def sample(self, name, n, shape, tx, ty, scale, sy=None, *, key, edge=None):
        if sy is None:
            sy = abs(scale)
        self.group(f"translate({tx} {ty}) scale({scale} {sy})")
        self.add(f'<clipPath id="cut{name}"><path clip-rule="evenodd" d="{shape}"/></clipPath>')
        if edge:
            self.path(shape, *edge)
        # The scanner's green channel best separates the animal's brown key plate.
        self.add(
            f'<g clip-path="url(#cut{name})"><g filter="url(#{key})"><image width="1200" height="{608.72 if n == 1 else 604.98}" xlink:href="notes/Belarus-1992-Bill-{n}-Obverse.jpg" preserveAspectRatio="none"/></g></g>'
        )
        self.end()

    def star(self, x, y, r, c, d):
        self.group(f"translate({x} {y}) scale({r / 10})")
        for a in range(0, 360, 90):
            self.group(f"rotate({a})")
            self.path("M0 0L-2 -2V-9L0 -7L2 -9V-2Z", c)
            self.path("M0 0V-7L2 -9V-2Z", d)
            self.path("M2 -2L8 -8 M3 -3V-6H5V-5H6V-3Z", c, 0.74)
            self.end()
        self.end()

    def rosette(self, x, y, r, turns, c, w=0.42, o=0.8, stretch=1):
        self.group(f"translate({x} {y}) scale({stretch} 1)", o)
        for k in range(2):
            seq = []
            for i in range(1201):
                t = 2 * pi * i / 1200
                rad = r * (0.78 + 0.22 * cos(turns * t + k * pi))
                a = t + 0.12 * sin(turns * t + k * pi)
                seq.append((rad * cos(a), rad * sin(a)))
            self.points(seq, c, w)
        self.circle(0, 0, r * 0.58, c, 0.35)
        self.end()

    def bush(self, x, y, height, c, rng):
        # Tapered, asymmetric, broken boughs. Each outline differs.
        h = height
        q = [(x, y - h)]
        for j in [1, -1]:
            step = []
            for i in range(2, 15):
                yy = y - h + i * h / 15
                length = h * (i / 15) ** 0.86 * rng.uniform(0.135, 0.24)
                step.extend(
                    [
                        (x + j * length * 0.33, yy - h * 0.04),
                        (x + j * length, yy + h * rng.uniform(0.027, 0.087)),
                        (x + j * length * 0.69, yy + h * 0.038),
                    ]
                )
            if j == 1:
                q.extend(step + [(x, y)])
            else:
                q.extend(reversed(step))
        self.points(q, c, close=True)

    def grove(self, start, stop, at, h, c, density, seed):
        rng = random.Random(seed)
        x = start
        while x < stop:
            H = h(x) * rng.uniform(0.28, 1.1)
            if H > 0.9:
                self.bush(x, at(x) + 1, H, c, rng)
            x += rng.uniform(0.55, 1.5) * density

    def ribbon(self):
        # A single intaglio line forks into the interwoven fibres of the banknote.
        # It undulates behind the animals, then closes up through the foreground.
        for j in range(28):
            t = j / 27
            top = []
            for x in range(0, 671, 2):
                y = 134 - 13 * cos(x / 47) + 7 * sin(x / 31) + (t - 0.5) * (39 + 29 * sin(x / 34 + 1.6))
                top.append((x, y))
            self.points(top, "url(#waves)", 0.43, 0.5)
        for j in range(18):
            t = j / 17
            seq = []
            for x in range(0, 670, 2):
                v = 113 + 28 * sin(x * 0.016 - 0.55 + t * 1.6) + 6 * sin(x * 0.037)
                seq.append((x, v))
            self.points(seq, "url(#waves)", 0.38, 0.54)

    def forest(self):
        # Hills and tree-lines are banknote linework stretched into the landscape.
        def far(x):
            return 136 + 9 * sin(x / 37) + 6 * cos(x / 20)

        def near(x):
            return 144 + 7 * sin(x / 21 + 0.6) + 6 * cos(x / 43)

        def tall(x):
            return (
                3
                + 20 * exp(-(((x - 266) / 33) ** 2))
                + 15 * exp(-(((x - 389) / 12) ** 2))
                + 6 * sin(x / 12) ** 2
            )

        for fn, h, c, spacing in [(far, tall, "#2e6760", 1.8), (near, lambda x: tall(x) * 1.24, pine, 3.8)]:
            self.group("", 0.95)
            self.points([(x, fn(x)) for x in range(0, 660)] + [(660, 200), (0, 200)], c)
            self.grove(0, 455, fn, h, c, spacing, 42 + int(spacing * 3))
            self.end()
        rng = random.Random(44)
        for j in range(88):
            x = rng.uniform(180, 445)
            y = near(x) + rng.uniform(1, 13)
            self.path(f"M{x} {y}h{rng.uniform(1.0, 12.0)}", jade, 0.45, rng.uniform(0.18, 0.75))

    def thread(self):
        def center(x):
            return (
                137
                + 10 * cos(x * 0.011 - 0.47)
                - 6 * sin(x * 0.034 + 0.4)
                + 5 * sin(0.024 * x)
                - 15 * exp(-(((x - 478) / 83) ** 2))
                + 10 * exp(-(((x - 147) / 76) ** 2))
            )

        for width, color, y in [
            (11, pine, 0),
            (1.15, "url(#light)", -4.9),
            (0.6, "url(#light)", 4.9),
            (0.6, gold, 0),
        ]:
            self.points([(x, center(x) + y) for x in range(0, 660)], color, width)
        for i in range(4):
            seq = []
            for j in range(660 * 6):
                x = j / 6
                a = x * 0.93 + i * pi * 0.5
                seq.append((x + 1.6 * sin(a), center(x) + 3.6 * cos(a)))
            self.points(seq, "url(#light)", 0.48, 0.9)
        for j in range(7):
            self.points(
                [(x, center(x) + 7 + j * (1.6 + cos(0.04 * x))) for x in range(0, 660)],
                "url(#waves)",
                0.4,
                0.74,
            )

    def face(self, hare):
        # Fade both note palettes into the same coloured paper at the fold.
        self.add('<ellipse cx="122" cy="114" rx="143" ry="81" fill="url(#wash)"/>')
        for j in range(98):
            seq = []
            for i in range(114):
                y = 58 + i
                x = j * 3.1 + 4 * sin(y * 0.22 + j * 0.21) + 0.74 * sin(y * 0.85 + j * 0.3)
                seq.append((x, y))
            self.points(seq, "#fff2bb", 0.36, 0.42 * min(1, (98 - j) / 30))
        if hare:
            self.rosette(131, 105, 43, 38, "#206e60", 0.4, 0.80)
            self.rosette(131, 105, 46, 42, paper, 0.46, 0.88)
            self.rosette(131, 105, 48, 42, gold, 0.3, 0.85)
        else:
            for x, y, r in [(92, 111, 40), (150, 115, 31)]:
                self.rosette(x, y, r, 32, hot, 0.45, 0.74)
                self.rosette(x, y, r + 3, 32, paper, 0.41, 0.8)
        # Low foreground ground cover passes behind the paws.
        self.grove(9, 43, lambda x: 163, lambda x: 45 - (x - 9) * 0.74, pine, 5, 111)
        self.grove(184, 221, lambda x: 151, lambda x: 20 - (x - 184) * 0.32, pine, 4, 125)
        # The forest rises out of the flat guilloche above the ribbon.
        self.group("", 0.76)
        self.grove(210, 304, lambda x: 133 + 3 * cos(0.09 * x), lambda x: 16 + 5 * cos(0.17 * x), pine, 2.1, 10)
        self.grove(235, 298, lambda x: 134 + 3 * cos(0.09 * x), lambda x: 15 + 8 * cos(0.17 * x), cold, 3.3, 25)
        self.end()
        self.thread()
        if hare:
            # The holder's side is rendered in decreasing X. Its animal reads as printed.
            self.sample("hare", 1, HARE, 273, 41.4, -0.211, 0.209, key="hareInk", edge=(paper, 9))
        else:
            self.sample("old", 0.5, SQUIRREL, 214.4, 52, -0.181, 0.184, key="redInk", edge=(paper, 8))
            self.sample("young", 0.5, SQUIRREL, 53.5, 72.5, 0.137, 0.14, key="redInk", edge=(paper, 9))
            # One seed between the two tellers.
            self.path("M124 103 Q121 109 124 114", pine, 1)
            self.path(
                "M123 109 Q117 111 119 105 Q122 105 123 109 M123 109 Q123 104 128 104 Q128 109 123 109", pine
            )
            self.circle(124, 114, 3.75, "#712d29")
            self.circle(124, 114, 3.15, "#ef472d")
            self.circle(123, 113, 0.65, paper)
        # Let the woven ribbon bloom into a pair of interlocking rosettes.
        # This centre stays open so the line passes through the ornament.
        tone = jade if hare else "#d4784e"
        self.rosette(343, 128, 24, 26, gold, 0.46, 0.78, 1.30)
        self.rosette(343, 128, 20.5, 20, tone, 0.55, 0.88, 1.18)
        self.group("translate(343 128) scale(1.23 1)")
        for ring, w, c in [(14.4, 0.62, gold), (12.9, 0.52, tone)]:
            self.circle(0, 0, ring, c, w, 0.91)
        for i in range(8):
            self.group(f"rotate({i * 45})")
            self.path("M0 0 Q-6 -5 0 -12 Q6 -5 0 0Z", pine, 0, 0.68)
            self.path("M0 0 Q-6 -5 0 -12 Q6 -5 0 0Z", paper, 0.56, 0.94)
            self.path("M0 -3L-1.3 -6.5L0 -9L1.3 -6.5Z", tone)
            self.end()
        self.circle(0, 0, 2.1, gold)
        self.end()
        # A few long engraved needles and bent branches trail after the scene.
        for x, y, a, s in [
            (8, 157, -58, 1.22),
            (10, 154, -26, 1),
            (182, 150, -30, 0.86),
            (293, 147, -130, 0.8),
            (386, 143, -37, 1.38),
        ]:
            self.group(f"translate({x} {y}) rotate({a}) scale({s})")
            self.path("M0 0Q11 3 28 0", gold, 0.62)
            for j in range(8):
                for d in [1, -1]:
                    self.path(
                        f"M{j * 2.7} {sin(j * 0.32)}q4 {d * 0.7} {8 - j * 0.2} {d * (5 - 0.36 * j)}",
                        paper,
                        0.46,
                        0.88,
                    )
            self.end()

    def side(self, hare):
        self.add(
            '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="700" height="270" viewBox="0 0 700 270" stroke-linecap="round" stroke-linejoin="round"><defs>'
        )
        self.add(inkfilter("hareInk", (15, 33, 34), (247, 228, 167), 86, 189))
        self.add(inkfilter("redInk", (67, 30, 31), (255, 202, 125), 63, 160))
        mid = jade if hare else "#c36141"
        self.add(
            f'<radialGradient id="wash"><stop stop-color="#f8dfa1"/><stop offset=".35" stop-color="{paper if hare else "#f2ae71"}"/><stop offset=".64" stop-color="{mid}"/><stop offset="1" stop-color="{mid}" stop-opacity="0"/></radialGradient>'
        )
        for code, colors in [
            ("light", [gold, paper, "#b3d39e" if hare else "#ef8764", gold, red, paper, jade]),
            ("waves", [cold, mid, mid, gold, jade, cold, mid]),
        ]:
            self.add(f'<linearGradient id="{code}" gradientUnits="userSpaceOnUse" x1="0" x2="614">')
            for j, c in enumerate(colors):
                self.add(f'<stop offset="{j / 6}" stop-color="{c}"/>')
            self.add("</linearGradient>")
        self.add("</defs>")
        self.ribbon()
        self.forest()

        self.face(hare)
        self.borders(hare)
        self.add("</svg>")
        return "\n".join(self.lines)

    def borders(self, hare):
        c = jade if hare else "#cf7251"
        self.path("M196 92H655", pine, 16)
        for y in (85, 99):
            self.path(f"M198 {y}H651", c, 0.75)
        for i in [0, 1]:
            self.points([(x, 92 + (4.5 * sin(x * 0.17 + pi * i))) for x in range(199, 651)], c, 0.52, 0.62)
        for x in range(201, 647, 12):
            self.path(f"M{x} 91l1 -1 1 1 -1 1Z", gold)
        # Fine security border on the upper handle. Two lines become one.
        for j in range(9):
            self.points(
                [(x, 35 + (0.78 * j - 3.1) * (1 + sin((x - 303) / 18))) for x in range(311, 422)], c, 0.4, 0.87
            )
        for x in (317.8, 391.7):
            self.circle(x, 41.8, 3.7, pine)
            self.circle(x, 41.8, 3.8, c, 0.58)
        self.star(301, 22, 10, gold, c)
        for a, b in [(337, 341), (408, 412), (414, 415)]:
            self.path(rectangle(a, 24, b, 49), gold if b - a < 2 else c, 0, 0.7)
        # Keep one small detail in the field below the thumb.
        self.group("translate(289 224) rotate(23)")
        for j in [-1, 1]:
            for i in range(4):
                self.path(
                    f"M-24 {j * (14 + i * 1.6)}Q0 {j * (7 + i * 1.6)} 24 {j * (14 + i * 1.6)}", c, 0.64, 0.74
                )
        self.star(0, 0, 9.5, c, gold)
        self.end()
        # A pair of breaks in the gilt edge indicate the two halves.
        for u in (473, 561, 616):
            self.path(f"M{u - 3} 84H{u + 3}V100H{u - 3}Z", pine)
            self.path(f"M{u} 84V100", gold, 0.8)
            self.path(f"M{u} 87l3 5 -3 5 -3 -5Z", c)
            self.circle(u, 92, 1.05, gold)
        # Restrike the back and front edges of the sheet.
        for x, w, col in [
            (10, 2.1, c),
            (14, 0.9, gold),
            (18, 0.62, paper),
            (426, 0.8, gold),
            (432, 3, c),
            (438, 0.8, paper),
            (636, 1, gold),
            (642, 3, c),
            (648, 1, gold),
        ]:
            self.path(f"M{x} 58V182", col, w, 0.88)
        for i in range(4):
            self.points([(37 + 1.5 * sin(0.58 * y + i * pi / 2), y) for y in range(66, 178)], gold, 0.48, 0.54)
        self.circle(25, 90, 11, pine)
        self.circle(25, 90, 11, gold, 0.78)
        self.circle(25, 90, 13.3, c, 0.92)
        for i in range(16):
            a = i * pi / 8
            self.circle(25 + 15 * cos(a), 90 + 15 * sin(a), 0.7, gold)
        # Two lines of the exchange run to the nose, visible over the ribs.
        for i in range(2 if not hare else 1):
            self.path(f"M440 {110 + 3 * i}H636", gold, 0.83, 0.83)

    def crown(self):
        self.add(
            '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="700" height="70" viewBox="0 0 700 70"><defs>'
        )
        self.add(inkfilter("hareInk", (15, 33, 34), (247, 228, 167), 86, 189))
        self.add("</defs>")
        # Developed across the top. X increases into the scene, Z to the left.
        # The two ink colours weave together on top.
        for i in range(9):
            for sign, colour in [(1, jade), (-1, "#c96942")]:
                self.points(
                    [(x, 35 + sign * (3.7 + 0.44 * i) * sin((x - 11) * pi / 93)) for x in range(11, 198)],
                    colour,
                    0.39,
                    0.82,
                )
        for x in (57.5, 150.5):
            self.path(f"M{x - 9} 35l9 -2.6 9 2.6 -9 2.6Z", gold, 0.55, 0.9)
            self.circle(x, 35, 1.18, gold)
        for s, c in [(1, jade), (-1, "#c96942")]:
            for i in range(3):
                self.points([(x, 35 + s * (12 + i * 2 + 2 * sin(0.08 * x))) for x in range(10, 278)], c, 0.68)
        # The keeper sees the same leap, now perpendicular to the side engraving.
        self.group("translate(217 35) rotate(-90) scale(1 -1)")
        self.circle(0, 0, 16.9, pine)
        self.rosette(0, 0, 18, 24, gold, 0.47, 0.94, 1.04)
        self.circle(0, 0, 12, jade)
        self.sample("keeper", 1, HARE, -34.2, -19.2, 0.0445, 0.057, key="hareInk", edge=(paper, 32))
        self.end()
        for s in [-1, 1]:
            self.path(f"M232 35h5M257 {35 + s * 3}H270", gold, 0.85)
            self.path(f"M193 {35 + 13 * s}H242", gold, 0.52)
        # The eight-pointed paper ornament returns over the join.
        self.group("translate(375 35) rotate(-90)")
        self.rosette(0, 0, 11.4, 18, jade, 0.48)
        self.star(0, 0, 7, gold, jade)
        self.end()
        for x, w, c in [
            (346, 1, gold),
            (350, 2, hot),
            (355, 0.8, gold),
            (395, 0.8, gold),
            (400, 2, hot),
            (404, 1, gold),
        ]:
            self.path(f"M{x} 22V48", c, w)
        self.add("</svg>")
        return "\n".join(self.lines)


def render(scans, work):
    notes = work / "notes"
    notes.mkdir()
    for name, digest in SCANS.items():
        source = scans / name
        if hashlib.sha256(source.read_bytes()).hexdigest() != digest:
            raise ValueError(f"Expected the original Wikimedia Commons scan of {name}")
        shutil.copyfile(source, notes / name)
    for name, drawing in (
        ("hare", Plate().side(True)),
        ("squirrels", Plate().side(False)),
        ("crown", Plate().crown()),
    ):
        svg = work / f"{name}.svg"
        svg.write_text(drawing)
        subprocess.run(["resvg", "-z", "6", svg, work / f"{name}.png"], check=True)
