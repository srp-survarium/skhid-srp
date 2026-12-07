#!/usr/bin/env python3
"""Patch 308 (player_kit): another player's kit in the information window carries its pockets'
size and pocket skills (docs/notes/client_patch.md "Another player's pockets"), the default build
beside the original.

    python check_player_kit_026g.py <original survarium.exe>

Requires Python `unicorn`. lobby_menu::fill_victory_screen_player (0x29E2C0) runs from the site
(0x29E685, after a kit's artifact_slots) to the instruction after it, in both exes, on a made-up
lobby menu, profile and frame: EBX the menu (+690h its movie's holder, +311Dh the player's
pocket_slot_size, +9Ch its game, whose +53A4h is the dictionary), ESP the frame ([esp+13h] the
kit's index, [esp+3Ch] the kit's object, [esp+39Ch] the profile, whose kit n has its modifiers at
+0F4h + n x 704h). Stand-ins: apply_kit_parameter (0x2F7660) keeps its arguments and answers a
pocket size; the AS3 object interface's SetMember (0x7C6A20) keeps the member's name and value.

What the kit's object is given:
- the original: nothing;
- the build: pocket_size, apply_kit_parameter's answer's low byte, asked of modifier 11h of that
  kit of that profile on the player's pocket_slot_size with the game's dictionary;
  additional_medicine, heavy_grenades and heavy_traps from the kit's own modifiers 43 and 47
  (Additional Medicine, Toxic Smoke, Bear Trap), each kit its own;
- both go on where the original does, the stack and the kept registers as it.
The function's bytes but the hook's are the original's.
"""
import os
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_EIP, UC_X86_REG_XMM0)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])    # a span hook's bytes (patch_026g.RUST_HOOKS)
import patch_026g as base

FUNCTION, FUNCTION_END = 0x29E2C0, 0x29ED5A
SITE, SPAN = 0x29E685, 6
APPLY_KIT_PARAMETER, SET_MEMBER = 0x2F7660, 0x7C6A20
AS3_OBJECT_INTERFACE = 0x8FC288
THREAD_SLOT = 0x870118
HEAP, STUBS, STACK, PROFILE = 0x30000000, 0x38000000, 0x39000000, 0x3A000000
MENU, HOLDER, GAME, DICTIONARY, INTERFACE, OBJECT = (HEAP + n * 0x1000 for n in range(6))
FRAME = STACK + 0x4000
POCKET_BASE = 1
UINT, BOOL, OBJECT_KIND = 4, 2, 0x0A
KIT_STRIDE, KIT_MODIFIERS = 0x704, 0xF4
MEDICAL, TECHNICAL = 0xAC, 0xBC
ADDITIONAL_MEDICINE = float(1 << 15)
TOXIC_SMOKE = 995328.0        # technical-skills' weight(13): Toxic Smoke rank 1
BEAR_TRAP = -15925248.0       # Bear Trap's rank takes LOW (weight(16)) away

failed = 0


def check(ok, what):
    global failed
    failed += not ok
    print(f"  {'ok' if ok else 'FAIL'}  {what}")


class Lobby:
    def __init__(self, data, kit, answer, modifiers):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (HEAP, STUBS, STACK):
            emu.mem_map(at, 0x10000, UC_PROT_ALL)
        emu.mem_map(PROFILE, 0x5000, UC_PROT_ALL)
        self.u32(THREAD_SLOT, STUBS + 0x80)
        emu.mem_write(STUBS + 0x80, b"\xB8\x01\x00\x00\x00\xC3")    # GetCurrentThreadId: mov eax,1 / ret
        self.u32(MENU + 0x690, HOLDER)
        emu.mem_write(MENU + 0x311D, bytes([POCKET_BASE]))
        self.u32(MENU + 0x9C, GAME)
        self.u32(GAME + 0x53A4, DICTIONARY)
        self.u32(INTERFACE, AS3_OBJECT_INTERFACE)
        emu.mem_write(FRAME + 0x13, bytes([kit]))
        self.u32(FRAME + 0x3C, INTERFACE)
        self.u32(FRAME + 0x40, OBJECT_KIND)
        self.u32(FRAME + 0x44, OBJECT)
        self.u32(FRAME + 0x39C, PROFILE)
        for n, (medical, technical) in enumerate(modifiers):
            at = PROFILE + KIT_MODIFIERS + n * KIT_STRIDE
            emu.mem_write(at + MEDICAL, struct.pack("<f", medical))
            emu.mem_write(at + TECHNICAL, struct.pack("<f", technical))
        self.answer = answer
        self.given, self.asked = [], []
        emu.hook_add(UC_HOOK_CODE, self.apply_kit_parameter, begin=APPLY_KIT_PARAMETER, end=APPLY_KIT_PARAMETER)
        emu.hook_add(UC_HOOK_CODE, self.set_member, begin=SET_MEMBER, end=SET_MEMBER)

    def u32(self, at, value=None):
        if value is None:
            return struct.unpack("<I", self.emu.mem_read(at, 4))[0]
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def ret(self, pops, eax=1):
        esp = self.emu.reg_read(UC_X86_REG_ESP)
        self.emu.reg_write(UC_X86_REG_ESP, esp + 4 + pops)
        self.emu.reg_write(UC_X86_REG_EIP, self.u32(esp))
        self.emu.reg_write(UC_X86_REG_EAX, eax)

    def string(self, at):
        return bytes(self.emu.mem_read(at, 64)).split(b"\0")[0].decode()

    def apply_kit_parameter(self, *_):
        """AL the kit, ECX the parameter, the base, the profile and the dictionary by the stack;
        XMM0 the value; the caller pops."""
        esp = self.emu.reg_read(UC_X86_REG_ESP)
        base_value = struct.unpack("<f", self.emu.mem_read(esp + 4, 4))[0]
        self.asked.append((self.emu.reg_read(UC_X86_REG_EAX) & 0xFF, self.emu.reg_read(UC_X86_REG_ECX),
                           base_value, self.u32(esp + 8), self.u32(esp + 0xC)))
        self.emu.reg_write(UC_X86_REG_XMM0, struct.unpack("<I", struct.pack("<f", self.answer))[0])
        self.ret(0, self.emu.reg_read(UC_X86_REG_EAX))

    def set_member(self, *_):
        """The AS3 object interface's SetMember (thiscall, `ret 10h`): the object, the name, the
        value, whether a display object."""
        esp = self.emu.reg_read(UC_X86_REG_ESP)
        target, name, value = self.u32(esp + 4), self.string(self.u32(esp + 8)), self.u32(esp + 0xC)
        kind, data = self.u32(value + 4), self.u32(value + 8)
        shown = data if kind == UINT else bool(data & 0xFF) if kind == BOOL else ("?", kind)
        self.given.append((target == OBJECT, name, shown))
        self.ret(0x10)

    def run(self):
        """From the site to the instruction after it: what the kit's object was given."""
        regs = {UC_X86_REG_EBX: MENU, UC_X86_REG_ESI: 0x1234, UC_X86_REG_EDI: 0x4321, UC_X86_REG_EBP: 0}
        for reg, value in regs.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, FRAME)
        self.emu.emu_start(SITE, SITE + SPAN, count=200_000)
        kept = all(self.emu.reg_read(reg) == value for reg, value in regs.items())
        on = (self.emu.reg_read(UC_X86_REG_EDX) == HOLDER and self.emu.reg_read(UC_X86_REG_ESP) == FRAME and kept)
        return self.given, self.asked, on


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    installs = {h[0]: h for h in base.rust_hooks(original)}
    at = base.file_offset(SITE)
    check(SITE in installs and built[at] == 0xE9 and original[at] != 0xE9, f"{SITE:#x}: a jump to the build's hook")
    cuts = [(FUNCTION, SITE), (SITE + SPAN, FUNCTION_END)]
    same = all(built[base.file_offset(a):base.file_offset(b)] == original[base.file_offset(a):base.file_offset(b)]
               for a, b in cuts)
    check(same, f"{FUNCTION:#x}..{FUNCTION_END:#x} but the hook: the original's bytes")

    modifiers = [(0.0, 0.0), (ADDITIONAL_MEDICINE, TOXIC_SMOKE), (0.0, BEAR_TRAP)]
    stock = Lobby(original, 1, 2.7, modifiers).run()
    check(stock == ([], [], True), f"the original gives the kit nothing more: {stock}")
    for kit, answer, members in (
            (0, 3.0, (3, False, False, False)),
            (1, 2.7, (2, True, True, False)),
            (2, 5.0, (5, False, False, True))):
        given, asked, on = Lobby(built, kit, answer, modifiers).run()
        size, medicine, grenades, traps = members
        want = [(True, "pocket_size", size), (True, "additional_medicine", medicine),
                (True, "heavy_grenades", grenades), (True, "heavy_traps", traps)]
        check(asked == [(kit, 0x11, float(POCKET_BASE), PROFILE, DICTIONARY)],
              f"kit {kit}: modifier 11h of that kit of the profile on pocket_slot_size, with the dictionary: {asked}")
        check(given == want and on, f"kit {kit}: {want}, the stack and registers as the original's: {given}, {on}")

    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all checks passed")


if __name__ == "__main__":
    main()
