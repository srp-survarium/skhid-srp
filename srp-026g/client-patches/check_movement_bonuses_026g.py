#!/usr/bin/env python3
"""Run patch 228, the armour rolls of movement (rust/patches/src/movement_bonuses.rs,
vostok/movement.rs; ../docs/notes/built-in-bonuses.md), in the default build beside the original exe.

    python check_movement_bonuses_026g.py <original survarium.exe>

Requires Python `unicorn`. A made-up player (its kit's 68 floats and node lists, its two speed
tables +15Ch and +190h) gets an armour piece made from a config (armor::armor's entry, where patch
229 reads its srp modifiers: the trousers' crouch-walk and backpedal speeds) and its modifier nodes as the game
links them (armor::add_modifiers 0x33F3A0: the boots' movement while aiming on 20, a body armour's
slow from bullets on 42); then base_player::movement_speed
(0x2DBB50) runs from its entry to its end's medical.movement site (0x2DBC91) in both exes, for each
gait 0x2F0980 picks (walk, crouch, forward, sideways and back, still, sprint; aimed or not):

- the original gives max(m, v x (1 + S4)), and aimed the lower of that and v x (1 + S4 + S20):
  a bonus on 20 never counts;
- the build gives the six crouch states' v and m times 1 + the kit's srp crouch-walk speed (the
  trousers'), the four backward states' (walk_back, walk_aim_back, crouch_back, crouch_aim_back)
  times 1 + its srp backpedal speed (a crouch back both), still, walking forward and sideways and
  the sprint as the original, and aimed max(m, v x (1 + S4 + S20)) while movement_bonuses.rs's
  AIMED_BONUS is true (off since revision 76: aimed as the original's);
- the getter on list 42 (patch 54's stagger multiplier) takes the armour's node: x0.85;
- without the armour's nodes, with the Artifact-master's srp mark alone, and with a slowing S20,
  the build gives the original's speeds;
- EBX, ESI, EDI, EBP and ESP at the end as the original's.
"""
import re
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_EDI, UC_X86_REG_EIP,
                               UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_XMM0)

import patch_026g as base
from check_artefacts_026g import config_bytes

MOVEMENT_SPEED, END = 0x2DBB50, 0x2DBC91
ADD_MODIFIERS, GETTER = 0x33F3A0, 0x2D5AE0
ARMOUR_MADE = (0x33EAA0, 0x33EAAA)                            # armor::armor's entry and patch 229's span
THREAD_SLOT = 0x870118
ENGINE_TSV = "engine_026g.tsv"
# Whether the build counts a bonus on modifier 20 aimed (movement_bonuses.rs's AIMED_BONUS).
AIMED_BONUS = re.search(r"pub const AIMED_BONUS: bool = (true|false);",
                        open("rust/patches/src/movement_bonuses.rs").read()).group(1) == "true"
DATA, STACK, STUBS = 0x30000000, 0x21000000, 0x31000000
FORBIDDEN, THREAD, GET_PLAYER, STOP = STUBS, STUBS + 0x10, STUBS + 0x20, STUBS + 0x30
PLAYER, PROFILE, ARMOUR, INVENTORY, HOLDER, NODES, CONFIG = (DATA + n * 0x1000 for n in (0, 0x10, 0x20, 0x21, 0x22, 0x23, 0x40))
BLOCK = PROFILE + 0xF4                                        # kit 0's 68 floats; lists at +110h + i x 14h
SP = STACK + 0x8000
MOVEMENT, AIMED, STOPPING = 4, 20, 42
CROUCH, BACKPEDAL, MASTER_MARK = "srp_crouch_speed_modifier", "srp_backpedal_speed_modifier", "srp_artefact_wear_modifier"
SKILLS = {MOVEMENT: -0.1, AIMED: 0.04}                         # the kit's floats: the weight, Battle stance
ARMOUR_NODES = ((AIMED, 0.06), (STOPPING, -0.15))
TROUSERS = {CROUCH: 0.12, BACKPEDAL: 0.1}                       # the trousers' rolls (1384, 1393), patch 229's
BACKPEDALING = {BACKPEDAL: 0.12}                                # the backpedal roll alone (1394)
MASTER = {MASTER_MARK: 1.0}                                     # the Artifact-master's mark (1350)
DESIRED = [0.5 + 0.05 * i for i in range(13)]                  # +15Ch: walk 0-5, crouch 6-11, sprint 12
BACKWARD = (2, 5, 8, 11)                                        # walk_back, walk_aim_back, crouch_back, crouch_aim_back
MINIMAL = [ratio / 4 for ratio in DESIRED]                     # +190h
FORWARD, SIDEWAYS, BACK, BACK_SIDE, STILL = 6, 18, 24, 36, 0
# (what, direction, posture, mode, aimed, the state's index or None (1.0))
GAITS = (
    ("walking forward", FORWARD, 0, 1, False, 0),
    ("walking forward aimed", FORWARD, 0, 1, True, 3),
    ("crouching forward", FORWARD, 1, 1, False, 6),
    ("crouching sideways aimed", SIDEWAYS, 1, 1, True, 10),
    ("walking back", BACK, 0, 1, False, 2),
    ("walking back aside aimed", BACK_SIDE, 0, 1, True, 5),
    ("walking sideways", SIDEWAYS, 0, 1, False, 1),
    ("crouching back", BACK, 1, 1, False, 8),
    ("crouching back aimed", BACK, 1, 1, True, 11),
    ("crouched still", STILL, 1, 1, False, None),
    ("sprinting, the crouch flag set", FORWARD, 1, 3, False, 12),
)
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)


def bits(value):
    return struct.unpack("<I", struct.pack("<f", value))[0]


def f32(value):
    return struct.unpack("<f", struct.pack("<f", value))[0]


class Run:
    def __init__(self, data, nodes, skills, srp=None):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((DATA, 0x100000), (STACK, 0x10000), (STUBS, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        emu.mem_write(GET_PLAYER, b"\xb8" + struct.pack("<I", PLAYER) + b"\xc3")
        self.forbidden = []
        for line in open(ENGINE_TSV, encoding="utf-8"):
            cells = line.rstrip("\n").split("\t")
            if len(cells) > 4 and cells[4] == "import":
                self.word(int(cells[1], 16), FORBIDDEN)
        self.word(THREAD_SLOT, THREAD)
        emu.hook_add(UC_HOOK_CODE, self.stub, begin=FORBIDDEN, end=FORBIDDEN)
        self.word(PLAYER + 0x6B8, PROFILE)                     # kit 0 (+115h 0)
        emu.mem_write(PLAYER + 0x15C, struct.pack("<13f", *DESIRED))
        emu.mem_write(PLAYER + 0x190, struct.pack("<13f", *MINIMAL))
        for index in range(68):
            emu.mem_write(BLOCK + 0x120 + index * 0x14, b"\1")  # every list sorted (empty)
        for index, value in skills.items():
            self.word(BLOCK + 4 * index, bits(value))
        # The armour piece: its holder's vtable +0Ch the player, its nodes {prev, next, index, value}.
        self.word(ARMOUR + 0x250, INVENTORY)
        self.word(INVENTORY + 0x174, HOLDER)
        self.word(HOLDER, HOLDER + 0x10)
        self.word(HOLDER + 0x10 + 0xC, GET_PLAYER)
        for i, (index, value) in enumerate(nodes):
            emu.mem_write(NODES + 0x10 * i, struct.pack("<IIIf", 0, 0, index, value))
        self.word(ARMOUR + 0x838, NODES)
        self.word(ARMOUR + 0x83C, len(nodes))
        self.made(ARMOUR, srp or {})
        self.call(ADD_MODIFIERS, (), {UC_X86_REG_EDI: ARMOUR})

    def made(self, item, parameters, config=CONFIG):
        """armor::armor's entry for `item` from a config of `parameters`, to the end of patch 229's
        span (the original runs its two instructions)."""
        self.emu.mem_write(config, config_bytes({"parameters": parameters}, config))
        self.call(ARMOUR_MADE[0], (item, config), {}, ARMOUR_MADE[1])

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def stub(self, emu, address, size, _):
        self.forbidden.append(hex(struct.unpack("<I", bytes(emu.mem_read(emu.reg_read(UC_X86_REG_ESP), 4)))[0]))
        emu.emu_stop()

    def call(self, at, args, regs, until=STOP):
        emu = self.emu
        emu.mem_write(SP, struct.pack(f"<{1 + len(args)}I", STOP, *args))
        emu.reg_write(UC_X86_REG_ESP, SP)
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.emu_start(at, until, count=500_000)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        assert emu.reg_read(UC_X86_REG_EIP) == until, hex(emu.reg_read(UC_X86_REG_EIP))
        return struct.unpack("<f", (emu.reg_read(UC_X86_REG_XMM0) & 0xFFFFFFFF).to_bytes(4, "little"))[0]

    def getter(self, index):
        return self.call(GETTER, (bits(1.0), bits(1.0)), {UC_X86_REG_EAX: BLOCK, UC_X86_REG_ESI: index})

    def speed(self, direction, posture, mode, aimed):
        speed = self.call(MOVEMENT_SPEED, (PLAYER, posture, mode, int(aimed)), {UC_X86_REG_EAX: direction}, END)
        return speed, [self.emu.reg_read(reg) for reg in KEPT]


def expected(state, aimed, sums, patched):
    """The speed by the two rules: the original's and the build's."""
    if state is None:
        v = m = 1.0
    else:
        v, m = f32(DESIRED[state]), f32(MINIMAL[state])
    if patched and state is not None and 6 <= state <= 11:
        factor = 1.0 + sums.get(CROUCH, 0.0)                    # the kit's srp crouch-walk speed
        v, m = v * factor, m * factor
    if patched and state in BACKWARD:
        factor = 1.0 + sums.get(BACKPEDAL, 0.0)                 # the kit's srp backpedal speed
        v, m = v * factor, m * factor
    walked = v * max(0.0, 1.0 + sums.get(MOVEMENT, 0.0))
    if aimed:
        both = v * max(0.0, 1.0 + sums.get(MOVEMENT, 0.0) + sums.get(AIMED, 0.0))
        walked = both if patched and AIMED_BONUS else min(walked, both)
    return max(m, walked)


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    failed = 0

    def case(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    def near(a, b):
        return abs(a - b) <= 1e-5 * max(1.0, abs(b))

    for site in (0x2DBB93, 0x2DBC42):
        case(f"{site:#x} is hooked in the build", built[site - 0x11000 + 0x400] == 0xE9 != original[site - 0x11000 + 0x400])
    # Load a relocated 0.26 movement_speed config through the linked cook.
    # Unique cells make a swapped diagonal, row or gait visible in the final
    # speed returned by the real base_player::movement_speed.
    motion = Run(bytes(built), (), {})
    profile = {name: {"default": [2.0] * 9,
                      "desired": [float(10 * i + cell + 2) for cell in range(9)],
                      "minimal": [0.1] * 9}
               for i, name in enumerate(("walk", "walk_aimed", "crouch", "crouch_aimed", "sprint"))}

    def load_profile(tree):
        motion.emu.mem_write(CONFIG, config_bytes(tree, CONFIG))
        motion.call(0x2F0B00, (DATA + 0x9000,), {UC_X86_REG_EAX: CONFIG}, 0x2F0B05)

    load_profile({"controller_069": profile})
    for gait, posture, aimed in ((0, 0, False), (1, 0, True), (2, 1, False), (3, 1, True)):
        for direction, cell in enumerate((1, 2, 5, 8, 7, 6, 3, 0), 1):
            speed, _ = motion.speed(direction * 6, posture, 2, aimed)
            case(f"0.69 gait {gait} direction {direction}", near(speed, (10 * gait + cell + 2) / 2), speed)
    for clip, cell in ((0, 1), (2, 2), (4, 0)):
        speed, _ = motion.speed(clip, 0, 3, False)
        case(f"0.69 sprint direction {clip}", near(speed, (42 + cell) / 2), speed)
    load_profile({"other": 1})
    speed, _ = motion.speed(12, 0, 2, False)
    case("reloading a stock profile restores the native forward diagonal", near(speed, DESIRED[0]), speed)
    kits = (
        ("the trousers' +12 % and +10 % and the boots' +6 %", ARMOUR_NODES, SKILLS, TROUSERS),
        ("the trousers' backpedal +12 % alone", (), SKILLS, BACKPEDALING),
        ("those and the Artifact-master's mark", ARMOUR_NODES, SKILLS, TROUSERS | MASTER),
        ("the Artifact-master's mark alone", (), SKILLS, MASTER),
        ("no armour roll", (), SKILLS, {}),
        ("a slowing modifier 20", (), {MOVEMENT: -0.1, AIMED: -0.2}, {}),
    )
    for kit, nodes, skills, srp in kits:
        sums = dict(skills) | srp
        for index, value in nodes:
            sums[index] = sums.get(index, 0.0) + value
        stock, build = Run(original, nodes, skills, srp), Run(bytes(built), nodes, skills, srp)
        if (STOPPING, -0.15) in nodes:
            case(f"{kit}: list 42 takes the body armour's node (x0.85)",
                 near(stock.getter(STOPPING), 0.85) and near(build.getter(STOPPING), 0.85))
        for what, direction, posture, mode, aimed, state in GAITS:
            was, was_kept = stock.speed(direction, posture, mode, aimed)
            now, now_kept = build.speed(direction, posture, mode, aimed)
            want_was, want_now = expected(state, aimed, sums, False), expected(state, aimed, sums, True)
            case(f"{kit}, {what}: the original {was:.5f} (its rule {want_was:.5f})", near(was, want_was))
            case(f"{kit}, {what}: the build {now:.5f} (want {want_now:.5f})", near(now, want_now))
            case(f"{kit}, {what}: the registers as the original's", was_kept == now_kept,
                 f"{[hex(r) for r in was_kept]} / {[hex(r) for r in now_kept]}")
    if failed:
        raise SystemExit(f"patch 228: {failed} failed")
    print("patch 228: the crouch states' speeds times 1 + the trousers' srp crouch-walk speed, the backward states' times "
          "1 + their srp backpedal speed (patch 229), movement while aiming " + ("counted" if AIMED_BONUS else "as the original's") + "; walking forward and sideways, standing "
          "still and the sprint as the original; registers the original's")


if __name__ == "__main__":
    main()
