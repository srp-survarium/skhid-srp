"""A physics world laid by hand into the memory of a check, for the original and for the built exe alike. The original
asks the laid one: a btCollisionWorld with a btAxisSweep3 and the two trees of its btDbvtBroadphase
(check_object_queries_026g.world_of). The built exe has a world of its own (patch 476, world_contents), so there the same
objects are put into one that its own functions make, in the order in which the original's trees offer them: each as a
box that has its leaf's box around it, and then again as what it is."""
import struct
import subprocess
import tempfile
from pathlib import Path

#: bullet_physics_world's make and unmake, which the built exe replaces
MAKE, UNMAKE = 0x74B20, 0x74F20
#: the import slots of HeapAlloc, GetProcessHeap and HeapFree
HEAP_ALLOC, PROCESS_HEAP, HEAP_FREE = 0x87004C, 0x870050, 0x870054
#: how far around a shape's box an object's reaches (gContactBreakingThreshold)
AROUND_M = struct.unpack("<f", struct.pack("<f", 0.02))[0]
#: enough of that heap for a world
ROOM_SIZE = 0x40000
#: in the laid world: the built exe's own, 0 before it is made; and where its objects are listed: how many, then each
OWN, LIST = 0, 4
#: in a laid object: where the box is that it is while it is put into the built exe's world, its middle and its halves
#: (seat)
SEAT = 4
#: a btBoxShape's class
BOX_METHODS = 0x9E4AFC


def heap(room, size):
    """What the process's heap is to the built exe: blocks of powers of two in `room`, each class with its free ones."""
    return f"""
heap_once:                              ; before every case, for an exe that keeps what it has from one to the next
    cmp dword [has_heap], 0
    jne process_heap
    inc dword [has_heap]
heap_anew:                              ; nothing in it any more, and the import slots its own
    mov dword [room_end], {room}
    push edi
    mov edi, free_blocks
    mov ecx, 32
    xor eax, eax
    rep stosd
    pop edi
    mov dword [{HEAP_ALLOC}], heap_alloc
    mov dword [{PROCESS_HEAP}], process_heap
    mov dword [{HEAP_FREE}], heap_free
process_heap:
    ret
align 4
has_heap: dd 0
heap_alloc:                             ; (heap, flags, bytes)
    push ebx
    mov ecx, [esp + 16]
    add ecx, 8 + 7
    bsr ecx, ecx
    inc ecx                             ; 8 bytes in front of the block say its class
    mov eax, [free_blocks + ecx * 4]
    test eax, eax
    jz .new
    mov ebx, [eax]
    mov [free_blocks + ecx * 4], ebx
    jmp .given
.new:
    mov ebx, 1
    shl ebx, cl
    mov eax, [room_end]
    add ebx, eax
    cmp ebx, {room + size}
    ja .full
    mov [room_end], ebx
    mov [eax], ecx
    add eax, 8
.given:
    pop ebx
    ret 12
.full: ud2
heap_free:                              ; (heap, flags, block)
    mov edx, [esp + 12]
    mov ecx, [edx - 8]
    mov eax, [free_blocks + ecx * 4]
    mov [edx], eax
    mov [free_blocks + ecx * 4], edx
    mov eax, 1
    ret 12
align 4
room_end: dd {room}
free_blocks: times 32 dd 0
"""


def code(room, size):
    return f"""
world_asked:                            ; (the laid world): the one to ask
    mov eax, [esp + 4]
    cmp byte [{MAKE}], 0xE9
    jne .there
    cmp dword [eax + {OWN}], 0
    jne .made
    push ebx
    push esi
    push edi
    push ebp
    mov ebp, eax
    mov dword [{HEAP_ALLOC}], heap_alloc
    mov dword [{PROCESS_HEAP}], process_heap
    mov dword [{HEAP_FREE}], heap_free
    mov ecx, laid_physics
    call {MAKE}
    mov eax, [laid_physics + 0x3C]
    mov [ebp + {OWN}], eax
    mov esi, [ebp + {LIST}]
    mov edi, [esi]
.object:
    dec edi
    js .all
    add esi, 4
    mov ebx, [esi]
    push edi
    push dword [ebx + 0xCC]
    mov dword [ebx + 0xCC], seated
    mov edx, [ebx + {SEAT}]
%assign lane 0
%rep 16
    push dword [ebx + 0x10 + lane]
%if lane >= 0x30
    mov eax, [edx + lane - 0x30]
    mov [ebx + 0x10 + lane], eax
    mov eax, [edx + 0x10 + lane - 0x30]
    mov [seated + 0x20 + lane - 0x30], eax
%else
    mov dword [ebx + 0x10 + lane], (lane % 0x14 == 0) * __float32__(1.0)
%endif
%assign lane lane + 4
%endrep
    mov eax, [ebx + 0xC8]
    movzx ecx, word [eax + 6]
    push ecx
    movzx ecx, word [eax + 4]
    push ecx
    mov dword [ebx + 0xC8], 0           ; it is in no world yet
    push ebx
    mov ecx, [ebp + {OWN}]
    mov eax, [ecx]
    call [eax + 0x1C]
%assign lane 0x3C
%rep 16
    pop dword [ebx + 0x10 + lane]
%assign lane lane - 4
%endrep
    pop dword [ebx + 0xCC]
    pop edi
    jmp .object
.all:
    mov eax, ebp
    pop ebp
    pop edi
    pop esi
    pop ebx
.made:
    mov eax, [eax + {OWN}]
.there:
    ret 4
world_done:                             ; (the laid world): it is asked no more
    mov eax, [esp + 4]
    cmp byte [{MAKE}], 0xE9
    jne .there
    mov eax, [eax + {OWN}]
    mov [laid_physics + 0x3C], eax
    mov ecx, laid_physics
    call {UNMAKE}
.there:
    ret 4
align 4
laid_physics: times 0x100 db 0
align 16
seated: dd {BOX_METHODS}, 0, 0, 0, 1.0, 1.0, 1.0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
{heap(room, size)}"""


def assembled(text):
    with tempfile.TemporaryDirectory(prefix="laid-world-") as folder:
        source, out = Path(folder, "code.asm"), Path(folder, "code.bin")
        source.write_text(text)
        subprocess.run(["nasm", "-w-all", "-f", "bin", "-o", out, source], check=True)
        return out.read_bytes()


class InUnicorn:
    """The same in a Unicorn that has the exe's sections mapped."""
    AT, STACK, RETURN = 0x51000000, 0x51001000, 0x51000FFC
    ROOM = 0x51002000

    def __init__(self, emu):
        from unicorn import UC_PROT_ALL
        self.emu = emu
        emu.mem_map(self.AT, self.ROOM + ROOM_SIZE - self.AT, UC_PROT_ALL)
        emu.mem_write(self.AT, assembled(f"bits 32\norg {self.AT}\n{code(self.ROOM, ROOM_SIZE)}"))

    def asked(self, laid):
        """The world that the exe is to ask: the laid one, or its own of the same objects, which is made anew."""
        from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EIP, UC_X86_REG_ESP
        self.emu.mem_write(laid + OWN, bytes(4))
        self.emu.mem_write(self.STACK - 8, struct.pack("<2I", self.RETURN, laid))
        self.emu.reg_write(UC_X86_REG_ESP, self.STACK - 8)
        self.emu.emu_start(self.AT, self.RETURN, count=1_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == self.RETURN, hex(self.emu.reg_read(UC_X86_REG_EIP))
        return self.emu.reg_read(UC_X86_REG_EAX)


def f32(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]


def bits(value, by):
    """The float `by` steps from it, away from 0 or towards it."""
    return struct.unpack("<f", struct.pack("<I", struct.unpack("<I", struct.pack("<f", value))[0] + by))[0]


def side(low, high):
    """The middle and the half of what the built exe gives this side of a box, its room around it; or None."""
    for by in (0, 1, -1, 2, -2):
        middle = f32((low + high) / 2)
        middle = bits(middle, by) if middle else middle
        half = f32(f32(high - AROUND_M) - middle)
        for more in (0, 1, -1, 2, -2):
            one = bits(half, more) if half else half
            if f32(f32(middle - one) - AROUND_M) == low and f32(f32(middle + one) + AROUND_M) == high:
                return middle, one
    return None


def box(low, high):
    """The box, or a side beside it that an object of the built exe can have around it."""
    sides = []
    for a, b in zip(map(f32, low), map(f32, high)):
        for _ in range(8):
            if side(a, b):
                break
            middle = f32((a + b) / 2)
            half = f32(f32(b - AROUND_M) - middle)
            a, b = f32(f32(middle - half) - AROUND_M), f32(f32(middle + half) + AROUND_M)
        assert side(a, b), (a, b)
        sides.append((a, b))
    return [a for a, _ in sides], [b for _, b in sides]


def seat(low, high):
    """What an object has at SEAT to have this box, one of box()'s, around it in the built exe's world."""
    sides = [side(a, b) for a, b in zip(low, high)]
    return struct.pack("<8f", *(m for m, _ in sides), 0.0, *(h for _, h in sides), 0.0)
