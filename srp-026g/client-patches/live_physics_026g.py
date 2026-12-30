"""A physics world of the game's own in a row of calls (calls_026g.py): each exe makes its own one with its own functions,
at the same place in both, and what is put into it are objects that the check lays out, whose places it knows. `SETUP` is
what the program does first, `extra` what stands at EXTRA with what a check has there itself, from MORE on, and `ROOM` is
the memory past the row's."""
import math
import struct

import calls_026g as calls
import check_closest_points_026g as shapes
import check_object_queries_026g as queries
import check_physics_tick_026g as tick
import check_walk_step_026g as walk
import laid_world_026g as laid
import made_shapes_026g as made_shapes

#: the world (survarium's bullet_physics_world), what the engine allocates for it, and what the built exe's own does
WORLD, HEAP, HEAP_SIZE = calls.BEYOND, calls.BEYOND + 0x100, 0xA00000
OWN_HEAP = HEAP + HEAP_SIZE
ROOM = OWN_HEAP + laid.ROOM_SIZE - calls.BEYOND
#: btGhostObject's constructor (ESI), its size, and what of it is laid here: where it is, where it is drawn, its shapes,
#: and whose it is
MAKE_GHOST, GHOST_SIZE, PLACE, DRAWN, SHAPE, ROOT_SHAPE, USER = 0xA66F0, 0x140, 0x10, 0x50, 0xCC, 0xD4, 0xF8
#: in the physics world's contents: what puts an object in, and out
PUTS_IN, TAKES_OUT, UPDATE_BOX = 0x1C, 0x20, 0x750F0
#: at EXTRA: such a one (which, the object, ..); an object goes to a place (the object, the place); and what a check adds
IN_WORLD, GOES, MORE = calls.EXTRA, calls.EXTRA + 0x20, calls.EXTRA + 0x60
#: how far what is not to touch a shape is from it, and how deep what is to touch it is in it
CLEAR_M = 0.15
MARGIN_M = 0.04

SETUP = f"""
    mov dword [{queries.SSE2_FLAG}], 1
    mov dword [heap], {HEAP}
    mov dword [{walk.ALLOCATOR}], allocator
{"".join(f"    mov dword [{at}], __float32__({value})" + chr(10) for at, value in walk.SETTINGS.items())}
{"".join(f"    mov byte [{at}], {value}" + chr(10) for at, value in walk.FLAGS.items())}
    or dword [0x2261864], 1             ; the dispatcher's empty algorithm, made without the C library's exit list
    mov dword [0x2261320], 0x9E43EC
    mov dword [nodes], nodes + 0x20     ; the listeners' map takes its nodes from the C++ library's list of free ones
    mov dword [nodes + 0x20], nodes + 0x40
    mov dword [nodes + 0x40], 0
    mov dword [0xAF00F0], nodes
    call heap_anew                      ; our own world asks the process's heap
    mov edi, {WORLD}
    mov ecx, 0x40
    xor eax, eax
    rep stosd
    push 0
    mov eax, {WORLD}
    call {tick.WORLD_CTOR}
    mov ecx, {WORLD}
    mov dword [ecx + 0x24], allocator
    call {tick.WORLD_INITIALIZE}
"""


#: the memory that SETUP takes: a check whose EXTRA has other calls first has it behind them
MEMORY = f"""
align 4
allocator: dd .class
.class: times 4 dd 0
    dd .take, .again, .give
.take:
    push dword [esp + 4]
    call zeroed
    add esp, 4
    ret 20
.again:                                 ; (block, bytes, ..): a larger one, with what was in the first
    push dword [esp + 8]
    call zeroed
    add esp, 4
    mov edx, [esp + 4]
    test edx, edx
    jz .new
    push esi
    push edi
    mov esi, edx
    mov edi, eax
    mov ecx, [esp + 16]
    shr ecx, 3                          ; it doubles at least: half of the new one is all that can be the old one's
    rep movsd
    pop edi
    pop esi
.new: ret 24
.give: ret 16
{laid.heap(OWN_HEAP, laid.ROOM_SIZE)}
zeroed:                                 ; (bytes): but for the largest, which the broadphase lays out itself
    push edi
    mov edi, [heap]
    mov ecx, [esp + 8]
    add ecx, 15
    and ecx, -16
    add [heap], ecx
    cmp dword [heap], {HEAP + HEAP_SIZE}
    ja .full
    mov eax, edi
    cmp ecx, 0x10000
    ja .laid
    push edi
    shr ecx, 2
    xor eax, eax
    rep stosd
    pop eax
.laid:
    pop edi
    ret
.full: ud2
heap: dd 0
nodes: times 24 dd 0
"""


#: what a walker asks: a check whose own code begins otherwise has it somewhere else, and says where
WALKS = f"""
in_world:
    mov ecx, [{WORLD} + 0x3C]
    pop edx
    pop eax
    push edx
    add eax, [ecx]
    jmp [eax]
times {GOES - IN_WORLD} - ($ - in_world) db 0
    push esi
    push edi
    mov eax, [esp + 12]
    lea edi, [eax + {PLACE}]
    mov esi, [esp + 16]
    mov ecx, 16
    rep movsd
    push eax
    mov ecx, {WORLD}
    call {UPDATE_BOX}
    pop edi
    pop esi
    ret 8
times {MORE - IN_WORLD} - ($ - in_world) db 0
"""


def extra(more):
    return f"""{WALKS}{more}
{MEMORY}"""


def rotated(place, v):
    """A direction of the world's in the place's own ways."""
    basis, _ = place
    return [sum(basis[k][row] * v[k] for k in range(3)) for row in range(3)]


class Solid:
    """A simple shape: a check knows how far from it a point is."""

    def __init__(self, kind, x, y=0.0, z=0.0):
        self.kind, self.x, self.y, self.z = kind, x, y, z

    def bytes(self):
        dims = {shapes.SPHERE: (self.x, 0.0, 0.0), shapes.CAPSULE: (self.x, self.y, self.x)}.get(self.kind)
        margin = {shapes.SPHERE: 0.0, shapes.CAPSULE: self.x}.get(self.kind, MARGIN_M)
        return shapes.Shape(self.kind, dims or [of - margin for of in (self.x, self.y, self.z)], margin).bytes()

    def reach(self):
        return {shapes.SPHERE: self.x, shapes.CAPSULE: self.x + self.y}.get(self.kind) or math.hypot(self.x, self.y, self.z)

    def out(self, place, point):
        """How far out of it a point is: less than nothing within."""
        x, y, z = rotated(place, [a - b for a, b in zip(point, place[1])])
        if self.kind == shapes.SPHERE:
            return math.hypot(x, y, z) - self.x
        if self.kind == shapes.CAPSULE:
            return math.hypot(x, max(abs(y) - self.y, 0.0), z) - self.x
        over = (abs(x) - self.x, abs(y) - self.y, abs(z) - self.z) if self.kind == shapes.BOX \
            else (math.hypot(x, z) - self.x, abs(y) - self.y)
        return math.hypot(*(max(one, 0.0) for one in over)) + min(max(over), 0.0)


def a_solid(rng, least=0.8, most=2.5):
    kind = rng.choice((shapes.SPHERE, shapes.BOX, shapes.CYLINDER, shapes.CAPSULE))
    x, y, z = (rng.uniform(least, most) for _ in range(3))
    return Solid(kind, x, y, x if kind == shapes.CYLINDER else z)


def a_place(rng, middle=(0.0, 0.0, 0.0), around=0.0):
    turn, lean = rng.choice((0.0, rng.uniform(-math.pi, math.pi))), rng.choice((0.0, 0.0, rng.uniform(-0.5, 0.5)))
    (s, c), (t, d) = ((math.sin(of), math.cos(of)) for of in (turn, lean))
    return ((c, s * t, s * d), (0.0, d, -t), (-s, c * t, c * d)), [at + rng.uniform(-around, around) for at in middle]


def within(outer, inner):
    """Where something is whose place is said within another."""
    basis, origin = outer
    by, at = inner
    return (tuple(tuple(sum(basis[r][k] * by[k][c] for k in range(3)) for c in range(3)) for r in range(3)),
            [sum(basis[r][k] * at[k] for k in range(3)) + origin[r] for r in range(3)])


class Form:
    """A shape that an exe makes: a simple one, or several of them."""

    def __init__(self, rng, program):
        self.parts = [(a_solid(rng), queries.HERE)]
        made = [program.put(solid.bytes()) for solid, _ in self.parts]
        self.at = made[0]
        if rng.random() < 0.3:
            self.parts = [(a_solid(rng, 0.6, 1.6), a_place(rng, around=1.5)) for _ in range(rng.choice((1, 2, 3)))]
            self.at = program.put(bytes(made_shapes.COMPOUND_SIZE))
            program.call(made_shapes.MAKE_COMPOUND, esi=self.at)
            for solid, place in self.parts:
                program.call(made_shapes.ADD_CHILD, program.put(solid.bytes()), eax=program.put(queries.transform(place)),
                             esi=self.at)

    def out(self, place, point):
        return min(solid.out(within(place, at), point) for solid, at in self.parts)


def a_ghost(program, shape, place, user):
    """What meets others in the world and pushes nobody: a btGhostObject, in no world yet."""
    one, at = program.put(b"", GHOST_SIZE), program.put(queries.transform(place))
    program.call(MAKE_GHOST, esi=one)
    for to in (PLACE, DRAWN):
        program.op(calls.COPY, ecx=16, esi=at, edi=one + to)
    for to, what in ((SHAPE, shape), (ROOT_SHAPE, shape), (USER, user)):
        program.write(one + to, what)
    return one


class Walker:
    """Who walks through it, upright: a capsule by its feet."""
    RADIUS, HALF = 0.35, 0.5

    def __init__(self, program, feet, user, group, mask, walks=IN_WORLD):
        self.program, self.walks, middle = program, walks - IN_WORLD, self.middle(feet)
        shape = program.put(Solid(shapes.CAPSULE, self.RADIUS, self.HALF).bytes())
        self.object = a_ghost(program, shape, (shapes.IDENTITY, middle), user)
        program.call(self.walks + IN_WORLD, PUTS_IN, self.object, group, mask)

    @classmethod
    def middle(cls, feet):
        return [feet[0], feet[1] + cls.RADIUS + cls.HALF, feet[2]]

    def goes(self, feet):
        self.program.call(self.walks + GOES, self.object, self.program.put(queries.transform((shapes.IDENTITY, self.middle(feet)))))

    def leaves(self):
        self.program.call(self.walks + IN_WORLD, TAKES_OUT, self.object)

    @classmethod
    def out(cls, feet, form, place):
        """How far who stands there is from a form: less than nothing if in it."""
        x, y, z = cls.middle(feet)
        return min(form.out(place, (x, y + cls.HALF * n / 8, z)) for n in range(-8, 9)) - cls.RADIUS


def feet_near(rng, forms, around=1.5):
    """Where somebody can stand by some forms ((form, place), ..), clearly in or out of each."""
    while True:
        middle = rng.choice(forms)[1][1] if forms else (0.0, 0.0, 0.0)
        far = rng.choice((0.3, 1.0, 1.0, around, 12.0))
        feet = [at + rng.uniform(-far, far) * 2 for at in middle]
        feet[1] = middle[1] + rng.uniform(-1.5, 0.5)
        if all(abs(Walker.out(feet, *one)) > CLEAR_M for one in forms):
            return feet
