"""A physics world laid by hand into the memory of a check, for the original and for the built exe alike. The original
asks the laid one: a btCollisionWorld with a btAxisSweep3 and the two trees of its btDbvtBroadphase
(check_object_queries_026g.world_of). The built exe has a world of its own (patch 476, world_contents), so there the same
objects are put into one that its own functions make: each with the box its leaf has, in the order in which the original's
trees offer them."""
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
#: in a laid object: its leaf
LEAF = 4


def heap(room, size):
    """What the process's heap is to the built exe: blocks of powers of two in `room`, each class with its free ones."""
    return f"""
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
    mov edi, [ebx + 0xCC]
    push dword [edi]
    mov dword [edi], boxes_class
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
    pop dword [edi]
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
boxes_class: dd 0, .box                 ; getAabb(place of an object, lowest, highest): its leaf's box, without the room
.box:
    mov ecx, [esp + 4]
    mov ecx, [ecx - 0x10 + {LEAF}]
%assign lane 0
%rep 3
    mov eax, [esp + 8]
    movss xmm0, [ecx + lane]
    addss xmm0, [.around]
    movss [eax + lane], xmm0
    mov eax, [esp + 12]
    movss xmm0, [ecx + 0x10 + lane]
    subss xmm0, [.around]
    movss [eax + lane], xmm0
%assign lane lane + 4
%endrep
    ret 12
.around: dd {struct.unpack("<I", struct.pack("<f", AROUND_M))[0]}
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


def box(low, high):
    """The box as an object of the built exe can have it: what is left of its numbers without the room and with it."""
    f32 = lambda v: struct.unpack("<f", struct.pack("<f", v))[0]

    def stays(v, room):
        v = f32(v)
        for _ in range(4):
            if (then := f32(f32(v + room) - room)) == v:
                return v
            v = then
        raise ValueError(v)
    return [stays(v, AROUND_M) for v in low], [stays(v, -AROUND_M) for v in high]
