"""What a check of a resource's cook needs (calls_026g.py): the files a cook asked for as their loaders leave them in memory,
the cook's own query, and a resource manager that writes down what it is told. The memory it gives is the case's own, at the
same address in both exes, so what a cook makes is compared with its pointers."""
import struct
import zlib

import calls_026g as calls
import laid_world_026g as laid
import patch_026g as patch
from check_bullet_flight_026g import Thing

ALLOCATE, FINISH, END, END_MANAGED = 0xE4F90, 0xF0D00, 0xE0210, 0xE01B0
HEAP_SIZE = 0x40000
#: at EXTRA: where the next word is written down, the memory the next one who asks is given (0: none left), and where the
#: functions of the manager's own go to instead
TOLD_AT, MEMORY, STANDS_IN = calls.EXTRA, calls.EXTRA + 4, calls.EXTRA + 8
BOOLEAN, INTEGER, FLOAT, NAMED, INDEXED, TEXT = range(6)
NODE = 24
#: how the manager's own functions are told apart in what is written down
ASKED, FINISHED, ENDED = 0x6B736121, 0x656E6F64, 0x646E6521

EXTRA = f"""
    dd 0, 0
    jmp near allocates
    jmp near finishes
    jmp near ends
    jmp near ends
ends:                                   ; EAX whose count came to nought, ECX the resource
    push edi
    mov edi, [{TOLD_AT}]
    mov dword [edi], {ENDED:#x}
    mov [edi + 4], ecx
    mov [edi + 8], eax
    add dword [{TOLD_AT}], 12
    pop edi
    ret
allocates:                              ; (what for), EAX how many bytes, ESI whose
    push edi
    push ecx
    mov edi, [{TOLD_AT}]
    mov dword [edi], {ASKED:#x}
    mov [edi + 4], eax
    mov [edi + 8], esi
    mov eax, [esp + 12]
    mov ecx, [eax]
    mov [edi + 12], ecx
    mov ecx, [eax + 4]
    mov [edi + 16], ecx
    add dword [{TOLD_AT}], 20
    xor eax, eax
    xchg eax, [{MEMORY}]
    pop ecx
    pop edi
    ret 4
finishes:                               ; (the query, what came of it, is a failure told of, which one)
    push esi
    push edi
    mov edi, [{TOLD_AT}]
    mov dword [edi], {FINISHED:#x}
    add edi, 4
    lea esi, [esp + 12]
    mov ecx, 4
    rep movsd
    mov [{TOLD_AT}], edi
    pop edi
    pop esi
    ret 16
{laid.heap(calls.BEYOND, HEAP_SIZE)}"""


def jump(at, to):
    return b"\xE9" + struct.pack("<i", to - at - 5)


def node(program, kind, value, key=None):
    """A value of a config, as its loader leaves it: its key and what it leads to are addresses."""
    if kind == TEXT:
        value, count = program.put(value + b"\0"), len(value) + 1
    elif kind in (NAMED, INDEXED):
        value, count = program.put(b"".join(value)) if value else 0, len(value)
    else:
        count = 0
    if isinstance(value, float):
        value, = struct.unpack("<I", struct.pack("<f", value))
    name = 0 if key is None else program.put(key + b"\0")
    return struct.pack("<5I2H", value, 0, name, 0, zlib.crc32(key or b""), kind, count)


def reversed_table():
    """The checksum's table by the high byte of its entries."""
    out = {}
    for low in range(256):
        value = low
        for _ in range(8):
            value = value >> 1 ^ (0xEDB88320 if value & 1 else 0)
        out[value >> 24] = low, value
    return out


BACK = reversed_table()


def forged(prefix, checksum):
    """A name that begins so and has this checksum, or None if one of its last four bytes were 0."""
    want = checksum ^ 0xFFFFFFFF
    for _ in range(4):
        low, value = BACK[want >> 24]
        want = (want ^ value) << 8 & 0xFFFFFFFF | low
    out = (want ^ zlib.crc32(prefix) ^ 0xFFFFFFFF).to_bytes(4, "little")
    return None if 0 in out else prefix + out


def config(program, root):
    """A config's resource, held by the results it came in, by who asks and by a third."""
    return program.put(Thing(0x110, _D0=3, _108=program.put(root)))


def query(program, asked_with=0):
    """The query a cook works for."""
    return program.put(Thing(0x2C4, _158=asked_with))


def results(program, query, files, succeeded=1, failures=()):
    """What a cook asked for: `files`, and of each that did not come why, and that it did not."""
    made = Thing(0x130 + 0x2E0 * len(files), _20=query, _38=len(files), _40=succeeded)
    for n, file in enumerate(files):
        made.has(**{f"_{0x12C + 0x2E0 * n:X}": file})
    for n, (error, outcome) in enumerate(failures):
        made.has(**{f"_{0x150 + 0x2E0 * n:X}": error, f"_{0x154 + 0x2E0 * n:X}": outcome})
    return program.put(made)


def listens(program, words=16):
    """From here on the manager writes down what it is told."""
    program.write(TOLD_AT, program.put(bytes(4 * words)))


def everything(program, but=()):
    """Compares all that was put, as the calls leave it, but the words at `but`."""
    start = calls.FRAME + calls.THINGS
    end = start + len(program.things)
    for at, size in (*sorted(but), (end, 0)):
        if at > start:
            program.keep(calls.WORD, "all there was before", start, at - start)
        start = at + size


class Cooks(calls.Check):
    """`spare`: a program's bytes that the original leaves as they were, and ours are nought."""

    def __init__(self, setup="", **kept):
        # ours keeps some of the memory it asked for from one case to the next
        super().__init__(setup=f"    call heap_once\n{setup}", extra=EXTRA, room=HEAP_SIZE, **kept)

    def exes(self, original, built):
        return tuple(self.answered(one) for one in super().exes(original, built))

    @staticmethod
    def answered(exe):
        exe = bytearray(exe)
        for n, at in enumerate((ALLOCATE, FINISH, END, END_MANAGED)):
            place = patch.file_offset(at)
            exe[place:place + 5] = jump(at, STANDS_IN + 5 * n)
        return bytes(exe)

    def difference(self, program, one, other):
        one, other = bytearray(one), bytearray(other)
        for at, size in program.spare:
            at -= calls.FRAME
            one[at:at + size] = bytes(size)
            if other[at:at + size] == b"\xCD" * size:      # the original too, with another turn taken
                other[at:at + size] = bytes(size)
        return super().difference(program, bytes(one), bytes(other))
