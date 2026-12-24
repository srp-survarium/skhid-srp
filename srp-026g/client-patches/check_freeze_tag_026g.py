#!/usr/bin/env python3
"""Unicorn: installed Freeze Tag hooks, native lifecycle, wall rays and world state.
Run through tools/check freeze-native, with the original 0.26g executable.
"""
import struct
import sys
from unicorn import UC_HOOK_CODE, UcError
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EIP,
                                UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_EBP)
import patch_026g as base
import check_free_for_all_026g as ffa
import check_blackout_026g as blackout
import check_hide_ui_026g as hide
import check_kit_change_026g as kits
from check_ragdoll_026g import DEATH_QUERIES, METRO_SOUND_QUERIES

FREEZE = blackout.empty_options(blackout.srpx((6, b"\x01")))
PLAIN = blackout.empty_options(b"")
LENGTH = 201
# The state's bytes (srp_validate::world::freeze): version, phase, scores, the ended round, a time,
# the round starts, the kit switches, then each place's record, then each team's down-to-one step (version 4).
PHASE, TIME, STARTS, RECORDS = 1, 5, 9, 51
STATS = ffa.DATA + 0x60000
CAMERA_INPUT = ffa.DATA + 0x96000
CAMERA_STACK = 0x36000000
# The frozen glow's particle query (a frame's draw asks it): the game's query_resources stubbed and
# recorded; one test answers it and checks what the scene renderer is given (its play, move and
# remove stubbed: pops 28, 20, 12).
QUERY = 0xE5B60
PLAY_PARTICLE, MOVE_PARTICLE, REMOVE_PARTICLE = 0x22660, 0x22B30, 0x229D0
GLOW = 0x38000000            # the test's renderer (its scene renderer at +200064h) and particle systems
WEAPON_VTABLE = 0xA04174   # the client weapon's (fields_026g.tsv survarium::image weapon_vtable)
# A world player of its own size (the harness's players are 1000h), for player::insert and
# player::remove themselves: their fields run to +0F540h, the player effect.
WHOLE = 0x37000000
INSERT, REMOVE, BASE_INSERT, BASE_REMOVE, CLIENT_REMOVE = 0x1F2720, 0x1F2870, 0x2DA850, 0x2DA790, 0x1F3670
# What the game's spawn asks of a place whose kit switches, played for it.
SWITCH = CAMERA_STACK + 0x50000
INITIALIZE, PUT_IN, SHOW_KIT, KIT_EVENT, DAMAGE_MODEL = (SWITCH + 0x10 * i for i in range(5))
PLAYER_TABLE, RULE_TABLE, STATS_TABLE, MODEL_TABLE = (SWITCH + 0x100 * i for i in range(1, 5))
NEVER = 0xFFFFFFFF
NULL_EFFECT = 0x2DE36D   # game_effect_player::stop's read of the effect it did not find
# The hud told no place revealed (freeze_tag::on_hud, every frame of a Freeze Tag match).
REVEALED_NONE = ("root.freeze_tag_revealed", (0,))
# Nobody's reveal counting down (freeze_tag::on_hud's root.freeze_tag_reveal: each side's whose and ms left).
REVEAL_NONE = ("root.freeze_tag_reveal", (0, 0, 0, 0))
# update_minimap_players' spotted test of an enemy (site minimap.enemy_spotted): the game's own compare's
# jump, and the listing (the site's shown exit)
MINIMAP_TEST, MINIMAP_ON, MINIMAP_SHOWN = 0x239505, 0x23950B, 0x23951B


class Run(ffa.Run):
    def __init__(self, data):
        super().__init__(data)
        # The shared after_move hook also steps ragdolls. Match that native
        # harness's 1 MiB stack, rather than the small rule-call fixture's.
        self.emu.mem_map(CAMERA_STACK, 0x100000)
        self.blocked = False
        self.thaws = []
        self.camera_calls = []
        self.emu.hook_add(UC_HOOK_CODE, self.ray, begin=0x75E20, end=0x75E20)
        self.emu.hook_add(UC_HOOK_CODE, self.reset_health, begin=0x2E5290, end=0x2E5290)
        self.emu.hook_add(UC_HOOK_CODE, self.camera_director, begin=0x243510, end=0x243510)
        self.queries = []
        self.emu.hook_add(UC_HOOK_CODE, self.on_query, begin=QUERY, end=QUERY)
        self.particles = []
        for at in (PLAY_PARTICLE, MOVE_PARTICLE, REMOVE_PARTICLE):
            self.emu.hook_add(UC_HOOK_CODE, self.on_particle, begin=at, end=at)
        self.emu.mem_map(WHOLE, 0x20000)
        self.pairs = None
        for at in (BASE_INSERT, BASE_REMOVE, CLIENT_REMOVE):
            self.emu.hook_add(UC_HOOK_CODE, self.base_pair, begin=at, end=at)

    def two_kits(self, place):
        """`place` has a second kit, and the game's own spawn can put its player in. `switched`: what
        its players go through, ("out", player) and ("in", player, time, feet, yaw)."""
        first, second = ffa.player(place), ffa.player(20 + place)
        team = self.read(self.read(first + 0x6B8) + 0x45EC)
        self.make_player(20 + place, team, place, (0.0, 0.0, 0.0))
        entry = ffa.CORE + 0x18464 + 48 * place
        for at, value in ((entry + 4, second), (ffa.RULE, RULE_TABLE), (RULE_TABLE + 0x60, SHOW_KIT),
                          (STATS, STATS_TABLE), (STATS_TABLE + 0x2C, KIT_EVENT), (MODEL_TABLE + 8, DAMAGE_MODEL),
                          (PLAYER_TABLE + 0x1C, INITIALIZE), (PLAYER_TABLE + 0x20, PUT_IN), (second + 0xD0, 1),
                          (second + 0x120, ffa.CORE), (second + 0x350, ffa.DATA + 0x1000),
                          (second + 0x2E0, ffa.DATA + 0xD000)):
            self.word(at, value)
        self.emu.mem_write(second + 0x115, b"\x01")
        for player in (first, second):
            for at, value in ((0, PLAYER_TABLE), (0x108, MODEL_TABLE), (0x10C, player + 0x800)):
                self.word(player + at, value)
        # What the second kit's last life left, which a game that has loaded a world does not know.
        self.emu.mem_write(self.read(second + 0x2E0) + 0x32C, struct.pack("<2I", 0x7FFFFFFF, 3))
        if not hasattr(self, "switched"):
            for at in (INITIALIZE, PUT_IN, SHOW_KIT, KIT_EVENT, DAMAGE_MODEL, REMOVE):
                self.emu.hook_add(UC_HOOK_CODE, self.on_switch, begin=at, end=at)
        self.switched = []

    def on_switch(self, emu, address, *_):
        this, sp = emu.reg_read(UC_X86_REG_ECX), emu.reg_read(UC_X86_REG_ESP)
        if address == DAMAGE_MODEL:                      # [player+108h]'s, the player's model where it is kept
            emu.reg_write(UC_X86_REG_EAX, this - 0x108 + 0x2E0)
            return self.leave(emu, 0)
        if address == INITIALIZE:                        # (time, feet, yaw, pitch)
            time, feet = self.read(sp + 4), self.read(sp + 8)
            yaw, = struct.unpack("<f", emu.mem_read(sp + 12, 4))
            self.switched.append(("in", this, time, struct.unpack("<3f", emu.mem_read(feet, 12)), yaw))
            emu.mem_write(this + 0x33C, b"\x01")
        elif address in (PUT_IN, REMOVE):
            assert self.read(sp + 4) & 0xFF == 1
            emu.mem_write(this + 0x33F, bytes([address == PUT_IN]))
            if address == REMOVE:
                self.switched.append(("out", this))
        return self.leave(emu, 16 if address in (INITIALIZE, KIT_EVENT) else 4)

    def base_pair(self, emu, address, *_):
        """Only inside whole_player's calls: base_player::insert/remove keep +33Fh and nothing
        else; the client player's model removal (0x1F3670) is counted, not run."""
        if self.pairs is None:
            return
        this = emu.reg_read(UC_X86_REG_ECX) if address != CLIENT_REMOVE else WHOLE
        if address == BASE_INSERT:
            self.emu.mem_write(this + 0x33F, b"\x01")
        elif address == BASE_REMOVE:
            self.emu.mem_write(this + 0x33F, b"\x00")
        self.pairs.append(address)
        self.leave(emu, 4)

    def whole_player(self, call, link):
        """The game's own player::insert or player::remove (thiscall, ret 4) on WHOLE with
        `link`: the address it stopped at (its return, or a read it faulted on) and the base
        halves and model removal it called."""
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack("<2I", ffa.RETURN, link))
        self.pairs = []
        try:
            self.run(call, (ffa.RETURN,), sp, {**hide.GAME, UC_X86_REG_ECX: WHOLE})
            stopped = self.stopped
        except UcError:
            stopped = self.emu.reg_read(UC_X86_REG_EIP)
        calls, self.pairs = self.pairs, None
        return stopped, calls

    def on_query(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        requests, count = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ECX)
        paths = [(self.text(self.read(requests + 8 * i)).decode(), self.read(requests + 8 * i + 4)) for i in range(count)]
        self.queries.append((paths, bytes(emu.mem_read(self.read(sp + 4), 0x20)), self.read(sp + 12)))
        self.leave(emu, 0)

    def on_particle(self, emu, address, *_):
        """The scene renderer's play (its particle, the matrix's translation and the two attachment
        slots' values: the animated object and the skeleton model instance), move and remove."""
        sp = emu.reg_read(UC_X86_REG_ESP)
        arg = lambda n: self.read(sp + 4 * n)
        if address == PLAY_PARTICLE:
            at = struct.unpack("<3f", emu.mem_read(arg(4) + 48, 12))
            self.particles.append(("play", arg(3), at, self.read(arg(6)), self.read(arg(7))))
            self.leave(emu, 28)
        elif address == MOVE_PARTICLE:
            self.particles.append(("move", self.read(arg(3))))
            self.leave(emu, 20)
        else:
            self.particles.append(("remove", self.read(arg(3))))
            self.leave(emu, 12)

    def camera_director(self, emu, *_):
        # Execute both real game_world camera switches; only their external
        # director is replaced. Its chosen interface is the native input+4.
        self.camera_calls.append(emu.reg_read(UC_X86_REG_EDI))
        self.leave(emu, 0)

    def camera(self):
        self.word(ffa.UI_WORLD + 0x4D58, CAMERA_INPUT)
        self.word(ffa.CLIENT + 4, ffa.player(0))
        # Other after_move subscribers have no presentation roster here.
        self.emu.mem_write(ffa.STALE_OPTIONS + 0x577B5, b"\0")
        sp = CAMERA_STACK + 0xFF000
        self.emu.mem_write(sp, bytes(0x40))
        self.run(0x1F7C3C, (0x1F7C41,), sp, {**hide.GAME, UC_X86_REG_EBX: ffa.UI_WORLD})
        return self.read(CAMERA_INPUT + 0x358)

    def ray(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        assert self.read(sp + 20) == 0x24 and self.read(sp + 24) == 2
        self.emu.mem_write(self.read(sp + 4), bytes(40))
        self.word(self.read(sp + 4) + 28, 123 if self.blocked else 0)
        self.leave(emu, 32)

    def reset_health(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        self.thaws.append((emu.reg_read(UC_X86_REG_EDI), self.read(sp + 4)))
        self.leave(emu, 4)

    def start(self, payload=FREEZE, teams=(0, 0, 1)):
        assert self.static_info(payload)[0]
        self.rule([])
        self.word(ffa.RULE + 0x134, ffa.CORE)
        self.word(ffa.CORE + 0x1845C, ffa.CORE + 0x18464 + len(teams) * 48)
        self.word(ffa.CORE + 0x18FD8, (1 << len(teams)) - 1)
        self.word(ffa.CORE + 0x18FE4, 3)
        self.word(ffa.CORE + 0x18FA8, STATS)
        for i, team in enumerate(teams):
            p = ffa.player(i)
            self.make_player(i, team, i, (float(i), 0.0, 0.0))
            self.word(p + 0x120, ffa.CORE)
            # his place's own reference, which every player of a match has: core_active_player (0x2D0B08) adds one,
            # its caller takes it back, and at none left the game destroys him (0xE0210)
            self.word(p + 0xD0, 1)
            self.word(p + 0x350, ffa.DATA + 0x1000)
            self.word(p + 0x2E0, ffa.DATA + 0xC000 + 0x100 * i)
            self.emu.mem_write(p + 0x33C, b"\x01\x00\x00\x01")
        self.thaws.clear()

    def spawned(self, place):
        # The end of the native spawn, after it installed a fresh, living kit.
        self.emu.mem_write(ffa.player(place) + 0x33C, b"\x01\x00\x00\x01")
        self.run(0x316EAB, (0x316EB0,), CAMERA_STACK + 0xFE000,
                 {**hide.GAME, UC_X86_REG_ESI: ffa.player(place), UC_X86_REG_EBX: place})
        assert self.stopped == 0x316EB0

    def out_of_world(self, place):
        """The place in the match, its player out of the world: it entered (or came back) and
        has not spawned yet."""
        self.emu.mem_write(ffa.player(place) + 0x33F, b"\x00")

    def camera_state(self):
        """The client time rule's camera test (time_rule.camera_state, 0x267AE6): the state the
        camera is set for, 2 the countdown's (the warmup camera, patch 31's kits), 3 play's."""
        rule = CAMERA_STACK + 0x10000
        self.emu.mem_write(rule, bytes(0x200))
        self.word(rule + 0x128, ffa.CORE)
        self.word(rule + 0x148, 3)
        regs, _ = self.run(0x267AE6, (0x267AEC,), CAMERA_STACK + 0xF0000, {**hide.GAME, UC_X86_REG_EDI: rule})
        assert self.stopped == 0x267AEC
        return regs[UC_X86_REG_EDI]

    def times(self):
        return [self.read(ffa.RULE + 0x138 + 4 * i) for i in range(3)]

    def tags(self):
        state = self.state()
        return [state[RECORDS + 7 * i] for i in range(3)]

    def restart(self, decided):
        """Through the restart of the round decided at `decided`: its 3 s, the fade (everyone due
        at its end, the native spawn clearing their pending deaths), the countdown; the step after
        it is the next round's first."""
        self.restart_begins(decided)
        self.tick(decided + 9000, 5000)
        assert self.state()[PHASE] == 0

    def restart_begins(self, decided):
        """The 3 s and the fade, up to the spawns that begin the countdown."""
        self.tick(decided + 3000, 3000)
        assert self.state()[PHASE] == 2
        self.tick(decided + 4000, 1000)
        assert self.state()[PHASE] == 3 and self.times() == [decided + 4000] * 3
        for i in range(3):
            self.spawned(i)
            assert self.read(ffa.player(i) + 0x33D, 1)[0] == 0

    def lethal(self, place):
        self.emu.mem_write(ffa.player(place) + 0x33D, b"\x01")
        # The native death event already queued an ordinary respawn.
        self.word(ffa.RULE + 0x138 + 4 * place, 8000)

    def tick(self, time, elapsed=50):
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack("<4I", ffa.RETURN, elapsed, time, 0))
        self.run(0x316826, (0x31682B,), sp - 0x38, {**hide.GAME, UC_X86_REG_ECX: ffa.RULE, UC_X86_REG_EBP: sp - 4})
        assert self.stopped == 0x31682B

    def player_tick(self, place, time):
        sp = hide.STACK + 0x8000
        self.emu.mem_write(sp, struct.pack("<2I", ffa.RETURN, time))
        self.run(0x2DAA60, (0x2DAA65, ffa.RETURN), sp,
                 {**hide.GAME, UC_X86_REG_ECX: ffa.player(place)})
        return self.stopped == ffa.RETURN

    def input(self, place, time=0):
        # set_input's entry (patch 78's carry.input): held is its own ret 8
        # back to the caller; otherwise the chain goes on to patch 78 and
        # the game's bytes, past the site.
        sp = hide.STACK + 0x8000
        packet = sp + 0x100
        self.emu.mem_write(packet, bytes(8))
        self.emu.mem_write(sp, struct.pack("<3I", ffa.RETURN, time, packet))
        _, after = self.run(0x2D86E0, (0x2D86E6, ffa.RETURN), sp,
                            {**hide.GAME, UC_X86_REG_ECX: ffa.player(place)})
        held = self.stopped == ffa.RETURN
        assert not held or after == sp + 12, "ret 8 gives back both arguments"
        return held

    def minimap_lists(self, place):
        """update_minimap_players' spotted test of `place`, an enemy not spotted: whether the game lists
        his dot on the maps."""
        self.word(ffa.player(place) + 0x348, 0)
        self.run(MINIMAP_TEST, (MINIMAP_ON, MINIMAP_SHOWN), hide.STACK + 0x8000,
                 {**hide.GAME, UC_X86_REG_EAX: ffa.player(place), UC_X86_REG_ESI: 0})
        assert self.stopped in (MINIMAP_ON, MINIMAP_SHOWN), self.stopped
        return self.stopped == MINIMAP_SHOWN

    def state(self):
        return self.serialize()[-LENGTH:]

    def freeze_hud(self, viewed, now):
        """The hud's calls at the world's time `now` (the rule's times are of it), the match
        in play (its time rule's start 0)."""
        start = self.read(ffa.TIME_RULE + 0x12C)
        self.word(ffa.TIME_RULE + 0x12C, 0)
        self.movies(ffa.HUD, 1, 1)
        self.hud_state(viewed, [0, 0, 0], 0, 300, 920_000 - now)
        back, invoked = self.icons_fed(others=True)
        self.word(ffa.TIME_RULE + 0x12C, start)
        assert back
        return [(name, values) for movie, name, values in invoked
                if movie == hide.HUD_MOVIE and name.startswith("root.freeze_tag_")]


def thaw_after_rollback(r):
    # The same frozen pose, first kept since the hit, then restored from a
    # later snapshot. Native deserialize_state rebases every active time.
    tree = CAMERA_STACK + 0x30000
    nodes = [tree + 0x100, tree + 0x200]
    states = [tree + 0x300, tree + 0x400]
    def thaw(anchor):
        r.start()
        r.lethal(0)
        r.tick(50)
        r.word(ffa.player(0) + 0xE850, tree)
        r.word(tree + 4, nodes[0])
        r.word(tree + 0x2C, anchor)
        for i, (node, state) in enumerate(zip(nodes, states)):
            r.word(node + 0x34, nodes[1] if i == 0 else 0)
            r.word(node + 0x24, state)
            # One active event channel per node, holding its start time.
            r.word(state + 0x80, anchor - 30 - i)
            r.word(state + 0x84, 1)
        for time in range(100, 4050, 50):
            r.tick(time)
        assert r.thaws[-1][1] == 4000
        clocks = [r.read(tree + 0x2C)] + [r.read(state + 0x80) for state in states]
        r.word(ffa.player(0) + 0xE850, 0)
        return clocks

    kept, restored = thaw(50), thaw(3950)
    assert kept == restored == [4000, 3970, 3969], (kept, restored)
    print("ok a frozen animation and its active event times resume identically after rollback")


def a_kit_switches_in_a_rounds_countdown(data):
    """The countdown between rounds, Freeze Tag's and Artifact Hunt's (round_countdown::respawn_tick):
    a chosen kit is put on where the man stands, with what is left of his protection."""
    for left in (None, 2500):
        r = Run(data)
        r.start()
        r.lethal(0)
        r.lethal(1)
        r.tick(50)                                       # the round is decided
        r.restart_begins(50)
        r.emu.mem_write(ffa.RULE + 0x138, struct.pack("<3I", *[NEVER] * 3))      # as those spawns leave them
        now, place = 4100, 2
        r.two_kits(place)
        first, second, entry = ffa.player(place), ffa.player(20 + place), ffa.CORE + 0x18464 + 48 * place
        r.emu.mem_write(first + 0x490, struct.pack("<f", 0.5))
        r.word(r.read(first + 0x2E0) + 0x32C, now + left if left else NEVER)
        r.tick(now)
        assert not r.switched, "no other kit chosen"
        r.emu.mem_write(entry + 0xD, b"\x01")
        r.tick(now + 50)
        feet = struct.unpack("<3f", r.emu.mem_read(first + 0x43C, 12))
        assert r.switched == [("out", first), ("in", second, now + 50, feet, 0.5)], r.switched
        protected = struct.unpack("<2I", r.emu.mem_read(r.read(second + 0x2E0) + 0x32C, 8))
        assert protected == (now + left if left else NEVER, 0), (left, protected)
        assert bytes(r.emu.mem_read(entry + 0xC, 2)) == b"\x01\x01" and r.times() == [NEVER] * 3
        r.tick(now + 100)
        assert len(r.switched) == 2, "once"
    print("ok a kit chosen in a round's countdown is put on where the man stands: out, then the game's own spawn at "
          "his feet and yaw, with what is left of his protection, or none")


def thaw_falls(r):
    # Nobody thawing (here a wall between them): the progress falls at the rate it rose, in the
    # world's state, and the frozen player's bar shows it; back beside him it rises from there.
    progress = lambda: struct.unpack_from("<H", r.state(), RECORDS + 1)[0]
    r.start()
    r.lethal(0)
    for time in range(50, 1050, 50):
        r.tick(time)
    assert progress() == 1000
    r.blocked = True
    for time in range(1050, 1550, 50):
        r.tick(time)
    assert r.state()[RECORDS] == 3 and progress() == 500
    assert r.freeze_hud(0, 1500)[1] == ("root.freeze_tag_update", (1, 500, 0, 0, 4000, 118500, 0))
    # The rescuer out of reach sees no bar.
    assert r.freeze_hud(1, 1500)[1] == ("root.freeze_tag_update", (0, 0, 0, 0, 4000, 0, 0))
    saved = r.serialize()
    r.blocked = False
    for time in range(1550, 2050, 50):
        r.tick(time)
    assert progress() == 1000
    # A rollback to the fall goes on from the same value.
    assert r.deserialize(saved) == len(saved)
    r.lethal(0)
    r.tick(1550)
    assert progress() == 550
    r.blocked = True
    for time in range(1600, 2800, 50):
        r.tick(time)
    assert r.state()[RECORDS:RECORDS + 3] == b"\x03\x00\x00" and not r.thaws
    r.blocked = False
    print("ok thaw progress falls at its rise's rate with nobody thawing, to 0, and rises again from there")


def main():
    original = open(sys.argv[1], "rb").read()
    patched, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                            open(base.late_join_bin(), "rb").read())
    r = Run(bytes(patched))
    thaw_after_rollback(r)
    thaw_falls(r)
    a_kit_switches_in_a_rounds_countdown(bytes(patched))
    r.start(PLAIN)
    plain = r.serialize()
    r.lethal(0)
    assert not r.player_tick(0, 50) and not r.input(0)
    print("ok ordinary matches keep native death and input handling")

    r.start()
    assert len(r.serialize()) == len(plain) + LENGTH
    r.lethal(0)
    assert r.player_tick(0, 1000) and r.input(0)
    assert r.read(ffa.player(0) + 0x324) == 1000
    assert bytes(r.emu.mem_read(ffa.player(0) + 0x33C, 2)) == b"\x01\x01"
    for time in range(50, 4000, 50):
        r.tick(time)
    before = r.serialize()
    state = before[-LENGTH:]
    assert state[:2] == b"\x04\x00"
    assert state[RECORDS] == 3 and struct.unpack_from("<H", state, RECORDS + 1)[0] == 3950
    assert r.freeze_hud(0, 3950) == [("root.freeze_tag_score", (0, 0, 5)),
                                     ("root.freeze_tag_update", (1, 3950, 0, 0, 4000, 116050, 0)),
                                     ("root.freeze_tag_rows", (1,)), REVEALED_NONE, REVEAL_NONE]
    assert r.freeze_hud(1, 3950) == [("root.freeze_tag_score", (0, 0, 5)),
                                     ("root.freeze_tag_update", (0, 3950, 0, 0, 4000, 0, 0)),
                                     ("root.freeze_tag_rows", (1,)), REVEALED_NONE, REVEAL_NONE]
    # The time limit at even round wins: a draw.
    assert r.freeze_hud(1, 900_000) == [("root.freeze_tag_score", (0, 0, 5)),
                                        ("root.freeze_tag_update", (0, 3950, 3, 0, 4000, 0, 0)),
                                        ("root.freeze_tag_rows", (1,)), REVEALED_NONE, REVEAL_NONE]
    assert r.read(ffa.RULE + 0x138) == 0xFFFFFFFF
    # Only a frozen body's respawn is void: another place's native
    # schedule (a late arrival's first spawn) is left to run.
    r.word(ffa.RULE + 0x138 + 4, 5000)
    r.tick(4000)
    assert r.read(ffa.RULE + 0x138 + 4) == 5000
    assert len(r.thaws) == 1 and r.thaws[0][1] == 4000
    assert r.state()[RECORDS:RECORDS + 3] == b"\x01\x00\x00"
    assert not r.player_tick(0, 4050) and not r.input(0)
    print("ok frozen body stays alive and immobile; native respawn void; thaw at four seconds")

    # Real respawn serialization/deserialization restores rule progress.
    assert r.deserialize(before) == len(before)
    r.lethal(0)  # The enclosing native world's player load restores this.
    r.blocked = True
    r.tick(4000)
    assert r.state()[RECORDS:RECORDS + 3] == b"\x03" + struct.pack("<H", 3900)
    r.blocked = False
    r.tick(4050)
    assert struct.unpack_from("<H", r.state(), RECORDS + 1)[0] == 3950
    print("ok rollback restores thaw progress and a wall lets it fall")

    # A round ends as Artifact Hunt's (artefact_hunt_rule::Restart): 3 s, the 1 s fade, the 5 s
    # countdown.
    r.lethal(1)
    r.tick(4100)
    state = r.state()
    assert state[1:5] == b"\x01\x00\x01\x02"  # Decided, 0:1, the second team's round.
    assert struct.unpack_from("<I", state, TIME)[0] == 7100
    # The statistics' leader is the team with more round wins (the second), as every mode's rule
    # keeps it.
    assert bytes(r.emu.mem_read(STATS + 0x31E4, 1)) == b"\x01"
    assert struct.unpack("<2H", r.emu.mem_read(STATS + 0x31D4, 4)) == (0, 1)
    assert r.freeze_hud(1, 4100) == [("root.freeze_tag_score", (0, 1, 5)),
                                     ("root.freeze_tag_update", (1, 0, 5, 3000, 4000, 119950, 3000)),
                                     ("root.freeze_tag_rows", (3,)), REVEALED_NONE, REVEAL_NONE]
    assert r.freeze_hud(2, 4100) == [("root.freeze_tag_score", (1, 0, 5)),
                                     ("root.freeze_tag_update", (0, 0, 4, 3000, 4000, 0, 3000)),
                                     ("root.freeze_tag_rows", (3,)), REVEALED_NONE, REVEAL_NONE]
    # The time limit ends the match (here in the round's 3 s): the team with more round wins won it
    # (the owner, 2026-11-26: "when the timer ends, the team with the most points wins").
    assert r.freeze_hud(1, 900_000) == [("root.freeze_tag_score", (0, 1, 5)),
                                        ("root.freeze_tag_update", (1, 0, 2, 0, 4000, 119950, 0)),
                                        ("root.freeze_tag_rows", (3,)), REVEALED_NONE, REVEAL_NONE]
    assert r.freeze_hud(2, 900_000) == [("root.freeze_tag_score", (1, 0, 5)),
                                        ("root.freeze_tag_update", (0, 0, 1, 0, 4000, 0, 0)),
                                        ("root.freeze_tag_rows", (3,)), REVEALED_NONE, REVEAL_NONE]
    # The score bars' native source is the hud state's +90h/+92h, which no Freeze Tag rule fills
    # and nothing clears at a new match: the last match's 7:3 is written over with the rule's.
    r.emu.mem_write(ffa.HUD + 0xB4, struct.pack("<2H", 7, 3))
    r.freeze_hud(1, 4100)
    assert struct.unpack("<2H", r.emu.mem_read(ffa.HUD + 0xB4, 4)) == (0, 1)
    print("ok the hud state's team points are the rule's (the last match's 7:3 written over)")
    # The 3 s: play goes on (the owner, 2026-11-22: "only frozen people do"), the frozen held, no
    # countdown yet; a place due is held, a frozen one has no time.
    assert not r.player_tick(2, 4150) and not r.input(2)
    assert r.player_tick(0, 4150) and r.input(0) and r.player_tick(1, 4150) and r.input(1)
    assert r.read(ffa.CORE + 0x18FE4) == 3 and r.camera_state() == 3
    r.word(ffa.RULE + 0x138 + 8, 4150)
    r.tick(4150)
    assert r.times()[1:] == [0xFFFFFFFF, 0xFFFFFFFF]
    print("ok the 3 s after a round: everyone not frozen moves on, a place due is held, no countdown")
    for time in range(4200, 7100, 50):
        r.tick(time)
    assert r.state()[PHASE] == 1
    r.tick(7100)
    # The fade: the match start's countdown (the core's 4: everyone's warmup camera, the kits).
    assert r.state()[PHASE] == 2 and struct.unpack_from("<I", r.state(), TIME)[0] == 8100
    assert r.read(ffa.CORE + 0x18FE4) == 4 and r.camera_state() == 2
    assert not r.player_tick(2, 7150) and not r.input(2)
    for time in range(7150, 8100, 50):
        r.tick(time)
    before_restart = r.serialize()
    r.tick(8100)
    # Its end: everyone due at once, a round start, every player waits for his spawn.
    assert r.state()[PHASE] == 3 and r.state()[STARTS:STARTS + 2] == b"\x01\x00"
    assert r.times() == [8100] * 3 and r.tags() == [0, 0, 0]
    # Rollback repeats the same spawn scheduling, exactly once.
    assert r.deserialize(before_restart) == len(before_restart)
    r.tick(8100)
    assert r.state()[STARTS:STARTS + 2] == b"\x01\x00"  # Counted once, as the spawns.
    assert r.times() == [8100] * 3
    # The native respawn path clears pending death: nobody is held in the countdown (the warmup
    # camera holds the input), the core's 4 on.
    for i in range(3):
        r.emu.mem_write(ffa.player(i) + 0x33D, b"\0")
    assert not r.player_tick(2, 8150) and not r.input(2) and not r.player_tick(0, 8150)
    assert r.read(ffa.CORE + 0x18FE4) == 4
    for time in range(8150, 13100, 50):
        r.tick(time)
    assert r.state()[PHASE] == 3
    r.tick(13100)
    assert r.state()[1:4] == b"\x00\x00\x01" and r.tags() == [1, 1, 2]
    assert r.read(ffa.CORE + 0x18FE4) == 3 and r.camera_state() == 3
    time = 13150
    for score in (2, 3, 4, 5):
        r.lethal(0)
        r.lethal(1)
        r.tick(time)
        assert r.state()[3] == score and r.state()[PHASE] == 1
        if score < 5:
            r.restart(time)
            time += 9050
    # The match point: its 3 s, then the match is over.
    r.tick(time + 3000, 3000)
    state = r.state()
    assert state[PHASE] == 4 and state[4] == 2 and struct.unpack_from("<I", state, TIME)[0] == time + 3000
    assert state[STARTS:STARTS + 2] == b"\x04\x00"  # The last round is not restarted.
    assert bytes(r.emu.mem_read(STATS + 0x31E4, 1)) == b"\x01"
    r.spawned(2)                   # a spawn after the match, the core still in play: it moves
    assert r.read(ffa.player(2) + 0x33D, 1)[0] == 0 and not r.input(2)
    saved = r.serialize()
    r.tick(time + 8000, 5000)
    assert r.serialize() == saved
    # After it, as Artifact Hunt's: the respawn rule's own times, the frozen's void; no countdown.
    r.word(ffa.RULE + 0x138 + 8, time + 8050)
    r.tick(time + 8050)
    assert r.times() == [0xFFFFFFFF, 0xFFFFFFFF, time + 8050]
    assert r.read(ffa.CORE + 0x18FE4) == 3
    assert not r.player_tick(2, time + 8100) and r.player_tick(0, time + 8100)
    print("ok best of nine: the 3 s, the fade (its countdown state 4) and its end making everyone due, the "
          "countdown, rollback, first to five after the match point's 3 s, then no countdown")

    r.start()
    for place in range(3):
        r.lethal(place)
    r.tick(50)
    assert r.state()[1:5] == b"\x01\0\0\x03"  # A draw.
    r.tick(3050, 3000)
    r.tick(4050, 1000)
    assert r.state()[PHASE] == 3 and r.state()[STARTS:STARTS + 2] == b"\x01\x00"  # The replay is a round start.
    r.start(PLAIN)
    assert len(r.serialize()) == len(plain)
    print("ok simultaneous wipes draw and the replay counts a round start; a subsequent ordinary match has no Freeze Tag bytes")

    r.start()
    r.word(CAMERA_INPUT + 0x358, 0)
    r.tick(50)
    assert r.camera() == 0 and not r.camera_calls
    r.lethal(0)
    r.tick(100)
    r.word(CAMERA_INPUT + 0x338, 123)
    r.word(CAMERA_INPUT + 0x33C, 456)
    assert r.camera() == 3 and r.camera_calls == [CAMERA_INPUT + 4]
    assert r.read(CAMERA_INPUT + 0x338) == r.read(CAMERA_INPUT + 0x33C) == 0
    r.emu.mem_write(CAMERA_INPUT + 0x34C, struct.pack("<3f", .7, .2, 3.5))
    assert r.camera() == 3 and len(r.camera_calls) == 1
    assert struct.unpack("<3f", r.emu.mem_read(CAMERA_INPUT + 0x34C, 12))[2] == 3.5
    saved = r.serialize()
    for time in range(150, 4100, 50):
        r.tick(time)
    assert r.camera() == 0 and len(r.camera_calls) == 2
    r.deserialize(saved)
    assert r.camera() == 3 and len(r.camera_calls) == 3
    r.word(ffa.CORE + 0x18FE4, 1)  # Out of play: the orbit relinquished.
    assert r.camera() == 0 and len(r.camera_calls) == 4
    r.start()
    r.word(CAMERA_INPUT + 0x358, 3)  # An existing pregame camera is not ours.
    assert r.camera() == 3 and len(r.camera_calls) == 4
    r.word(CAMERA_INPUT + 0x358, 4)  # Nor is a spectator's camera.
    r.lethal(0)
    r.tick(100)
    assert r.camera() == 4 and len(r.camera_calls) == 4
    r.start()
    r.word(CAMERA_INPUT + 0x358, 2)
    r.lethal(0)
    r.tick(100)
    snapshot = r.serialize()
    assert r.camera() == 3 and r.serialize() == snapshot
    r.word(ffa.CORE + 0x18FE4, 1)
    assert r.camera() == 2
    r.start()
    r.word(CAMERA_INPUT + 0x358, 3)
    r.lethal(0)
    r.tick(100)
    assert r.camera() == 3  # Joining with an already-active warmup camera.
    r.word(ffa.CORE + 0x18FE4, 1)
    assert r.camera() == 0
    r.start()
    r.word(CAMERA_INPUT + 0x358, 2)
    r.lethal(0)
    r.tick(100)
    assert r.camera() == 3
    calls = len(r.camera_calls)
    r.word(ffa.CORE + 0x18FE4, 4)  # A round's countdown is the native camera's: ours leaves it.
    assert r.camera() == 3 and len(r.camera_calls) == calls
    assert kits.check_limits(bytes(patched), True) == 7

    # The frozen glow on the frozen body's bones (the owner, 2026-11-23: "just make the glow cover the
    # whole body, not just legs"): played as the effects' presenter plays a player's effect (0x2AC290),
    # with his hit model (+498h) and his model (+F290h), so its body-shaped emitters follow his
    # skeleton instead of all starting at his feet.
    r.emu.mem_map(GLOW, 0x300000)
    renderer, scene_renderer, systems = GLOW, GLOW + 0x200100, [GLOW + 0x210000 + 0x100 * i for i in range(20)]
    r.word(ffa.UI_GAME + 0x5360, renderer)
    r.word(renderer + 0x200064, scene_renderer)
    hit_model, model = 0x0BAD0498, 0x0BADF290
    r.start()
    r.word(ffa.player(0) + 0x498, hit_model)
    r.word(ffa.player(0) + 0xF290, model)
    r.word(CAMERA_INPUT + 0x358, 2)
    # Asked once, after patch 196's recordings and before patch 423's sounds; never answered until now.
    assert [paths for paths, _, _ in r.queries] == [*DEATH_QUERIES, [("fx/artifacts/human_frozen", 61)] * 20,
                                                    *METRO_SOUND_QUERIES], r.queries
    tag = 2                              # the particles' query word (resources.rs PARTICLES_WORD)
    answer = GLOW + 0x220000
    r.word(answer + 0x38, 20)
    for i, system in enumerate(systems):
        r.word(answer + 0x12C + 0x2E0 * i, system)
    sp = CAMERA_STACK + 0xFE000          # the query's callback: cdecl (queries_result, its word)
    r.emu.mem_write(sp, struct.pack("<3I", ffa.RETURN, answer, tag))
    r.run(base.arena().symbols["freeze_tag_on_loaded"], (ffa.RETURN,), sp, hide.GAME)
    assert r.stopped == ffa.RETURN
    assert all(r.read(system + 0xD0) == 1 for system in systems), "each system kept once"
    r.particles.clear()
    r.camera()
    assert r.particles == [], "nobody frozen: no glow"
    r.lethal(0)
    r.tick(100)
    r.camera()
    feet = struct.unpack("<3f", r.emu.mem_read(ffa.player(0) + 0x43C, 12))
    assert r.particles == [("play", systems[0], feet, hit_model, model)], r.particles
    assert r.read(systems[0] + 0xD0) == 2, "the play takes its reference"
    r.particles.clear()
    r.camera()
    assert r.particles == [("move", systems[0])], r.particles
    r.particles.clear()
    r.word(ffa.CORE + 0x18FE4, 1)  # out of play: the glow leaves the scene
    r.camera()
    assert r.particles == [("remove", systems[0])], r.particles
    print("ok the frozen glow is played on the frozen body's hit model and model (his bones), moved with him, "
          "removed out of play")

    # The match's end and its scene left take every glow out of the scene once, also with the match
    # core detached (unload clears the world's match pointer before the switch to the lobby); with
    # no scene to take them out of, nothing is. Either way the next Freeze Tag match's scene gets
    # nothing of the last one's bodies (no stop, no move), and its first freeze is a fresh play.
    for leave in ("finish", "deactivate", "no scene"):
        r.start()
        for place in (0, 1):
            r.lethal(place)
        r.tick(50)
        r.particles.clear()
        r.camera()
        assert [event[:2] for event in r.particles] == [("play", systems[0]), ("play", systems[1])], (leave, r.particles)
        r.particles.clear()
        if leave == "finish":
            r.run(0x1F96F0, (0x1F96F9,), sp, {**hide.GAME, UC_X86_REG_EAX: ffa.UI_WORLD})
            r.camera()  # a frame of the finished world draws nothing again
        if leave == "no scene":
            r.word(renderer + 0x200064, 0)
        r.word(ffa.UI_WORLD + 0x4D4C, 0)
        r.run(0x1F9520, (0x1F9525,), sp, {**hide.GAME, UC_X86_REG_ECX: ffa.UI_WORLD})
        removed = [] if leave == "no scene" else [("remove", systems[0]), ("remove", systems[1])]
        assert r.particles == removed, (leave, r.particles)
        r.word(renderer + 0x200064, scene_renderer)
        r.word(ffa.UI_WORLD + 0x4D4C, ffa.PVP)
        r.start()
        r.particles.clear()
        r.camera()
        assert r.particles == [], (leave, r.particles)
        r.lethal(1)
        r.tick(50)
        r.camera()
        assert [event[:2] for event in r.particles] == [("play", systems[1])], (leave, r.particles)
        r.run(0x1F9520, (0x1F9525,), sp, {**hide.GAME, UC_X86_REG_ECX: ffa.UI_WORLD})
    print("ok the glow out of the scene once at the match's end or its scene left (the core detached too); "
          "the next match's scene gets nothing of the last one's")

    # The gun in hand keeps the clock while held: its first tick after a thaw no longer steps the
    # whole freeze at once (the owner, 2026-11-22: "after unfreezing there are problems with mouse").
    r.start()
    gun = CAMERA_STACK + 0x20000
    r.emu.mem_write(gun, bytes(0x800))
    r.word(gun, WEAPON_VTABLE)
    r.word(gun + 0x5A4, 950)
    r.word(ffa.player(0) + 0x128, gun)
    r.lethal(0)
    assert r.player_tick(0, 1000) and r.read(gun + 0x5A4) == 1000
    assert r.player_tick(0, 1050) and r.read(gun + 0x5A4) == 1050
    r.word(gun, 0x00ABCDEF)                    # another item in hand: its fields are not a gun's
    r.word(gun + 0x5A4, 7)
    assert r.player_tick(0, 1100) and r.read(gun + 0x5A4) == 7
    r.word(ffa.player(0) + 0x128, 0)
    print("ok a held player's gun keeps its clock (its +5A4h the hold's time); another item is not touched")

    # Why: the game's own recoil spring (weapon_recoil_calculator::tick 0x331A50) on a gun frozen
    # 63 ms after a shot (the state of a frozen player's gun in the 2026-11-22 dump: its clock at
    # 52250, the match at 147000): one step of the whole freeze pins the kick's y at -1 for seconds;
    # with the clock kept the kick settles within a quarter of a second.
    def kick_after(first):
        r.emu.mem_write(gun, bytes(0x800))
        r.emu.mem_write(gun + 0x464, bytes.fromhex("32dcab3d"))
        recoil = gun + 0x468
        r.word(recoil, gun)
        r.word(recoil + 8, 52187)
        r.emu.mem_write(recoil + 0xC, struct.pack("<6f", -0.0045, 0.0288, 0.7218, 0.0512, 0.1725, 1.6604))
        r.emu.mem_write(recoil + 0x48, struct.pack("<2f", 5.0, 10.0))
        ys = []
        for i, dt in enumerate([first] + [50] * 39):
            sp = hide.STACK + 0x8000
            r.emu.mem_write(sp, struct.pack("<2I", ffa.RETURN, 147000 + 50 * i))
            r.run(0x331A50, (ffa.RETURN,), sp, {**hide.GAME, UC_X86_REG_ESI: recoil, UC_X86_REG_EAX: dt})
            assert r.stopped == ffa.RETURN
            ys.append(struct.unpack("<f", r.emu.mem_read(recoil + 0x10, 4))[0])
        return ys
    # This historical comparison is for the stock spring. Revision 80
    # replaced its entry with the Rust recoil rule; its own check covers it.
    spring = 0x331A50
    patched_entry = bytes(r.emu.mem_read(spring, 8))
    offset = base.file_offset(spring)
    r.emu.mem_write(spring, original[offset:offset + 8])
    stepped, kept = kick_after(147000 - 52250), kick_after(50)
    r.emu.mem_write(spring, patched_entry)
    assert all(y == -1.0 for y in stepped[:20]), stepped[:20]
    assert all(abs(y) < 0.03 for y in kept) and abs(kept[5]) < 0.01, kept
    print("ok the game's recoil spring: one step of the freeze pins the kick at -1 (1 s and more), a kept clock "
          "settles it")

    # A new match: the rule's 0:0 from its first frame, before anyone has entered.
    r.start()
    r.emu.mem_write(ffa.HUD + 0xB4, struct.pack("<2H", 7, 3))
    assert r.freeze_hud(0, 50) == []               # nobody entered yet: no Freeze Tag call
    assert struct.unpack("<2H", r.emu.mem_read(ffa.HUD + 0xB4, 4)) == (0, 0)
    print("ok the hud state's team points are the rule's 0:0 from a new match's first frame, nobody entered yet")

    # No place out of the world (freeze-tag.md): an entering place's spawn is never held or void.
    r.start()
    r.lethal(2)                    # the second team's only player frozen: the round's 3 s
    r.tick(50)
    assert r.state()[PHASE] == 1
    r.out_of_world(1)              # place 1 came back in the 3 s, not spawned yet
    r.word(ffa.RULE + 0x138 + 4, 100)
    r.word(ffa.RULE + 0x138, 100)  # place 0's body: a time of its, held
    r.tick(100)
    assert r.read(ffa.RULE + 0x138 + 4) == 100, "the entry spawn runs in the 3 s"
    assert r.read(ffa.RULE + 0x138) == 0xFFFFFFFF
    print("ok a place that enters after a round spawns at its entry (a body's time is still held)")

    r.start()
    r.lethal(0)
    r.tick(50)                     # place 0 frozen, place 1 fighting: the round in play
    assert r.state()[PHASE] == 0 and r.read(ffa.RULE + 0x138) == 0xFFFFFFFF
    r.out_of_world(0)              # it left and came back: frozen in the rule, out of the world
    r.tick(100)
    assert r.state()[RECORDS] == 3, "absent, it stays frozen"
    r.word(ffa.RULE + 0x138, 150)  # its entry
    r.tick(150)
    assert r.read(ffa.RULE + 0x138) == 150, "the frozen rejoiner's entry spawn runs"
    r.emu.mem_write(ffa.player(0) + 0x33C, b"\x01\x00\x00\x01")  # spawned: in the world, not lethal
    assert r.player_tick(0, 150)   # held: frozen in the rule, the hold makes it lethal
    assert bytes(r.emu.mem_read(ffa.player(0) + 0x33D, 1)) == b"\x01"
    r.tick(200)
    assert r.state()[RECORDS] == 3, "back in the world, frozen there"
    print("ok a frozen player who comes back spawns at his entry and stays frozen")

    # A place new to the match that enters a round in play: its spawn's end makes it lethal, held
    # from its first input and tick, frozen at the rule's next step; a teammate thaws it.
    r.start(teams=(0, 0, 1, 0))
    r.out_of_world(3)
    r.tick(50)
    r.spawned(3)
    assert r.input(3) and r.player_tick(3, 50)
    r.tick(100)
    assert r.state()[RECORDS + 3 * 7] == 3
    for time in range(150, 4100, 50):
        r.tick(time)
    assert r.state()[RECORDS + 3 * 7] == 1 and not r.input(3), "a teammate thawed the arrival"
    # The match start's countdown (the rule not stepped yet) and a round's (its respawns, the kit
    # switches): a spawn starts as it is.
    for clock in (2, 4):
        r.word(ffa.CORE + 0x18FE4, clock)
        r.spawned(3)
        assert r.read(ffa.player(3) + 0x33D, 1)[0] == 0
    # The 3 s after a round, the core still in play: an arrival moves (only the frozen stop).
    r.start()
    r.lethal(2)
    r.tick(50)
    assert r.state()[PHASE] == 1 and r.read(ffa.CORE + 0x18FE4) == 3
    r.spawned(1)
    assert r.read(ffa.player(1) + 0x33D, 1)[0] == 0 and not r.input(1)
    # An arrival on a team with nobody in it is frozen as well: the other team wins the round (the
    # owner, 2026-11-26: as intended).
    r.start(teams=(0, 1))
    r.out_of_world(1)
    r.tick(50)
    assert r.state()[PHASE] == 0, "1 v 0: nothing ends"
    r.spawned(1)
    assert r.input(1)
    r.tick(100)
    assert r.state()[1:5] == b"\x01\x01\x00\x01"  # Decided, 1:0, the first team's round.
    r.start(PLAIN)
    r.spawned(0)
    assert not r.input(0)
    print("ok an arrival in a round in play spawns frozen, on an empty team too (the other team's round); "
          "not before play, in a countdown, after a round or after the match, nor in another mode")

    # A team's last one fighting, two teammates of his frozen at least (the owner, 2026-11-22: "last
    # member is always shown on the map"), from 15 s after his team was down to him (2026-11-26: "the
    # last person should only be seen after 15 seconds, with a clear timer visible for everyone"):
    # the rule keeps the step (version 4); every viewer is told the countdown, then 3 s that he is
    # revealed; from then the other team's maps list his dot unspotted (update_minimap_players' spotted
    # test) and the hud is told his place revealed, so the maps mark it (an enemy's icon alone draws
    # nothing). A thaw ends it; one teammate frozen, or a team of two, reveals nobody. Walls between
    # them: nobody thaws.
    def reveal(viewed, now):
        calls = dict(r.freeze_hud(viewed, now))
        return calls["root.freeze_tag_revealed"][0], calls["root.freeze_tag_reveal"]
    r.start(teams=(0, 0, 0, 1))
    r.blocked = True
    r.lethal(0)
    r.tick(50)
    assert r.state()[RECORDS] == 3 and r.state()[-10:] == bytes(10)
    assert reveal(3, 50) == (0, (0, 0, 0, 0)) and not r.minimap_lists(2)
    r.lethal(1)
    r.tick(100)
    assert r.state()[PHASE] == 0 and r.state()[RECORDS + 7] == 3
    assert r.state()[-10:] == b"\x01" + struct.pack("<I", 100) + bytes(5), "the first team down to one at 100"
    # The countdown: every viewer, the last one (2), his frozen teammate (0), the other team (3).
    assert reveal(2, 100) == (0, (1, 15000, 0, 0)) and not r.minimap_lists(2)
    assert reveal(0, 100) == (0, (2, 15000, 0, 0))
    assert reveal(3, 100) == (0, (0, 0, 3, 15000)) and not r.minimap_lists(2)
    assert reveal(3, 15050) == (0, (0, 0, 3, 50)) and not r.minimap_lists(2), "not before 15 s"
    assert reveal(3, 15100) == (1 << 2, (0, 0, 3, 0)) and r.minimap_lists(2) and not r.minimap_lists(3)
    assert reveal(2, 15100) == (1 << 2, (1, 0, 0, 0))
    assert reveal(3, 18100) == (1 << 2, (0, 0, 0, 0)) and r.minimap_lists(2), "the notice's 3 s over"
    # The world saved and loaded again (a late joiner's, a resync's): the same step.
    saved = r.serialize()
    assert r.deserialize(saved) == len(saved)
    assert reveal(3, 15100) == (1 << 2, (0, 0, 3, 0)) and r.minimap_lists(2)
    # He thaws them (no walls): no longer last, nobody revealed or counting.
    r.blocked = False
    for time in range(150, 4300, 50):
        r.tick(time)
    assert r.state()[RECORDS] == 1 and r.state()[-10:] == bytes(10)
    assert reveal(3, 4300) == (0, (0, 0, 0, 0)) and not r.minimap_lists(2)
    r.blocked = True
    r.start(teams=(0, 0, 1))
    r.lethal(0)
    r.tick(50)
    assert r.state()[RECORDS] == 3
    assert reveal(1, 30_000) == (0, (0, 0, 0, 0)) and not r.minimap_lists(1)
    r.blocked = False
    print("ok a team's last one fighting (two teammates frozen at least): every viewer told the 15 s "
          "countdown from the step his team was down to him (saved in the world), then he is listed on "
          "the other team's maps and told revealed; a thaw ends it; one teammate frozen, or a team of two, "
          "is not")

    # Why: what the game does to a player put in with link 0 that was out of the world (a world
    # load's 0x2D2D51) when it is next taken out with 1 (the restart's 0x3169A0, the leave handler's
    # 0x316C12): player::insert and player::remove themselves, base_player's halves kept to +33Fh.
    r.emu.mem_write(WHOLE, bytes(0x10000))
    assert r.whole_player(INSERT, 0) == (ffa.RETURN, [BASE_INSERT])
    assert r.read(WHOLE + 0x33F, 1)[0] == 1 and r.read(WHOLE + 0xF540) == 0, "in, no player effect"
    # Out with 1: its models out (the native's remove_model of a model not in the scene asserts
    # there), then the effect stopped: the read of the null effect, 2026-11-22's.
    assert r.whole_player(REMOVE, 1) == (NULL_EFFECT, [BASE_REMOVE, CLIENT_REMOVE])
    print("ok a player put in with link 0 from out of the world reads a null effect at 0x2DE36D when taken out "
          "with 1 (the crash an entry held out of the world leads to)")
    print("ok frozen camera reuses native warmup orbit/zoom and limits; thaw, rollback and leaving play restore "
          "ownership; a round's countdown leaves it to the native camera")


if __name__ == "__main__":
    main()
