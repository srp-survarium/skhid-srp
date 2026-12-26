#!/usr/bin/env python3
"""Patch 644 (mission_goggles): a mission's man who has night vision goggles is seen with them on his head
(docs/notes/night_vision.md).

    python check_mission_goggles_026g.py <original survarium.exe>

Requires Python `unicorn`. The players, their skeletons and the renderer are check_ragdoll_026g.py's; the mission is
check_mission_rule_026g.py's, begun through the options' hook, its rule set through the respawn rule's load site. A man
is drawn by running mt_draw's own places (`player_draw.bones`, `player_draw.held_item`); a model that is asked for is
there when the case says so, and what the renderer is given is written down. What each case checks is printed.
"""
import math
import struct
import sys

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, \
    UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP

import check_mission_rule_026g as rule
import check_ragdoll_026g as men
import patch_026g as base
from check_blackout_026g import STATIC_PAST, STATIC_START, empty_options, srpx

ADD_MODEL, REMOVE_MODEL, UPDATE_MODEL = 0x21CD0, 0x21F40, 0x22280
CLEANUPS = {ADD_MODEL: 16, REMOVE_MODEL: 8, UPDATE_MODEL: 16}
INVOKER, DEACTIVATE = 0x3AAA20, (0x1F9520, 0x1F9525)
LOAD_SITE, LOAD_PAST = 0x317038, 0x48410000     # the respawn rule's deserialize end; its return, in the rig's RET
MODEL_CLASS, OURS_PATH = 15, "props/mission/"
TUBES = "nvg_worn_tubes"
HEAD = 44                                       # the head's matrix among the skeleton's
HEAD_SHOWN = 0xF4E1                             # player::set_head_visibility's last argument
INVENTORY, SLOTS, ENTRY = 0x10C, 0x10C, 0x25C
OURS, OURS_SIZE = 0x37000000, 0x100000
PLAYER, SOLDIER = 0, 1                          # places: every one but the first is a body's (rule.BODIES)
HELMET = 114                                    # a helmet of the data's that has a mount


class Game(men.Game):
    """The ragdoll's match with a mission in it, whose renderer is written down."""

    def __init__(self, data):
        self.asked, self.waiting, self.models, self.drawn, self.said = [], [], {}, [], []
        super().__init__(data)
        self.emu.mem_map(OURS, OURS_SIZE)
        for address in CLEANUPS:
            self.emu.hook_add(UC_HOOK_CODE, self._present, begin=address, end=address)

    def write_file(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        text, length = self.u32(sp + 8), self.u32(sp + 12)
        self.said.append(bytes(emu.mem_read(text, length)).decode().strip())

    def death_sound_query(self, emu, *_):
        request, sp = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ESP)
        path = bytes(emu.mem_read(self.u32(request), 64)).split(b"\0")[0].decode()
        if not path.startswith(OURS_PATH + "nvg_"):
            if path in men.DEATH_TAKES:
                return super().death_sound_query(emu)
            emu.reg_write(UC_X86_REG_EAX, 0)    # what other patches ask for in a mission: it never comes
            emu.reg_write(UC_X86_REG_ESP, sp + 4)
            emu.reg_write(UC_X86_REG_EIP, self.u32(sp))
            return
        assert (self.u32(request + 4), emu.reg_read(UC_X86_REG_ECX)) == (MODEL_CLASS, 1)
        name = path.removeprefix(OURS_PATH)
        self.asked.append(name)
        self.waiting.append((name, bytes(emu.mem_read(self.u32(sp + 4), 0x20))))
        emu.reg_write(UC_X86_REG_EAX, 0)
        emu.reg_write(UC_X86_REG_ESP, sp + 4)
        emu.reg_write(UC_X86_REG_EIP, self.u32(sp))

    def arrive(self, missing=()):
        """The queries' callbacks, by the game's own invoker of them."""
        waiting, self.waiting = self.waiting, []
        results, function = OURS + 0x1000, OURS + 0x1800
        for name, bound in waiting:
            resource = 0
            if name not in missing:
                number = len(self.models)
                resource = OURS + 0x20000 + 0x400 * number
                instance = resource + 0x200
                self.models[instance] = name
                self.u32(resource + 0x108, instance)
            self.u32(results + 0x38, 1 if resource else 0)
            self.u32(results + 0x12C, resource)
            self.emu.mem_write(function, bound)
            self.run(INVOKER, men.RET, {}, struct.pack("<3I", men.RET, function + 8, results), pushed=-4)

    def _present(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        instance = self.u32(emu.reg_read(UC_X86_REG_EAX))
        name = self.models.get(instance)
        if name is not None:
            if address == REMOVE_MODEL:
                self.drawn.append(("out", name, None))
            else:
                self.drawn.append(("in", name, self.floats(self.u32(sp + 12), 16)))
            emu.mem_write(instance + 0x10D, bytes([address != REMOVE_MODEL]))
        emu.reg_write(UC_X86_REG_EIP, self.u32(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + CLEANUPS[address])

    def begin(self):
        """The options' hook reads a mission's tables."""
        options, work = OURS + 0x40000, OURS + 0x30000
        payload = empty_options(srpx(*rule.mission(1, 1)))
        self.emu.mem_write(work, payload)
        self.u32(men.WORLD + 0x14, OURS + 0x70000)     # [edi+14h]+53A4h: the dictionary, none
        frame = men.STACK - 0x800
        for i, value in enumerate((work, work, len(payload))):
            self.u32(frame - 0x2C + 4 * i, value)
        table = self.u32(men.WORLD)                                    # the site goes on with [[edi]+40h]
        self.u32(men.WORLD, OURS + 0x78000)
        self.run(STATIC_START, STATIC_PAST,
                 {UC_X86_REG_EDI: men.WORLD, UC_X86_REG_ESI: options - 0xC, UC_X86_REG_EBP: frame})
        self.u32(men.WORLD, table)

    def told(self, night_vision, down=0):
        """Loads the rule with the squad's night vision and the places whose goggles are down: the end of its bytes."""
        state = rule.EMPTY[:-7] + bytes([night_vision]) + down.to_bytes(3, "little") + bytes(3)    # no bags
        source, reader = OURS + 0x50000, OURS + 0x60000
        self.emu.mem_write(source, state)
        for offset, value in ((0, source), (4, source), (8, len(state) + 16)):
            self.u32(reader + offset, value)
        self.run(LOAD_SITE, LOAD_PAST, {UC_X86_REG_ESI: reader},
                 struct.pack("<7I", 0, 0, 0, 0, LOAD_PAST, 0, 0), pushed=-28)    # ret 8
        assert self.u32(reader + 4) - source == len(state), "the rule's bytes are read whole"

    def add_player(self, *args):
        player = super().add_player(*args)
        self.head_shown(player, True)
        return player

    def head_shown(self, player, shown):
        """What the game has of the man's head: not drawn for the one out of whose eyes the picture is."""
        self.emu.mem_write(player + HEAD_SHOWN, bytes([shown]))

    def wears(self, player, helmet):
        inventory = self.u32(player + INVENTORY)
        item, entry = inventory + 0xA00, inventory + 0xC00
        self.u32(inventory + SLOTS, item if helmet else 0)
        if helmet:
            self.u32(item + ENTRY, entry)
            self.emu.mem_write(entry, struct.pack("<H", helmet))

    def seen(self, player):
        """A frame's draw of the man: what the renderer is given of goggles, and his head's place in the world."""
        self.drawn = []
        bones, _ = self.draw(player)
        x, _, z = self.floats(player + men.TRANSFORM + 48, 3)
        head = bones[HEAD][12:15]
        return self.drawn, (head[0] + x, head[1], head[2] + z)


def ins(drawn):
    return {name: matrix for what, name, matrix in drawn if what == "in"}


def outs(drawn):
    return {name for what, name, _ in drawn if what == "out"}


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)

    game = Game(built)
    player = game.add_player(PLAYER, 0.0, 0.0)
    soldier = game.add_player(SOLDIER, 3.0, 0.0)
    drawn, _ = game.seen(player)
    men.check(not drawn and not game.asked, "with no mission nothing is asked for and nothing drawn")

    game.begin()
    game.told(0)
    drawn, _ = game.seen(player)
    men.check(not drawn and not game.asked, "in a mission without night vision a man has nothing on his head")

    game.told(1)
    drawn, _ = game.seen(player)
    up = [name for name in game.asked if name != TUBES]
    men.check(not drawn and TUBES in game.asked and len(up) == 1,
              "a player of a squad with night vision asks for the goggles and one strap; nothing is seen before them")
    game.arrive()
    drawn, head = game.seen(player)
    shown = ins(drawn)
    men.check(set(shown) == {TUBES, up[0]}, "both are put in the scene when they are there")
    strap, tubes = shown[up[0]], shown[TUBES]
    men.check(math.dist(strap[12:15], head) < 0.01, "the strap's model is at the head's bone")
    men.check(0.02 < math.dist(tubes[12:15], head) < 0.35, "the goggles are at their own place by the head")
    asked = len(game.asked)
    drawn, _ = game.seen(player)
    men.check(set(ins(drawn)) == {TUBES, up[0]} and len(game.asked) == asked, "each model is asked for once")

    drawn, _ = game.seen(soldier)
    men.check(not drawn and len(game.asked) == asked, "a man of the mission's whose are not down shows none")

    game.told(1, down=1 << PLAYER | 1 << SOLDIER)
    game.seen(player)
    game.seen(soldier)
    game.arrive()
    drawn, head = game.seen(player)
    shown = ins(drawn)
    down = [name for name in shown if name != TUBES]
    men.check(len(down) == 1 and down[0] != up[0] and TUBES in shown, "over the eyes another strap holds them")
    # The head bone's x goes up the head; the rig's bones are not turned, so it is the scene's x here.
    men.check(shown[TUBES][12] < tubes[12] - 0.02, "and they are lower on the head than pushed up")
    drawn, _ = game.seen(soldier)
    men.check(TUBES in ins(drawn), "a man of the mission's whose are down shows them")

    game.wears(player, HELMET)
    asking, _ = game.seen(player)
    game.arrive()
    drawn, _ = game.seen(player)
    mounted = [name for name in ins(drawn) if name != TUBES]
    men.check(len(mounted) == 1 and mounted[0] != down[0] and down[0] in outs(asking + drawn),
              "a helmet with a mount holds them by it, and the strap goes from the scene")
    game.wears(player, 0)
    game.seen(player)    # the strap holds them again

    game.head_shown(player, False)
    drawn, _ = game.seen(player)
    men.check(not ins(drawn) and outs(drawn) == {TUBES, down[0]},
              "one whose head is not drawn, as who plays in the first person, has none on it")
    drawn, _ = game.seen(soldier)
    men.check(TUBES in ins(drawn), "the other men keep theirs meanwhile")
    game.head_shown(player, True)
    drawn, _ = game.seen(player)
    men.check(set(ins(drawn)) == {TUBES, down[0]}, "seen from outside they are there again")

    game.drawn = []
    for _ in range(3):
        game.step()
    men.check(not game.drawn, "a man who is not drawn for a few frames keeps them")
    game.step()
    men.check(outs(game.drawn) == {TUBES, down[0]}, "one who is not drawn any more loses them from the scene")

    game.seen(player)
    game.set_alive(player, False, 1000)
    game.u32(player + men.HELD, 0)
    game.drawn = []
    for _ in range(40):
        game.step()
        game.seen(player)
    game.drawn = []
    game.held_item(player)
    men.check(set(ins(game.drawn)) == {TUBES, down[0]}, "a fallen man who holds nothing has them on his head")

    game.drawn = []
    game.run(DEACTIVATE[0], DEACTIVATE[1], {UC_X86_REG_ECX: men.WORLD}, pushed=12)    # push ebx, esi, edi
    men.check(TUBES in outs(game.drawn), "nothing of them stays in a scene that is left")

    lacking = Game(built)
    player = lacking.add_player(PLAYER, 0.0, 0.0)
    lacking.begin()
    lacking.told(1)
    lacking.seen(player)
    lacking.arrive(missing={name for name, _ in lacking.waiting})
    for _ in range(3):
        drawn, _ = lacking.seen(player)
    lines = [line for line in lacking.said if "mission goggles" in line]
    men.check(not drawn and len(lines) == 1, f"without the models he is seen without them, one line said: {lines}")


if __name__ == "__main__":
    main()
