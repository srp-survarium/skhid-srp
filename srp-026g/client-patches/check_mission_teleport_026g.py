"""The game's own functions that a mission's teleport calls (rust/patches/src/vostok/mission_teleport.rs), run in Unicorn from
the exe on made-up memory:

    python check_mission_teleport_026g.py <survarium.exe>

- base_player::set_transform (0x2DAB70) puts the player's feet at the point and writes his yaw and pitch;
- the physics frame's matrix (0x74470) and bullet_character_controller::set_transform (0x7F6D0) stand his capsule on those feet,
  z mirrored, and leave its speeds alone (the adapter ends them itself).

It does not run the adapter, and no match: the move in a running game is seen only in the game. The head's matrix
(0x2DA4B0), which needs a skeleton, is replaced by a `ret`. Requires Python `unicorn`.
"""
import math
import struct
import sys

from unicorn import UC_ARCH_X86, UC_MODE_32, Uc
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESP

SET_PLAYER, TO_PHYSICS, SET_CONTROLLER, HEAD = 0x2DAB70, 0x74470, 0x7F6D0, 0x2DA4B0
DATA, STACK, STOP = 0x20000000, 0x30000000, 0x31000000
PLAYER, CONTROLLER, FEET, MATRIX = DATA, DATA + 0x20000, DATA + 0x60000, DATA + 0x61000


def load(path):
    """The exe's sections at their addresses; the addresses of this file are these."""
    data = open(path, "rb").read()
    header = struct.unpack_from("<I", data, 0x3C)[0]
    sections, optional = struct.unpack_from("<H", data, header + 6)[0], struct.unpack_from("<H", data, header + 20)[0]
    base, size = struct.unpack_from("<I", data, header + 52)[0], struct.unpack_from("<I", data, header + 80)[0]
    emu = Uc(UC_ARCH_X86, UC_MODE_32)
    emu.mem_map(base, (size + 0xFFF) & ~0xFFF)
    for index in range(sections):
        at = header + 24 + optional + 40 * index
        virtual_size, address, raw_size, raw = struct.unpack_from("<IIII", data, at + 8)
        emu.mem_write(base + address, data[raw:raw + min(raw_size, virtual_size or raw_size)])
    for start in (DATA, STACK, STOP):
        emu.mem_map(start, 0x100000)
    return emu


def floats(emu, at, count):
    return list(struct.unpack(f"<{count}f", emu.mem_read(at, 4 * count)))


def call(emu, function, stack=(), **registers):
    esp = STACK + 0x80000
    emu.mem_write(esp, struct.pack(f"<{1 + len(stack)}I", STOP, *stack))
    emu.reg_write(UC_X86_REG_ESP, esp)
    for register, value in registers.items():
        emu.reg_write({"eax": UC_X86_REG_EAX, "ecx": UC_X86_REG_ECX, "edx": UC_X86_REG_EDX}[register], value)
    emu.emu_start(function, STOP, count=100000)
    return emu.reg_read(UC_X86_REG_ESP) - esp - 4


def near(got, want, what):
    assert all(abs(a - b) < 1e-4 for a, b in zip(got, want)), f"{what}: {got}, not {want}"


def main(path):
    emu = load(path)
    emu.mem_write(HEAD, b"\xC3")
    feet, yaw = [12.5, 3.25, -40.0], 1.25
    emu.mem_write(FEET, struct.pack("<3f", *feet))
    bits = lambda value: struct.unpack("<I", struct.pack("<f", value))[0]
    popped = call(emu, SET_PLAYER, (PLAYER, bits(yaw), bits(0.0)), ecx=FEET)
    assert popped == 12, f"set_transform pops {popped}"
    near(floats(emu, PLAYER + 0x43C, 3), feet, "the player's feet")
    near(floats(emu, PLAYER + 0x490, 1), [yaw], "his yaw")
    near(floats(emu, PLAYER + 0x48C, 1), [0.0], "his pitch")
    forward = floats(emu, PLAYER + 0x42C, 3)
    near([math.hypot(forward[0], forward[2]), forward[1]], [1.0, 0.0], "his forward is level")

    popped = call(emu, TO_PHYSICS, edx=PLAYER + 0x40C, ecx=MATRIX)
    assert popped == 0 and emu.reg_read(UC_X86_REG_EAX) == MATRIX, "to_bullet returns its output and pops nothing"
    near(floats(emu, MATRIX + 0x30, 3), [feet[0], feet[1], -feet[2]], "the matrix of the physics frame")

    radius, half = 0.3, 0.6
    emu.mem_write(CONTROLLER + 0x1D0, struct.pack("<3f", radius, half, 0.2))
    emu.mem_write(CONTROLLER + 0x1F0, struct.pack("<I", 0))
    emu.mem_write(CONTROLLER + 0x2C770, struct.pack("<3f", 0.0, -9.0, 0.0))
    popped = call(emu, SET_CONTROLLER, (CONTROLLER,), eax=MATRIX)
    assert popped == 4, f"the controller's set_transform pops {popped}"
    position = floats(emu, CONTROLLER + 0xB0, 3)
    near([position[0], position[2]], [feet[0], -feet[2]], "the capsule over the feet")
    near([position[1]], [feet[1] + 0.2 + radius], "its centre over the feet by the two heights of its stance")
    near(floats(emu, CONTROLLER + 0x2C770, 3), [0.0, -9.0, 0.0], "its fall speed is left")
    print("mission teleport: the game's own set_transform pair puts a player and his capsule at the point")


if __name__ == "__main__":
    main(sys.argv[1])
