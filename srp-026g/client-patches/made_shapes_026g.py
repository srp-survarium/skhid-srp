"""The meshes and the compounds of a check, made by the functions of the exe that is asked: a btBvhTriangleMeshShape's
constructor and its tree (0xA7950, 0xA8A40, as create_btBvhTriangleMeshShape 0x7A6E0 calls them), a btCompoundShape's
constructor and its addChildShape (0x8A230, 0x8A3E0); and what the game does to a compound then: a child is moved
(updateChildTransform 0x8A620), the whole is scaled (setLocalScaling 0x8AD90), a child is taken out
(removeChildShapeByIndex 0x8A6F0). What each exe needs to find its way in a shape is its own: the
original a btQuantizedBvh and a btDbvt, the built one ours (patch 477, world_things)."""
import struct
from dataclasses import dataclass, field

import laid_world_026g as laid
import native_run_026g as native

MESH_METHODS, MESH_SIZE, COMPOUND_SIZE = 0x9E4A84, 0x60, 0x60
MAKE_MESH, MAKE_MESH_TREE, MAKE_COMPOUND, ADD_CHILD = 0xA7950, 0xA8A40, 0x8A230, 0x8A3E0
MOVE_CHILD, SCALE_COMPOUND, REMOVE_CHILD = 0x8A620, 0x8AD90, 0x8A6F0
TRIANGLE_SOURCE_METHODS = 0x9E3248
#: a child as a compound lists it (its place, its shape), here for the program
CHILD_SIZE = 0x50


@dataclass
class Mesh:
    #: where its MESH_SIZE bytes are, and the btTriangleIndexVertexArray it is made of
    at: int
    source: int
    margin: float
    triangles: int

    def orders(self):
        return struct.pack("<4I", 0, self.at, self.source, struct.unpack("<I", struct.pack("<f", self.margin))[0])

    def room(self):
        return 0x800 + 0x100 * self.triangles


@dataclass
class Compound:
    #: where its COMPOUND_SIZE bytes are, and its children, CHILD_SIZE bytes each
    at: int
    children: int
    count: int
    #: what is done to it then, as the program's orders
    changes: list = field(default_factory=list)

    def move(self, child, place):
        """`place`: where the transform is."""
        self.changes.append(struct.pack("<4I", 2, self.at, child, place))

    def scale(self, scaling):
        """`scaling`: where the vector is. No mesh may be in it."""
        self.changes.append(struct.pack("<4I", 3, self.at, scaling, 0))

    def remove(self, child):
        """The last one gets its number."""
        self.changes.append(struct.pack("<4I", 4, self.at, child, 0))
        self.count -= 1

    def orders(self):
        added = self.count + sum(struct.unpack_from("<I", change)[0] == 4 for change in self.changes)
        return struct.pack("<4I", 1, self.at, self.children, added) + b"".join(self.changes)

    def room(self):
        return 0x800 + 0x200 * (self.count + len(self.changes))


def source(memory_put, corners, scaling=(1.0, 1.0, 1.0)):
    """A btTriangleIndexVertexArray of one part with these corners, three a triangle."""
    vertices = memory_put(b"".join(struct.pack("<3f", *(v / s for v, s in zip(c, scaling))) for c in corners))
    indices = memory_put(struct.pack(f"<{len(corners)}I", *range(len(corners))))
    part = memory_put(struct.pack("<8I", len(corners) // 3, indices, 12, len(corners), vertices, 12, 2, 0))
    return memory_put(struct.pack("<4I", TRIANGLE_SOURCE_METHODS, 0, 0, 0) + struct.pack("<4f", *scaling, 0.0)
                      + struct.pack("<5I", 0, 1, 1, part, 1) + bytes(12))


def program(at, orders, room, size):
    """Makes what `orders` says, what the exe allocates for it in `room`; how far that got is at `at` + 8 then."""
    return laid.assembled(f"""
bits 32
org {at}
    jmp start
times 8 - ($ - $$) db 0xCC
top: dd {room}
start:
    mov dword [0xA7AAF0], take
    mov dword [0xA7AAF4], give
    mov dword [{laid.HEAP_ALLOC}], heap_alloc
    mov dword [{laid.PROCESS_HEAP}], give
    mov dword [{laid.HEAP_FREE}], heap_free
    mov ebp, orders
.order:
    cmp ebp, orders_end
    jae .done
    mov esi, [ebp + 4]
    push ebp
    mov eax, [ebp]
    jmp [.does + eax * 4]
align 4
.does: dd .mesh, .compound, .move, .scale, .remove
.mesh:
    mov eax, esi
    mov edi, [ebp + 8]
    call {MAKE_MESH}
    mov ebp, [esp]
    mov esi, [ebp + 4]
    mov dword [esi], {MESH_METHODS}
    mov dword [esi + 0x40], 0
    mov dword [esi + 0x44], 0
    mov byte [esi + 0x48], 1
    mov byte [esi + 0x49], 0
    call {MAKE_MESH_TREE}
    mov ebp, [esp]
    mov esi, [ebp + 4]
    mov eax, [ebp + 12]
    mov [esi + 0x0C], eax
    jmp .made
.compound:
    call {MAKE_COMPOUND}
    mov ebp, [esp]
    mov edi, [ebp + 8]
    mov ebx, [ebp + 12]
.child:
    dec ebx
    js .made
    push ebx
    push edi
    mov eax, edi
    push dword [edi + 0x40]
    call {ADD_CHILD}
    pop edi
    pop ebx
    add edi, {CHILD_SIZE}
    jmp .child
.move:
    push 1
    push esi
    mov eax, [ebp + 8]
    mov edx, [ebp + 12]
    call {MOVE_CHILD}
    jmp .made
.scale:
    push dword [ebp + 8]
    mov ecx, esi
    call {SCALE_COMPOUND}
    jmp .made
.remove:
    push dword [ebp + 8]
    call {REMOVE_CHILD}
    jmp .made
.made:
    pop ebp
    add ebp, 16
    jmp .order
.done:
    mov ebx, {native.KEPT[0]}
    mov esi, {native.KEPT[1]}
    mov edi, {native.KEPT[2]}
    mov ebp, {native.KEPT[3]}
    ret
take:                                   ; Bullet's allocator: (bytes, alignment)
    mov ecx, [esp + 4]
bump:
    mov eax, [top]
    add ecx, 15
    and ecx, -16
    add ecx, eax
    cmp ecx, {room + size}
    ja full
    mov [top], ecx
give:
    ret
full: ud2
heap_alloc:                             ; (heap, flags, bytes)
    mov ecx, [esp + 12]
    call bump
    ret 12
heap_free:
    ret 12
align 16
orders: db {", ".join(map(str, b"".join(orders)))}
orders_end:
""")


def native_memory(exe, base, memory, shapes):
    """`memory`, which is at `base`, with the `shapes` made in it by the exe's own functions."""
    if not shapes:
        return memory
    at = base + len(memory) + 15 & ~15
    orders, size = [shape.orders() for shape in shapes], sum(shape.room() for shape in shapes)
    room = at + 0x1000 + sum(map(len, orders))
    text = program(at, orders, room, size)
    assert at + len(text) <= room
    whole = (memory + bytes(at - base - len(memory)) + text).ljust(room + size - base, b"\0")
    (made, left), = native.Runner().run(exe, native.Job(at, (), base, whole, base, [whole]))
    assert native.keeps(left, 0), [hex(v) for v in left]
    top, = struct.unpack_from("<I", made, at + 8 - base)
    return made[:top - base]


class InUnicorn:
    """The same in a Unicorn that has the exe's sections mapped."""
    AT, SIZE, STACK_SIZE = 0x52000000, 0x200000, 0x10000

    def __init__(self, emu):
        from unicorn import UC_PROT_ALL
        self.emu, self.next = emu, self.AT + self.STACK_SIZE
        emu.mem_map(self.AT, self.SIZE, UC_PROT_ALL)

    def put(self, made, size=0):
        at, self.next = self.next, self.next + max(len(made), size) + 15 & ~15
        self.emu.mem_write(at, made)
        return at

    def make(self, shape):
        """Makes the Mesh or the Compound by the exe's own functions; its address."""
        from unicorn.x86_const import UC_X86_REG_EIP, UC_X86_REG_ESP
        orders, returned = [shape.orders()], self.AT + 0x10
        text = program(self.next, orders, self.next + 0x1000, shape.room())
        assert len(text) <= 0x1000
        slots = [(at, bytes(self.emu.mem_read(at, 4)))
                 for at in (0xA7AAF0, 0xA7AAF4, laid.HEAP_ALLOC, laid.PROCESS_HEAP, laid.HEAP_FREE)]
        self.emu.mem_write(self.next, text)
        self.emu.mem_write(self.AT + self.STACK_SIZE - 16, struct.pack("<I", returned))
        self.emu.reg_write(UC_X86_REG_ESP, self.AT + self.STACK_SIZE - 16)
        self.emu.emu_start(self.next, returned, count=1_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == returned, hex(self.emu.reg_read(UC_X86_REG_EIP))
        for at, held in slots:
            self.emu.mem_write(at, held)
        self.next, = struct.unpack("<I", self.emu.mem_read(self.next + 8, 4))
        return shape.at


def leaves(memory, base, shape):
    """The boxes the original has around a mesh's triangles or a compound's children, and the steps they are rounded to."""
    word = lambda at: struct.unpack_from("<I", memory, at - base)[0]
    floats = lambda at: struct.unpack_from("<3f", memory, at - base)
    single = lambda v: struct.unpack("<f", struct.pack("<f", v))[0]
    out = {}
    if isinstance(shape, Mesh):
        tree = word(shape.at + 0x40)
        low, scale, nodes = floats(tree + 0x10), floats(tree + 0x30), word(tree + 0x94)
        side = lambda q, k: single(low[k] + single(q * single(1.0 / scale[k])))
        for n in range(2 * shape.triangles - 1):
            *steps, number = struct.unpack_from("<6Hi", memory, nodes + 16 * n - base)
            if number >= 0:
                out[number] = [side(q, k) for k, q in enumerate(steps[:3])], [side(q, k) for k, q in enumerate(steps[3:])]
        return [out[n] for n in range(shape.triangles)], [1.0 / s for s in scale]
    pending = [word(word(shape.at + 0x40))] if shape.count else []
    while pending:
        node = pending.pop()
        first, second = word(node + 0x24), word(node + 0x28)
        if second:
            pending += first, second
        else:
            out[first] = list(floats(node)), list(floats(node + 0x10))
    return [out[n] for n in range(shape.count)], [0.0] * 3
