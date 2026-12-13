"""The six finishes in side view, in a 1600 by 680 artboard."""

import math
import random
from math import sin, cos, pi

art = []


def put(s):
    art.append(s)


def start(tr="", opacity=1):
    put(f'<g transform="{tr}" opacity="{opacity}">')


def end():
    put("</g>")


def path(d, f="none", s="none", w=1):
    put(f'<path d="{d}" fill="{f}" stroke="{s}" stroke-width="{w}"/>')


def dot(x, y, r, f, s="none", w=1):
    put(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{f}" stroke="{s}" stroke-width="{w}"/>')


def band(x, y, w, h, c):
    put(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{c}"/>')


def star(x, y, r, c, n=4):
    verts = [
        (
            x + r * (1 if i % 2 == 0 else 0.30) * cos(i * pi / n),
            y + r * (1 if i % 2 == 0 else 0.30) * sin(i * pi / n),
        )
        for i in range(2 * n)
    ]
    path("M" + " ".join("%.2f,%.2f" % v for v in verts) + "Z", c)


def circle(x, y, r, c, count=24):
    dot(x, y, r, "none", c, 2)
    dot(x, y, r + 5, "none", c, 1)
    for i in range(count):
        start(f"translate({x} {y}) rotate({i * 360 / count}) translate(0 {-r - 5})")
        if i % 3 == 0:
            path("M-3 -1L0 -11 3 -1Z", c)
        else:
            dot(0, -4, 1.3, c)
        end()


def flying(x, y, k, c, turn=0):
    start(f"translate({x} {y}) rotate({turn}) scale({k})")
    path(
        "M-53 -23 Q-21 -23 -6 -6 L0 -10 L9 -10 L17 -6 L8 -5 Q24 -25 48 -22 L36 -18 L48 -18 L32 -13 L39 -14 Q14 -8 6 6 L-2 8 L-13 18 L-24 13 L-11 5 Q-17 -9 -46 -13 L-32 -14 L-52 -20 L-36 -18Z",
        c,
    )
    end()


def head(x, y, k, ink, hi, eye, turn=0, flip=1):
    # Curved culmen, separated mandibles, shaggy throat and swept hackles.
    start(f"translate({x} {y}) rotate({turn}) scale({flip * k} {k})")
    path(
        "M-124 51 Q-78 27 -67 -5 L-87 5 L-56 -27 L-72 -19 Q-36 -65 15 -39 L29 -27 Q89 -21 102 12 Q69 2 38 8 L75 13 Q56 22 17 20 L8 44 L4 35 L-16 65 L-13 49 L-52 77 L-42 51 L-98 77 L-82 57 Z",
        ink,
        hi,
        2.1,
    )
    path("M24 -22 Q82 -15 95 6 Q78 0 34 3 L8 -8 L24 -5Z M20 10 Q38 16 63 14 L18 17 L3 6Z", hi)
    path("M32 -14 Q45 -18 50 -11 L36 -10Z", ink)
    path(
        "M-60 -20 Q-18 -51 22 -28 L-8 -29 L-44 -16 L-33 -24Z M-66 16 L-22 -8 L-33 3 L-44 5 L-82 34Z M-67 41 L-17 8 L-38 33 L-34 22Z M-5 20L-22 44 L-12 21 L1 13 L-6 28Z M10 22L2 34 L5 20Z",
        hi,
    )
    path("M-27 -12 Q-8 -28 18 -13 L3 -11 L-5 -3Z", hi)
    dot(-4, -13, 8, ink)
    dot(-4, -13, 5.6, eye)
    dot(-3, -13, 2.4, ink)
    dot(-5, -15, 1.5, "#fff8d2")
    end()


def feather(x, y, length, th, angle, c, t):
    start(f"translate({x} {y}) rotate({angle}) scale({length / 100} {th / 25})")
    path(
        "M0 0Q-16 -23 -59 -12L-48 -7L-64 -10L-94 -3L-108 4Q-65 9 -41 7L-31 4L-35 8Q-12 11 0 0Z",
        c,
        t,
        1.6,
    )
    path("M5 0Q-47 -5 -98 3L-46 -3L-57 -8L-37 -3Z", t)
    end()


def forest(x, y, scale, c):
    start(f"translate({x} {y}) scale({scale})")
    path("M-1 0L-3 -61L0 -104L3 -61L2 0Z", c)
    for i in range(6):
        w = 7 + i * 2.7
        start(f"translate(0 {i * 12 - 98}) scale({w / 18} 1)")
        path("M0 0Q-6 14 -21 22L-12 21L-19 27L0 20L18 26L14 21L21 23Q6 12 0 0Z", c)
        end()
    end()


def roots():
    black = "#101821"
    green = "#498779"
    mint = "#a4c7a6"
    gold = "#ffc254"
    band(68, 125, 1016, 453, "#163735")
    for i in range(2):
        for x in range(91, 1090, 17 + i * 7):
            forest(
                x,
                282 + 12 * i,
                random.uniform(0.32, 0.83) if x < 395 else random.uniform(0.45, 1.12),
                ["#357069", black][i],
            )
    # The roots are strands of the same splash.
    for i in range(12):
        start(f"translate({i * 5 - 24} {i % 3 * 3})")
        path(
            f"M{370 - i * 14} 196 Q551 {185 - i * 6} 649 240 C711 298 620 332 777 527 L764 502 Q723 400 {692 + i * 2} 390 C700 275 780 223 {1030 + i * 12} {158 + i * 10}",
            "none",
            [black, mint, green, black, gold, green][i % 6],
            9 if i % 3 == 0 else 3,
        )
        end()
    for x, y, a in [
        (673, 310, -27),
        (682, 336, 64),
        (711, 384, 24),
        (713, 413, 58),
        (746, 459, 39),
        (729, 454, -58),
        (773, 486, 6),
        (760, 440, 121),
    ]:
        start(f"translate({x} {y}) rotate({a})")
        path(
            "M0 0 Q28 -32 51 -17 Q37 -2 0 0 L40 -16Z",
            gold if y in (336, 454) else green,
            black,
            1.5,
        )
        end()
    dot(628, 214, 65, gold)
    circle(628, 214, 69, mint, 45)
    for i in range(11):
        feather(
            583 - i * 2,
            176 + i * 7,
            308 - i * 13,
            23,
            (-11 + i * 2),
            black,
            [green, mint, green][i % 3],
        )
    head(624, 211, 0.99, black, mint, gold, -3)
    path("M726 230Q707 251 726 258Q740 253 726 230Z", gold, black, 2)
    for i in range(4):
        put(
            f'<ellipse cx="728" cy="260" rx="{13 + 16 * i}" ry="{2 + 3 * i}" fill="none" stroke="{gold}" stroke-width="1.7"/>'
        )
    for x, y in [(247, 226), (896, 191), (948, 224), (772, 190), (145, 229)]:
        star(x, y, 9, gold)
    flying(218, 233, 0.57, black, 9)
    for x in [125, 133, 1013, 1024]:
        band(x, 160, 4, 150, gold)


def paint(draw, file):
    random.seed(192)
    art.clear()
    put(
        '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="1600" height="680" viewBox="0 0 1600 680" stroke-linejoin="round">'
    )
    draw()
    put("</svg>")
    file.write_text("\n".join(art))


def braid(x, y, w, h, body, edge, repeat=56):
    start(f"translate({x} {y}) scale({repeat / 50} {h / 36})")
    for off in [0, 1]:
        for i in range(math.ceil(w / repeat)):
            d = f"M{i * 50} {-15 + off * 30} c20 0 30 {30 - off * 60} 50 {30 - off * 60} s30 {off * 60 - 30} 50 {off * 60 - 30}"
            if i % 2:
                continue
            for col, th in [(body, 12), (edge, 6), (body, 1.3)]:
                path(d, "none", col, th)
    for i in range(1, math.ceil(w / repeat), 2):
        for col, th in [(body, 12), (edge, 6), (body, 1.3)]:
            path(f"M{i * 50} 15 c20 0 30 -30 50 -30", "none", col, th)
    end()


def twins():
    milk = "#efe4c5"
    blue = "#154346"
    black = "#112429"
    gold = "#d1814c"
    band(77, 211, 1060, 335, blue)
    band(77, 224, 1060, 71, milk)
    band(88, 317, 740, 9, gold)
    band(88, 330, 740, 2, milk)
    braid(94, 291, 950, 39, black, gold, 57)
    for flip in [-1, 1]:
        start(f"translate(732 276) scale({flip} 1)")
        path(
            "M17 51 Q83 77 161 21 C194 -3 232 -3 284 2 Q191 12 167 60 Q94 110 17 51Z",
            black,
            milk,
            3,
        )
        for i in range(6):
            feather(103 + i * 8, 6 + i * 5, 180 - i * 16, 22, 170 - i * 3, blue, milk)
        head(102, -5, 0.81, black, milk, gold, -6, -1)
        path("M16 12 C60 13 95 59 167 28 C97 80 46 20 16 19Z", gold, black, 1.6)
        end()
    star(732, 272, 26, gold, 8)
    dot(732, 272, 12, black)
    dot(732, 272, 7, milk)
    for x, y, r in [(304, 290, 42), (752, 422, 51)]:
        dot(x, y, r, black)
        circle(x, y, r - 7, gold, 36)
        for a in range(3):
            start(f"translate({x} {y}) rotate({a * 120}) scale({r / 50})")
            for col, w in [(black, 11), (milk, 6)]:
                path("M-3 -38 C40 12 -51 24 -3 -38Z", "none", col, w)
            end()
        dot(x, y, 6, gold)
    for x in [133, 394, 1009, 1091]:
        band(x, 199, 7, 172, black)
        band(x + 10, 199, 3, 172, gold)
    for y in [384, 484, 495]:
        band(675, y, 170, 5, gold)
    braid(465, 455, 64, 23, black, gold, 42)


def stitch(x, y, px, rows, col, flip=1):
    start(f"translate({x} {y}) scale({flip * px} {px})")
    for j, row in enumerate(rows):
        for i, c in enumerate(row):
            if c in " .":
                continue
            path(f"M{i} {j}l.94 .94m0 -.94l-.94 .94", "none", col[int(c) - 1], 0.46)
    end()


def cloth():
    red = "#db3127"
    bone = "#f7e6bd"
    black = "#261924"
    dark = "#761524"
    bird = [
        "...........11111",
        "..........11231111",
        "..........1111",
        ".........1111",
        "...11...11111",
        "....11.11111",
        "..1..1112111",
        "..11.1122211",
        "...111121211",
        "..111111211",
        "1111111111",
        "...11.1.1",
        "..11..1.1",
        ".....11.11",
    ]
    sun = [
        "....1....",
        ".1.111.1.",
        "..11211..",
        ".1122211.",
        "112212211",
        ".1122211.",
        "..11211..",
        ".1.111.1.",
        "....1....",
    ]
    for x, y, w, h in [
        (45, 286, 154, 144),
        (375, 262, 352, 51),
        (739, 247, 333, 70),
        (567, 331, 107, 117),
    ]:
        start("", 0.94)
        band(x, y, w, h, red)
        band(x, y + 7, w, h - 14, bone)
        for z in [y + 4, y + h - 5]:
            band(x, z, w, 1.6, black)
        end()
    for x, y, px, d in [
        (78, 360, 3.8, 1),
        (760, 253, 3.8, 1),
        (1058, 253, 3.8, -1),
        (583, 347, 4, 1),
    ]:
        stitch(x, y, px, bird, [dark, red, bone], d)
    for x, y, px in [
        (887, 253, 5.6),
        (600, 408, 4.4),
        (202, 395, 3.1),
        (284, 391, 3.1),
        (531, 267, 4.2),
        (138, 309, 4.3),
    ]:
        stitch(x, y, px, sun, [dark, red])
    for x, y, num in [(397, 270, 4), (578, 270, 5), (822, 268, 2), (947, 268, 2), (139, 365, 1)]:
        for i in range(num):
            stitch(x + i * 29, y, 3.1, sun, [red, dark])
    for x in [60, 182, 397, 708, 747, 1062, 572, 656]:
        for j in range(2):
            band(x + 5 * j, 229, 2.4, 222, red if j else bone)
    for i in range(4):
        x = 79 + i * 11
        path(f"M{x} 286l4 -5 3 5Z", red)
    braid(199, 400, 116, 8, dark, bone, 23)


def ember():
    red = "#c3371e"
    burn = "#732022"
    black = "#19151b"
    hot = "#ffbb43"
    egg = "#ffe593"
    band(59, 201, 961, 324, black)
    for i in range(65):
        x = random.randrange(480, 1080)
        y = random.randrange(247, 382)
        path(
            f"M{x} {y} q-120 -59 -340 {random.randrange(-80, 25)} q213 -24 340 0Z",
            random.choice([burn, red, black, black]),
        )
    path(
        "M76 491L119 373 Q170 338 320 337 L501 308 C571 320 469 387 438 415 L358 375 Q452 436 391 517 Q389 430 301 388 L147 390Z",
        burn,
    )
    for i in range(17):
        start(f"translate({i * 4 - 12} {i % 4 * 10})")
        path(
            f"M417 271 Q{301 - i * 15} {350 - i * 10} {123 + i * 4} {210 + i * 4} Q195 253 417 271Z",
            random.choice([black, hot, burn, red]),
        )
        end()
    for r, c in [(81, burn), (67, red), (58, hot), (51, egg)]:
        dot(337, 296, r, c)
    dot(329, 289, 54, black)
    # Fire breaks from the tips of the primaries.
    start("translate(336 299) rotate(-17) scale(1.09)")
    path(
        "M-16 5 Q-59 -15 -122 -109 L-94 -96 L-50 -54 L-86 -106 L-26 -57 L-41 -97 L6 -27 L-2 -89 L23 -25 L24 -11 L63 -15 L82 -6 L60 -7 L42 3 L19 18 L38 35 L9 26 L-6 69 L-13 48 L-28 71 L-23 42 L-69 82 L-43 38 L-84 67 L-50 24 L-59 8Z",
        red,
        black,
        3,
    )
    path(
        "M-89 -86 L-15 -27 L4 -3 L14 -9 L37 -12 L13 1 L4 14 L-36 46 L-23 19 L-49 23 L-5 4Z M-44 -64 L-2 -24 L6 -9Z M-65 42 L-17 16 L-29 31Z",
        hot,
    )
    dot(37, -9, 3, egg)
    end()
    for i in range(72):
        x = random.randint(385, 1013)
        y = random.randint(252, 347)
        path(f"M{x} {y}l-9 -7 18 2Z", random.choice([red, hot, black, egg]))
    for x, y, k, a in [
        (415, 414, 0.96, 27),
        (446, 459, 0.58, -13),
        (434, 490, 0.32, 16),
        (559, 294, 1.15, 10),
        (682, 322, 0.81, -21),
        (765, 290, 0.77, 20),
        (841, 281, 0.63, -8),
        (911, 315, 0.5, 26),
        (955, 277, 0.32, 5),
    ]:
        flying(x, y, k, hot if x < 500 or x in (559, 841) else black, a)
    for x in [133, 141, 976, 992]:
        path(f"M{x} 198l-44 213", "none", red, 5)


def ferry():
    night = "#151933"
    sky = "#343a72"
    bone = "#e2d9bd"
    ice = "#83c1cd"
    band(80, 140, 900, 393, night)
    for i in range(28):
        y = 190 + i * 6
        path(f"M75 {y}q174 -72 330 0t341 0t320 0", "none", sky, 1 + i % 4)
    for i in range(156):
        x = random.randint(84, 945)
        y = random.randint(178, 320)
        if i % 10:
            dot(x, y, random.uniform(0.9, 2.1), ice)
        else:
            star(x, y, random.randint(6, 11), bone)
    circle(702, 232, 58, ice, 36)
    # White beak and deep orbital cavity, bones trailing back through the wing.
    start("translate(691 231) rotate(6)")
    path(
        "M-80 17 Q-63 -56 -10 -46 Q18 -46 41 -18 Q101 -22 145 22 Q83 6 42 13 L25 9 L17 19 L0 21 L-11 38 L-17 26 L-28 27 L-49 34Z",
        bone,
        night,
        4,
    )
    path(
        "M-29 3 C-33 -42 12 -43 23 -11 Q24 17 -16 22Z M42 -7 Q82 -10 110 9 L47 4Z M-49 -9 L-36 -23 L-45 19 L-62 12Z",
        night,
    )
    path("M-33 42 L-29 32 L-4 35 L20 19 L119 18 L41 26 L1 43 L-26 52Z", bone)
    star(0, -6, 9, ice)
    end()
    for i in range(11):
        x = 625 - i * 18
        path(f"M{x} 225q-22 -8 -34 11l-32 {55 - i * 3} 11 -9 36 -39Z", bone)
        path(f"M{x} 216l-45 -8 19 -4 -52 -20 77 17Z", ice)
    for x, y, k in [(168, 242, 0.5), (230, 327, 0.7), (338, 242, 0.4), (870, 257, 0.73)]:
        flying(x, y, k, bone, -12)
    start("translate(737 439) scale(.93)")
    dot(0, -21, 49, sky)
    dot(11, -27, 43, night)
    path("M-55 -17 Q-39 6 45 -4 Q53 -4 54 -25 L59 -23 Q58 3 35 17 L-30 17Z", bone)
    path("M-1 -5 L-1 -57 L25 -21 L4 -18Z", ice)
    for i in range(7):
        y = 22 + i * 6
        path(f"M-58 {y}q14 -6 28 0t28 0t28 0t28 0", "none", ice if i % 3 == 0 else sky, 2)
    end()
    for x in [142, 151, 391, 846, 855]:
        band(x, 152, 3, 228, ice)


def tide():
    paper = "#f8eaca"
    red = "#dd3326"
    navy = "#102342"
    blue = "#225583"
    foam = "#fbefce"
    pale = "#84b1b2"
    band(75, 194, 1464, 292, paper)
    start("translate(277 285) rotate(-8)")
    for i in range(16):
        start(f"rotate({22.5 * i})")
        path("M0 0 L1400 -138 L1400 138Z", red)
        end()
    dot(0, 0, 44, red)
    end()
    # Fuji, with streaks of snow and distant foothills.
    path("M347 339 Q457 319 543 253 L584 250 Q659 302 792 330 L814 401 H366Z", blue)
    path(
        "M442 315 L543 253 L584 250 L666 294 L592 268 L624 294 L575 268 L566 292 L565 266 L523 308 L540 270 L493 302 L514 277Z",
        foam,
    )
    path(
        "M363 343 L435 310 L494 328 Q540 320 571 305 L605 314 L740 286 L846 330 L795 393 H373Z",
        navy,
    )
    for x, y, w in [
        (383, 273, 122),
        (419, 279, 55),
        (596, 246, 165),
        (643, 253, 123),
        (120, 267, 64),
        (768, 281, 160),
        (945, 259, 155),
        (1368, 238, 153),
    ]:
        path(f"M{x} {y}h{w}l-9 4h{-w}Z", paper)
    for x, y, k in [
        (113, 342, 0.87),
        (142, 340, 0.49),
        (170, 335, 0.68),
        (745, 319, 0.71),
        (715, 319, 0.43),
    ]:
        forest(x, y, k, navy)
    path("M44 342Q210 302 315 326 T631 325 T900 294 T1210 280 T1563 276 V507 H44Z", navy)

    # Three rows of scalloped water. Each lifted crest has its own foam fingers.
    def crest(x, y, k):
        start(f"translate({x} {y}) scale({k})")
        path(
            "M-150 27 Q-84 23 -56 -28 C-1 -124 53 -51 44 -34 C29 -64 -10 -27 24 -7 Q42 4 95 14 L96 55 H-157Z",
            blue,
            navy,
            3,
        )
        for i, col in enumerate((pale, navy, paper, navy, pale)):
            path(
                f"M-136 {29 + i * 6} Q{-64 + i * 6} 29 {-51 + i * 7} -21 Q{-11 + i * 2} {-86 + i * 8} 22 {-54 + i * 2}",
                "none",
                col,
                2.1,
            )
        path(
            "M-76 -1 Q-63 -56 -17 -70 Q23 -85 45 -47 L42 -31 Q28 -55 20 -41 Q7 -57 0 -29 Q-6 -47 -17 -30 Q-14 -59 -33 -30 Q-29 -57 -53 -21 L-54 -32Z",
            foam,
        )
        for dx, dy in [
            (46, -31),
            (23, -39),
            (2, -28),
            (-20, -28),
            (-32, -26),
            (-58, -10),
            (10, -82),
            (58, -14),
            (-12, -79),
        ]:
            dot(dx, dy, 3, foam)
        end()

    for x, y, k in [
        (105, 387, 0.59),
        (247, 375, 0.43),
        (431, 392, 0.74),
        (616, 373, 0.66),
        (837, 327, 0.63),
        (973, 309, 0.9),
        (1102, 314, 0.48),
        (1246, 298, 0.6),
        (1378, 303, 0.91),
        (1518, 305, 0.67),
    ]:
        crest(x, y, k)
    for i in range(6):
        for j in range(18):
            x = 59 + j * 85 + 38 * (i % 2)
            y = 388 - 0.058 * x + i * 12
            path(f"M{x} {y} q42 -40 85 0", "none", [foam, pale, navy][i % 3], 2.65)
    for x, y, k, a in [(1063, 249, 0.79, 4), (1187, 246, 0.55, -9)]:
        start(f"translate({x} {y}) rotate({a}) scale({k})")
        path(
            "M-82 14 L-25 3 Q-19 -5 -63 -58 L-33 -52 Q-7 -33 7 -3 Q39 -7 48 -17 L58 -17 L88 -14 L58 -11 Q-6 28 -21 14Z",
            foam,
            navy,
            2.6,
        )
        path(
            "M-17 10 L-53 57 L-42 32 L-61 54 L-43 19 L-71 37 L-39 6Z M-64 -58 L-34 -52 L-14 -30 L-42 -47 L-35 -31Z M46 -12 L58 -17 L90 -14 L54 -11Z",
            navy,
        )
        dot(53, -17, 4, red)
        end()
    for x in (93, 898, 913, 1512, 1520):
        band(x, 190, 4.2, 247, navy)
    for x in (906, 1528):
        band(x, 188, 4, 235, paper)
