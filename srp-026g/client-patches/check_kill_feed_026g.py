#!/usr/bin/env python3
"""Run patch 67 (kill_feed_026g.asm: the kill feed's wall, ricochet and pain icons) in
the default build on made-up game objects.

    python check_kill_feed_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, the
arena with them; the patch's three sites run from the game's own code:

- the event: a player dies (base_player::generate_killed_event, 0x2DA170,
  whole: a_match_026g.py) with what is left of their parts, by a bullet that
  went through so many things and glanced off so many, by a blow, by a
  grenade. The world's event must be the original's but for +8, whose life it
  ended (patch 281), and +5: for a bullet, someone else the killer (the
  cause icon not 3) and no melee hit: 4 when the bullet has
  a reflection (0.69d0's ricochet_icon), else 1 when it has segments (its
  penetration_icon); 2 when the pain pool is empty and body and head are
  not. Cases:
  a bullet death, a pain death, both pools empty, the head empty, pain all
  but empty, a bullet through a wall, a ricochet, pierces and a reflection,
  through another player, through a wall with no killer, a headshot through
  a wall, a ricochet to pain, a ricochet with no killer, melee hits (their
  bullet straight, and with segments and a reflection), no
  bullet, the parts in another order;
- the argument: the hud's event handler (0x23B5F0) from 0x23B6F0 to its call
  of on_player_killed (0x23B704), edi = that node: the original pushes the
  cause icon as the fifth argument, the build the cause icon and the flags
  in its second byte, the other four alike;
- the row: on_player_killed (0x237C70) from 0x23814F (after extra_icon) to
  its Invoke of root.add_log_message (0x2381A5), with that fifth argument, a
  made-up description object (its interface's SetMember a stub that records
  the member, the GFx value's type and data) and the hud: the original sets
  mastery_icon; the build penetration_icon, ricochet_icon and pain_icon
  (ints, 0 or 1, the flags) and then mastery_icon, and arrives with the registers, the frame and
  the value as the original's.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP

import a_match_026g as a_match
import patch_026g as base

HANDLER_FROM, HANDLER_CALL = 0x23B6F0, 0x23B704       # the hud's event handler, its kill case
ROW_FROM, ROW_INVOKE = 0x23814F, 0x2381A5             # on_player_killed after extra_icon, its Invoke
OBJECTS, STACK, TEXT, STUB = 0x20000000, 0x21000000, 0x22000000, 0x23000000
THREAD_SLOT = 0x870118
NODE = OBJECTS
HUD, HOLDER, UI, MOVIE, DESCRIPTION = (OBJECTS + 0x8000 + 0x100 * i for i in range(5))
REGS = (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP)
WALL, PAIN, RICOCHET = 1, 2, 4
VICTIM, KILLER, WEAPON_ICON, SPAWNED = 7, 3, 17, 400


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (OBJECTS, STACK, TEXT, STUB):
            emu.mem_map(at, 0x10000, UC_PROT_ALL)
        emu.mem_write(STUB, b"\xC3")
        emu.hook_add(UC_HOOK_CODE, self.set_member, begin=STUB, end=STUB)
        emu.mem_write(STUB + 0x80, b"\xB8\x01\x00\x00\x00\xC3")              # GetCurrentThreadId: mov eax,1 / ret
        self.word(THREAD_SLOT, STUB + 0x80)
        self.members = []
        self.match = a_match.Match(emu, STACK + 0x8000)
        self.match.plays(KILLER)
        self.victim = self.match.plays(VICTIM, spawned=SPAWNED)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at, size=4):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0] if size == 4 else bytes(self.emu.mem_read(at, size))

    def text(self, at):
        return bytes(self.emu.mem_read(at, 64)).split(b"\0")[0].decode()

    def set_member(self, emu, address, size, _):
        """A GFx object interface's SetMember: thiscall (data, name, &value, is
        a display object), `ret 10h`; al 1."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        data, name, value, display = (self.read(sp + 4 * i) for i in range(1, 5))
        self.members.append((emu.reg_read(UC_X86_REG_ECX), data, self.text(name), self.read(value + 4),
                             self.read(value + 8), display))
        emu.reg_write(UC_X86_REG_EAX, 1)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + 16)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def run(self, start, until, sp, regs):
        for reg, value in regs.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(start, until, count=100000)
        return {reg: self.emu.reg_read(reg) for reg in REGS}, self.emu.reg_read(UC_X86_REG_ESP)

    def event(self, health, segments, reflections, cause, bullet=True, order=a_match.BODY_OF, melee=False, by=None):
        """The world's event of a death that the kill feed's cause icon is of. health: {part: what is left}."""
        match = self.match
        match.has(self.victim, order, **health)
        by = by if by is not None else a_match.NOBODY if cause == 3 else KILLER
        item = match.item(icon=WEAPON_ICON)
        shot = match.bullet(item, segments, reflections, blow=melee, icon=WEAPON_ICON) if bullet else 0
        event = match.is_killed(self.victim, 12345, by, "brain" if cause == 1 else "chest", item, shot)
        return self.read(event, 0x2C)

    def handler(self, node):
        """The event handler from 0x23B6F0 to its call of on_player_killed:
        the five arguments it pushed."""
        self.emu.mem_write(NODE, node)
        sp = STACK + 0x8000
        regs = {UC_X86_REG_EBX: HUD, UC_X86_REG_EDI: NODE, UC_X86_REG_ESI: 0x05050505, UC_X86_REG_EBP: 0x19FF00}
        out, esp = self.run(HANDLER_FROM, HANDLER_CALL, sp, regs)
        return [self.read(esp + 4 * i) for i in range(5)], esp - sp, out

    def row(self, fifth):
        """on_player_killed from 0x23814F to its Invoke: the members set."""
        emu = self.emu
        emu.mem_write(OBJECTS + 0x8000, bytes(0x800))
        self.word(HUD + 8, HOLDER)
        self.word(HOLDER + 0x108, UI)
        self.word(UI + 4, MOVIE)
        self.word(DESCRIPTION, DESCRIPTION + 0x40)                 # the interface's vtable
        self.word(DESCRIPTION + 0x40 + 0x14, STUB)                 # SetMember
        sp = STACK + 0x8000
        emu.mem_write(STACK, bytes(0x10000))
        frame = {0x14: 0, 0x18: 3, 0x1C: fifth & 0xFF,             # the value: extra_icon's int
                 0x2C: DESCRIPTION, 0x30: 0x0A, 0x34: 0x0DA7A,      # the description (interface, type, data)
                 0xF4: HUD, 0xF8: 1, 0xFC: 2, 0x100: 17, 0x104: fifth}
        for at, value in frame.items():
            self.word(sp + at, value)
        self.members = []
        regs = {UC_X86_REG_EBX: 4, UC_X86_REG_ESI: 3, UC_X86_REG_EDI: 0, UC_X86_REG_EBP: 0x19FF00,
                UC_X86_REG_EAX: 0x0A0A0A0A, UC_X86_REG_ECX: 0x0C0C0C0C, UC_X86_REG_EDX: 0x0D0D0D0D}
        out, esp = self.run(ROW_FROM, ROW_INVOKE, sp, regs)
        return out, esp - sp, list(self.members), self.read(sp, 0x110)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Run(original), Run(bytes(built))
    failed = 0

    def report(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    cases = (
        ("a bullet to the body: body empty, pain left", {"body": 0, "pain": 0.3}, 0, 0, 0, {}, 0),
        ("a pain death: pain empty, body and head left", {"pain": 0, "body": 0.6, "head": 0.4}, 0, 0, 0, {}, PAIN),
        ("one hit empties pain and body together: damage, not pain (the owner)", {"pain": 0, "body": 0}, 0, 0, 0, {}, 0),
        ("one hit empties pain and head together, not a headshot bone: damage, not pain",
         {"pain": 0, "head": 0, "body": 0.7}, 0, 0, 0, {}, 0),
        ("a headshot: head and pain empty", {"pain": 0, "head": 0}, 0, 0, 1, {}, 0),
        ("a headshot that left the head: pain empty", {"pain": 0, "head": 0.1}, 0, 0, 1, {}, PAIN),
        ("pain all but empty", {"pain": 1e-7, "body": 0}, 0, 0, 0, {}, 0),
        ("a toxic death: infection empty", {"infection": 0}, 0, 0, 3, {}, 0),
        ("through a wall to the body", {"body": 0}, 1, 0, 0, {}, WALL),
        ("a ricochet to the body", {"body": 0}, 1, 1, 0, {}, RICOCHET),
        ("two pierces and a ricochet: the ricochet, no wall (0.69d0)", {"body": 0}, 3, 1, 0, {}, RICOCHET),
        ("a ricochet, then a pierce: the ricochet, no wall", {"body": 0}, 2, 1, 0, {}, RICOCHET),
        ("a ricochet to pain", {"pain": 0, "body": 0.5}, 2, 2, 0, {}, RICOCHET | PAIN),
        ("a ricochet, no killer", {"body": 0}, 1, 1, 3, {}, 0),
        ("a ricochet, the victim himself", {"body": 0}, 1, 1, 3, {"by": VICTIM}, 0),
        ("a melee hit (its bullet straight)", {"body": 0}, 0, 0, 0, {"melee": True}, 0),
        ("a melee hit whose bullet has segments: no wall (0.69d0)", {"body": 0}, 2, 0, 0, {"melee": True}, 0),
        ("a melee hit whose bullet has a reflection: no ricochet", {"body": 0}, 2, 1, 0, {"melee": True}, 0),
        ("a melee hit by pain: the pain icon alone", {"pain": 0, "body": 0.4}, 1, 0, 0, {"melee": True}, PAIN),
        ("through another player to the body", {"body": 0}, 1, 0, 0, {}, WALL),
        ("through a wall, no killer", {"body": 0}, 1, 0, 3, {}, 0),
        ("through a wall, the victim himself", {"body": 0}, 1, 0, 3, {"by": VICTIM}, 0),
        ("through a wall, a headshot", {"head": 0}, 1, 0, 1, {}, WALL),
        ("through a wall to pain", {"pain": 0, "body": 0.2}, 2, 0, 0, {}, WALL | PAIN),
        ("no bullet (a grenade), pain empty", {"pain": 0}, 5, 0, 0, {"bullet": False}, PAIN),
        ("pain first in the list", {"pain": 0}, 0, 0, 0, {"order": ("pain", "head", "body")}, PAIN),
    )
    print("the event (generate_killed_event, whole)")
    nodes = []
    for what, health, segments, reflections, cause, extra, flags in cases:
        a = stock.event(health, segments, reflections, cause, **extra)
        b = patched.event(health, segments, reflections, cause, **extra)
        node = bytearray(a)
        node[5] = flags
        node[8:12] = struct.pack("<I", SPAWNED)
        ok = a[4] == cause and a[5] == 0 and a[8:12] == bytes(4) and b == bytes(node)
        nodes.append((what, b, flags, cause))
        report(ok, f"{what}: cause {b[4]}, flags {b[5]} (want {flags}), the life that ended; the original's otherwise")

    print("the argument (the event handler from 0x23B6F0 to its call of on_player_killed)")
    for what, node, flags, cause in nodes:
        a, b = stock.handler(node), patched.handler(node)
        ok = a[0][:4] == b[0][:4] == [HUD, VICTIM, node[1], WEAPON_ICON] and a[0][4] == cause and b[0][4] == cause | flags << 8 \
            and a[1] == b[1] == -20
        report(ok, f"{what}: the fifth argument {b[0][4]:#x} (the original's {a[0][4]:#x})")

    print("the row (on_player_killed from 0x23814F to its Invoke at 0x2381A5)")
    for what, node, flags, cause in nodes:
        fifth = cause | flags << 8
        a, b = stock.row(cause), patched.row(fifth)
        mastery = (DESCRIPTION, 0x0DA7A, "mastery_icon", 3, 0, 1)
        want = [(DESCRIPTION, 0x0DA7A, "penetration_icon", 3, flags & WALL and 1, 1),
                (DESCRIPTION, 0x0DA7A, "ricochet_icon", 3, flags & RICOCHET and 1, 1),
                (DESCRIPTION, 0x0DA7A, "pain_icon", 3, flags & PAIN and 1, 1), mastery]
        ok = a[2] == [mastery] and b[2] == want and a[0] == b[0] and a[1] == b[1] \
            and a[3][:0x104] == b[3][:0x104]
        report(ok, f"{what}: " + ", ".join(f"{name} {value}" for _, _, name, _, value, _ in b[2]))
    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
