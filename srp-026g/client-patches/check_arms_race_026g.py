#!/usr/bin/env python3
"""Run patch 279 (Arms Race, mode 20: arms_race.rs over srp_validate::arms_race_rule) and patch
142's part of it in the default build on made-up games (docs/notes/arms-race.md), on
check_free_for_all_026g.py's harness:

    python check_arms_race_026g.py <original survarium.exe>

- the options read (process_static_match_info 0x27B92D) with srp's block's Arms Race entry
  `{11, 91, the ladder}`: patch 142 takes the match as one of own sides with no kill target. Its
  spawn history follows the respawn rule's bytes as a free-for-all's (the respawn rule's
  serialize, 0x3197F0's site), where a match of the two teams (no block) has none, and an entry
  that does not parse (a cut ladder, a gun twice on one item) is no Arms Race;
- the kd rule's death handler (0x3237E0) counts every kill of such a match while nobody has won
  (patch 142's freeze waits for patch 279's outcome);
- Catch the Artifact's `{10, 1, 1}` read after it is mode 19's again: its history too, the kills
  counted.

- the battery rung (check_catch_battery's harness, the class-482 rule made for a mode-20 config
  through the gather cook's results with twenty batteries registered from 120, the rule's state
  read through slot 16): the tick's entry (base_player::tick 0x2DAA60) makes the place's battery
  pending and looks at the switch; tick_active_object (0x2D7650, run whole) answers its two asks
  for it, waits while the gun is not ready and then switches with the game's own calls (the gun's
  deactivate(1) and forget, the battery's set_user, initialize, activate(1)), where the original
  exe's own ask of a battery with no use puts the gun back; a weapon key while it is held is
  undone at the next tick and at tick_active_object's entry; a dead holder is left to the game's
  let-go; a battery laid in the world by its drop is taken out at once (its remove), another
  rule's left; no carrier mark over the holder.

- the rung's gun (patch 85's machinery, the same world, real client weapons: the weapon vtable
  0xA04174, the game's inventory set_item, remove_item, set_owner, inventory::action and
  set_new_active_item run as they are; the weapon's own calls recorded; a cook's query completed
  by the game's boost invoker from dispatch_callbacks with a cooked inventory of the profile
  copy's slot-7 item):
  - at a kill: the second kill with the rung's gun (the kill hook 0x2DA3DF, a bullet of its dict
    id) moves the killer on; his next tick starts the switch: the ladder gun cooked from his own
    profile (its kit holding only that gun in slot 7 and its ammunition in slot 8), registered
    under his pending id and made pending, the switch looked at, the record's pending pickup a
    ladder recipe; tick_active_object waits while the gun in hands is not ready, then the game's
    switch installs it (the own gun put away and parked, the weapon's calls in order), its stack
    filled to the kit's bags; the record saved with the pick (kit bits 3); the next tick changes
    nothing;
  - at a respawn: the removal lets the pick go (the own gun back in slot 7), the spawn's initialize
    (0x2DADC0..0x2DAE52, run whole) takes the rung's gun in hand as the kit's own: installed
    before, the same copy re-used (no cook), its magazine loaded by its own initialize from a
    stack of the kit's bags; on the first gun's rung and on the battery's the kit's own gun;
  - after a world load: a record naming a ladder pick and a pending one (a late joiner: no
    copy) has each cooked, the pick installed with no weapon call and the pending one
    registered; the tick starts nothing more and the game's switch finishes it;
  - against the battery rung: the last gun's second kill puts the place on the battery, whose
    tick makes the battery pending and starts no gun switch; the ladder pick stays in slot 7.

What patch 270's slots do for mode 19 is check_catch_battery_026g.py's, run unchanged.
"""
import struct
import sys

from unicorn import UC_PROT_ALL

import check_blackout_026g as blackout
import check_catch_battery_026g as ctb
import check_free_for_all_026g as ffa
import patch_026g as base
import quiet_player_026g as quiet_player

GUNS = 15


def ladder(shared=False):
    """The entry's bytes: version 1, then for each gun its dict id, its ammunition's, the gun's
    item and the ammunition's (gun n item n, the ammunitions after the guns)."""
    out = bytearray([1])
    for n in range(GUNS):
        item = 0 if shared and n == 1 else n
        out += struct.pack("<HHBB", 1000 + n, 2000 + n % 4, item, GUNS + n % 4)
    return bytes(out)


def options(*entries):
    return blackout.empty_options(blackout.srpx(*entries))


ARMS_RACE = options((11, ladder()))
CUT = options((11, ladder()[:-6]))
SHARED = options((11, ladder(shared=True)))
CATCH = options((10, b"\x01"))
TEAMS = blackout.empty_options()


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    patched, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                            open(base.late_join_bin(), "rb").read())
    r, stock = ffa.Run(bytes(patched)), ffa.Run(original)
    results = []

    def check(what, ok, detail=""):
        results.append(ok)
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f": {detail}" if detail else ""))

    points = [((x, 0, 0), 30) for x in (100, 200, 300, 400, 500, 600)]
    for run in (r, stock):
        for place in range(4):
            run.make_player(place, 4 + place, place, (0, 0, 0))
        run.make_player(20, 30, 10, (0, 0, 0))

    def history(payload):
        """The respawn rule's bytes after a few spawns of a match read with `payload`, and the
        original's."""
        read, _ = r.static_info(payload)
        for event in range(3):
            r.select(points, [0, 1, 2, 3], [20], event * 5_000, fresh=False)
        r.rule(points)
        stock.rule(points)
        return read, r.serialize(), stock.serialize()

    read, world, native = history(ARMS_RACE)
    check("an Arms Race match's options read (the ladder entry): own sides, the spawn history after the "
          "respawn rule's own bytes, as a free-for-all's", read and world[:len(native)] == native
          and len(world) == len(native) + ffa.HISTORY, f"{len(world)} against {len(native)}")
    for name, payload in (("a cut ladder", CUT), ("a gun twice on one item", SHARED)):
        read, world, native = history(payload)
        check(f"{name}: no Arms Race (no own sides: the respawn rule's bytes as the original's)",
              world == native, f"{len(world)} against {len(native)}")
    read, world, native = history(TEAMS)
    check("a match of the two teams after it: the respawn rule's bytes as the original's", world == native)

    def kills(payload):
        """Place 0's kills (the kd rule's records, +110h, 8 bytes a place) after each of three kills, from
        29 (past Free for all's target, which a match without one has not)."""
        r.static_info(payload)
        r.emu.mem_write(ffa.KD_RULE + 0x1B0, bytes([20]))
        records = bytearray(160)
        struct.pack_into("<HH", records, 0, 29, 0)
        r.emu.mem_write(ffa.KD_RULE + 0x110, bytes(records))
        r.hud_state(0, [29], 0, 400)
        counted = []
        for victim in range(1, 4):
            r.kill(0, victim)
            counted.append(struct.unpack("<H", r.emu.mem_read(ffa.KD_RULE + 0x110, 2))[0])
        return counted

    counted = kills(ARMS_RACE)
    check("the kd rule counts every kill of an Arms Race match nobody has won (no kill target: 29 to 32)",
          counted == [30, 31, 32], str(counted))
    read, world, native = history(CATCH)
    check("Catch the Artifact's entry after it: own sides, its history as before",
          len(world) == len(native) + ffa.HISTORY)
    battery_case(original, patched, check)
    print(f"{sum(results)}/{len(results)} checks passed")
    sys.exit(0 if all(results) else 1)


# ---- the battery in the hands (patch 279 over patch 270's class 482, check_catch_battery's harness) ----

BATTERIES = 20
FIRST_BATTERY = 120
OPTIONS_READ, OPTIONS_READ_PAST = 0x27B92D, 0x27B932
PLAYER_TICK = quiet_player.TICK
TICK_ACTIVE = 0x2D7650
LET_GO, EVENT_NEW, EVENT_FILE = 0x300F40, 0x2D43B0, 0x2D0A60      # victory_item_core::deactivate; a world's new event, and that it has it
MARK, MARK_PAST = 0x1F2D8B, 0x1F2D98
FORGET = 0x3919E0                                   # forget_active_object (EAX player+750h, EDX the object)
HELD, PENDING, SELECT, ALIVE, INSERTED = 0x128, 0x12C, 0x33E, 0x33C, 0x33F


def mode_20_config():
    """Mode 20's config as make.py --arms-race makes it: Free for all's parameters, one battery a
    place, the rules 93, 91, 482, 94; no catch_battery table."""
    return ctb.bcw.dump({"mode": {
        "parameters": {"match_time": 900, "wait_time": 5, "countdown_time": 20, "wait_player_percent": 0.6,
                       "respawn_time": 5, "victory_items_count": BATTERIES},
        "rules": [93, 91, ctb.CLASS, 94], "mode": 20}})


class Hands(ctb.Run):
    """check_catch_battery's run with the objects a switch asks: a gun and the batteries answer
    their vtable slots here (each call kept: the slot, ECX, the arguments)."""

    def __init__(self, data):
        super().__init__(data)
        self.calls, self.answers = [], {}
        self.stubs = self.allocate(0x200)
        self.emu.mem_write(self.stubs, b"\xCC" * 0x200)
        self.emu.hook_add(ctb.UC_HOOK_CODE, self.stub, begin=self.stubs, end=self.stubs + 0x1FF)
        self.emu.hook_add(ctb.UC_HOOK_CODE, self.forget, begin=FORGET, end=FORGET)
        self.emu.mem_map(0x70000000, 0x80000, UC_PROT_ALL)

    # (slot, the bytes its ret pops)
    SLOTS = {0x0: 4, 0x4: 4, 0x10: 4, 0x14: 0, 0x18: 4, 0x1C: 4, 0x2C: 0, 0x30: 0}

    def object_methods(self, name, methods):
        """`methods` (a vtable) answers SLOTS at stubs of `name`'s."""
        base_at = self.stubs + 0x10 * len(self.answers)
        self.answers[base_at] = name
        for n, slot in enumerate(sorted(self.SLOTS)):
            self.word(methods + slot, base_at + n)

    def stub(self, emu, address, size, user):
        base_at = address & ~0xF
        name = self.answers.get(base_at)
        slot = sorted(self.SLOTS)[address - base_at]
        sp = emu.reg_read(ctb.UC_X86_REG_ESP)
        args = [self.read(sp + 4 + 4 * i) for i in range(self.SLOTS[slot] // 4)]
        self.calls.append((name, slot, *args))
        value = {0x0: 0, 0x4: 1, 0x30: 1 if getattr(self, "ready", False) else 0}.get(slot, 0)
        self.ret(value, self.SLOTS[slot])

    def forget(self, emu, address, size, user):
        self.calls.append(("forget", emu.reg_read(ctb.UC_X86_REG_EDX)))
        self.ret(0, 0)

    # The client battery's own methods (victory_item 0xA042AC) a switch and a drop reach, by
    # address: (slot, the bytes its ret pops).
    NATIVE = {0x300D40: (0x0, 4), 0x300D70: (0x4, 4), 0x300B00: (0x10, 4), 0x300B20: (0x14, 0),
              0x246A30: (0x18, 4), 0x246AD0: (0x1C, 4), 0x301240: (0x2C, 0), 0x301270: (0x30, 0),
              0x2466E0: (0xA0, 0)}

    def answer_batteries(self, batteries):
        """`batteries` become the game's own (their vtable victory_item's), each of their methods
        answered here (kept as ("battery", n), its slot, its arguments)."""
        self.natives = {b: n for n, b in enumerate(batteries)}
        for battery in batteries:
            self.word(battery, 0xA042AC)
        for address in self.NATIVE:
            self.emu.hook_add(ctb.UC_HOOK_CODE, self.native, begin=address, end=address)

    def native(self, emu, address, size, user):
        slot, pops = self.NATIVE[address]
        sp = emu.reg_read(ctb.UC_X86_REG_ESP)
        args = [self.read(sp + 4 + 4 * i) for i in range(pops // 4)]
        self.calls.append((("battery", self.natives.get(emu.reg_read(ctb.UC_X86_REG_ECX))), slot, *args))
        self.ret({0x4: 1}.get(slot, 0), pops)


def let_go(run, battery, rule, holder):
    """victory_item_core::deactivate(1), whole, of `rule`'s battery in the holder's hands, in no container's reach: what it
    calls is in `run.calls`. The world has nobody who counts, its event is a made-up one, and it was nothing's burden."""
    clips, methods, event, put_down = run.allocate(0x40), run.allocate(0x20), run.allocate(0x40), run.allocate(0x10)
    run.emu.mem_write(put_down, bytes.fromhex("c3") + bytes(3) + bytes.fromhex("c20400"))
    run.word(clips, methods)
    run.word(methods + 0xC, put_down + 4)                 # its clips stop
    run.emu.mem_write(EVENT_NEW, b"\xB8" + struct.pack("<I", event) + b"\xC3")
    run.emu.mem_write(EVENT_FILE, b"\xC3")
    mine = run.read(battery)
    lies = run.read(mine + 0xB4)
    run.word(mine + 0xB4, put_down)                       # it lies in the world, which has no physics here
    profile, kit = run.read(holder + 0x6B8), run.read(holder + 0x115, 1)
    slows = profile + 0xF4 + 0x704 * kit + 0x110          # the kit's first list has its burden alone
    for at, value in ((battery + 8, holder), (battery + 0x1AC, clips), (battery + ctb.B_RULE, rule), (slows, 1),
                      (slows + 4, battery + 0x1B4), (slows + 8, battery + 0x1B4), (slows + 0x10, 1)):
        run.word(at, value)
    statistics = run.read(ctb.CORE + ctb.research.STATISTICS)
    run.word(ctb.CORE + ctb.research.STATISTICS, 0)
    run.calls = []
    run.call(LET_GO, args=(1,), regs={ctb.UC_X86_REG_ECX: battery})
    run.word(ctb.CORE + ctb.research.STATISTICS, statistics)
    run.word(mine + 0xB4, lies)


def battery_case(original, built, check):
    """The battery rung's arming in a mode-20 match: the place's battery made pending at its tick,
    tick_active_object's asks answered for it through the holster and its switch the game's own,
    kept against another pending object, a dropped one taken out of the world, no carrier mark; in
    the original exe the same objects' native asks put the gun back."""
    run, old = Guns(bytes(built)), Hands(original)
    for r in (run, old):
        table = r.allocate(0x206 * 4)
        r.word(ctb.COOKS, table)
        r.word(ctb.COOKS + 4, table + 0x206 * 4)
        r.word(0x1F1D9C4, r.allocate(0x100))
        r.emu.mem_write(ctb.CONFIG, ctb.research.loaded(mode_20_config(), ctb.CONFIG))
    table = run.read(ctb.COOKS)
    game = run.allocate(0x100)
    run.call(0x1E9B4C, regs={ctb.UC_X86_REG_EBX: game}, until=ctb.STOP)
    cook = run.read(table + 4 * ctb.CLASS)

    # The options' read (process_static_match_info's site, every handler of it): srp's block with
    # the ladder, after options of four places.
    options = 0x70000000
    run.emu.mem_write(options, bytes(0x578A0))
    run.emu.mem_write(options + 0x577B5, bytes([4]))
    block = blackout.srpx((11, ladder()))
    payload = 0x70060000
    run.emu.mem_write(payload, block)
    frame = ctb.STACK + 0x7000
    for i, value in enumerate((payload, payload, len(block))):
        run.word(frame - 0x2C + 4 * i, value)
    world = run.allocate(0x10000)
    run.word(world, world + 0x8000)
    run.word(world + 0x14, world + 0x1000)
    eip, _ = run.span(OPTIONS_READ, OPTIONS_READ_PAST, {ctb.UC_X86_REG_ESI: options, ctb.UC_X86_REG_EBP: frame,
                                                       ctb.UC_X86_REG_EDI: world})
    check("the options' read of a mode-20 match's ladder (every handler of the site) goes on", eip == OPTIONS_READ_PAST,
          f"stopped at {eip:#x}")

    # The gather cook's results with our cook: twenty batteries; the rule made is Arms Race's.
    query, match_options = run.allocate(0x10), run.allocate(0x60000)
    run.word(match_options + 0x577B0, 7)
    run.word(query, match_options)
    run.word(query + 0xC, ctb.CONFIG)
    answer, own_query, project = run.allocate(0x40C + BATTERIES * 0x2E0), run.allocate(0x100), run.allocate(0x200)
    run.word(answer + 0x20, own_query)
    run.word(answer + 0x38, BATTERIES + 1)
    run.word(answer + 0x12C, project + 0x38)
    run.word(project + 0x108, 1)
    batteries = [run.make_battery() for _ in range(BATTERIES)]
    for i, battery in enumerate(batteries):
        run.word(answer + 0x40C + 0x2E0 * i, battery + 0x60)
    run.call(ctb.RESULTS, args=(answer, query), regs={ctb.UC_X86_REG_ECX: cook})
    rule = run.read(batteries[0] + ctb.B_RULE)
    check("a mode-20 config through the gather cook's results: the rule of class 482 made with its twenty "
          "batteries (no Catch the Artifact key read)", rule != 0 and run.read(rule + ctb.R_TYPE) == 7
          and all(run.read(b + ctb.B_RULE) == rule for b in batteries), f"rule {rule:#x}")

    # The world: twenty places, the weapons' 120 registry ids taken, the batteries registered after them.
    players, statistics = ctb.research.world(run)
    for place, player in enumerate(players):
        run.emu.mem_write(player + 0x114, bytes([place, 0]))
        run.word(player + 0x120, ctb.CORE)
    engine, client_game = run.allocate(0x400), run.allocate(0x6000)
    run.word(0x1F1D310, engine)
    run.word(engine + 0x2D0, client_game)
    game_world = client_game + 0x18
    run.word(game_world + 0x4D4C, ctb.CORE - 0x1F8)
    run.word(game_world + 0x9C, client_game)
    registry = run.allocate(0x400)
    for n in range(FIRST_BATTERY):
        run.word(registry + 4 * n, 0x0BAD0000 + n)
    run.word(ctb.CORE + ctb.REGISTRY, registry)
    run.word(ctb.CORE + ctb.REGISTRY + 4, registry + 4 * FIRST_BATTERY)
    run.word(ctb.CORE + ctb.REGISTRY + 8, registry + 0x400)
    time_rule, stubs, methods = run.allocate(0x200), run.allocate(0x10), run.allocate(0x60)
    run.emu.mem_write(stubs, b"\xC2\x0C\x00")
    for slot in range(21):
        run.word(methods + 4 * slot, stubs)
    run.word(time_rule, methods)
    run.word(time_rule + ctb.R_TYPE, 2)
    run.word(time_rule + 0x148, 3)                       # in play
    run.word(time_rule + 0x12C, 0)
    run.word(time_rule + 0x138, 900000)
    first = run.allocate(0x18)
    run.word(first, time_rule)
    run.word(first + 4, stubs)
    run.emu.mem_write(first + 0x14, b"\x01")
    run.word(ctb.CORE + ctb.research.TICK_LIST, 1)
    run.word(ctb.CORE + ctb.research.TICK_LIST + 4, first)
    run.word(ctb.CORE + ctb.research.TICK_LIST + 8, first)
    rules = run.allocate(8)
    run.word(rules, rule)
    run.word(ctb.CORE + ctb.research.RULES, rules)
    run.word(ctb.CORE + ctb.research.RULES + 4, rules + 4)
    run.span(0x2D3B2B, 0x2D3B51, {ctb.UC_X86_REG_EBP: ctb.CORE})
    registered = [run.read(registry + 4 * (FIRST_BATTERY + i)) for i in range(BATTERIES)]
    check("the batteries registered by the native set_game_world_core after the places' weapons: place p's at "
          "120 + p", registered == batteries, str([hex(r) for r in registered[:3]]))

    # The rule's state through slot 16 (the snapshot's rules loop): place 3 on the battery rung,
    # place 4 on the last gun.
    snapshot = ctb.research.FAKE
    rungs = [0] * 20
    rungs[3], rungs[4] = 30, 28
    data = bytes(rungs) + b"\0" + struct.pack("<H", 21)
    source = run.allocate(0x200)
    run.emu.mem_write(source, data)
    run.word(snapshot + 0xB7EE4, source)
    run.word(snapshot + 0xB7EEC, source + len(data))
    eip, _ = run.span(0x2D2B1A, 0x2D2B5F, {ctb.UC_X86_REG_EBP: ctb.CORE, ctb.UC_X86_REG_EBX: snapshot},
                      [0] * 0x21 + [0x7E57])
    run.answer_batteries(batteries)
    check("a world's rule state read through slot 16: place 3 on the battery, place 4 on the last gun",
          eip == 0x2D2B5F and run.read(ctb.STACK + 0x6000 + 0x58) - source == len(data))

    # Place 3 (the battery rung) and place 4 (a gun's), each holding its gun.
    def gun(r, name):
        g, methods = r.allocate(0x700), r.allocate(0x100)
        r.word(g, methods)
        r.object_methods(name, methods)
        return g
    holder, other = players[3], players[4]
    guns = {}
    for player, place in ((holder, 3), (other, 4)):
        guns[place] = gun(run, ("gun", place))
        run.word(player + HELD, guns[place])
        run.word(player + PENDING, guns[place])
        run.word(player + 0x10C, run.allocate(0x200))      # an inventory (nothing carried)

    for player in (holder, other):
        quiet_player.quiet(run.emu, player, run.allocate(quiet_player.SIZE))

    def tick(player):
        run.emu.mem_write(player + SELECT, b"\0")
        past = quiet_player.tick_goes_on(run.emu, player)      # what comes first in it
        eip, _ = run.span(PLAYER_TICK, past, {ctb.UC_X86_REG_ECX: player}, [0, run.read(player + 0x324)])
        return eip == past
    went_on = tick(holder)
    tick(other)
    check("the tick's entry (base_player::tick 0x2DAA60): the battery rung's player has his place's battery "
          "pending and the switch looked at now (+33Eh); the last gun's player is left as he was",
          went_on and run.read(holder + PENDING) == batteries[3] and run.read(holder + SELECT, 1) == 1
          and run.read(holder + HELD) == guns[3] and run.read(other + PENDING) == guns[4]
          and run.read(other + SELECT, 1) == 0)

    # tick_active_object, the gun firing (not ready to be put away): the battery stays pending.
    def active(player, r=run):
        r.calls = []
        r.call(TICK_ACTIVE, args=(0x1234,), regs={ctb.UC_X86_REG_EAX: player})
        return r.calls
    run.ready = False
    calls = active(holder)
    check("tick_active_object with the gun not ready to be put away: the battery not asked (its own ask says "
          "yes only through a use), it stays pending, the gun updated", run.read(holder + PENDING) == batteries[3]
          and run.read(holder + HELD) == guns[3] and not any(c[:2] == (("battery", 3), 0x0) for c in calls)
          and (("gun", 3), 0x2C) in [c[:2] for c in calls], str(calls))

    # The same objects in the original exe: the battery's ask (no use) puts the gun back.
    # The same in the original exe, the battery the game's own (victory_item 0xA042AC): its ask
    # (can_be_activated 0x300D40, no use) says no and the gun is pending again.
    player, native_battery = old.allocate(0x10000), old.allocate(0x400)
    old.word(native_battery, 0xA042AC)
    old_gun = gun(old, ("gun", 3))
    old.emu.mem_write(player + ALIVE, b"\1")
    old.word(player + HELD, old_gun)
    old.word(player + PENDING, native_battery)
    old.ready = False
    calls = active(player, old)
    check("... where the original's own ask of a battery with no use (0x300D40) puts the gun back as pending",
          old.read(player + PENDING) == old_gun and (("gun", 3), 0x2C) in [c[:2] for c in calls], str(calls))
    run.ready = True
    calls = active(holder)
    want = [(("gun", 3), 0x2C), (("gun", 3), 0x30), (("gun", 3), 0x1C, 1), ("forget", guns[3]),
            (("battery", 3), 0x10, holder), (("battery", 3), 0x14), (("battery", 3), 0x18, 1),
            (("battery", 3), 0x2C), (("battery", 3), 0x4, holder)]
    check("... ready: the game's switch, its own calls in its order: the gun put away (deactivate(1), "
          "forget_active_object), the battery held, set_user, initialize (the take), activate(1)",
          calls == want and run.read(holder + HELD) == batteries[3] and run.read(holder + PENDING) == batteries[3],
          str(calls))

    # Kept: a weapon key (the gun pending) at the next tick, and at tick_active_object's entry.
    run.word(holder + PENDING, guns[3])
    tick(holder)
    check("a weapon key while it is held: the battery pending again at the next tick (the switch not looked at "
          "for it)", run.read(holder + PENDING) == batteries[3] and run.read(holder + SELECT, 1) == 0)
    run.word(holder + PENDING, guns[3])
    calls = active(holder)
    check("... and at tick_active_object's entry: nothing asked or put away, the battery updated in hands",
          run.read(holder + HELD) == batteries[3] and run.read(holder + PENDING) == batteries[3]
          and not any(c[1] in (0x1C, 0x10) for c in calls), str(calls))

    # A dead holder: nothing of ours (the native let-go runs).
    run.emu.mem_write(holder + ALIVE, b"\0")
    run.word(holder + PENDING, 0)
    tick(holder)
    check("a dead holder: his tick leaves the hands to the game's let-go", run.read(holder + PENDING) == 0)
    run.emu.mem_write(holder + ALIVE, b"\1")

    # The drop (victory_item_core::deactivate(1), whole): out of the world at once.
    stranger, its_rule = run.make_battery(), run.allocate(0x200)
    run.word(its_rule + 0x158, ctb.CORE)
    let_go(run, batteries[3], rule, holder)
    check("a battery of the race laid in the world by its drop is taken out of it at once (its own remove, "
          "vtable +A0h: the client's 0x2466E0)", (("battery", 3), 0xA0) in run.calls, str(run.calls))
    let_go(run, stranger, its_rule, holder)
    check("... another rule's battery is left where it lies", all(slot != 0xA0 for _, slot, *_ in run.calls), str(run.calls))

    # The icon record's carry test: no carrier mark over the battery's holder.
    inventory = run.read(holder + 0x10C)
    run.word(inventory + 0x178, batteries[3])
    eip, _ = run.span(MARK, MARK_PAST, {ctb.UC_X86_REG_ESI: holder, ctb.UC_X86_REG_EDX: inventory,
                                        ctb.UC_X86_REG_EAX: 3, ctb.UC_X86_REG_ECX: 0xCCCCCCCC})
    out = ctb.regs(run)
    check("the icon's carry test: no carrier mark over the battery's holder (CL 0, EAX the place x 3)",
          eip == MARK_PAST and out["ecx"] & 0xFF == 0 and out["eax"] == 9, f"{out}")

    # The viewer's own take (on_victory_item_put_take 0x237866): no "bring the battery to your base".
    run.messages = []
    eip, _ = run.span(0x237866, 0x23787A, {})
    check("the viewer's own take of his battery: no \"bring the battery to your base\" (the message's call "
          "skipped)", eip == 0x23787A and run.messages == [], str(run.messages))
    gun_cases(run, players, registry, time_rule, check)


# ---- the rung's gun (patch 279 over patch 85's machinery) -----------------------------------------

FREE, RELEASE, TYPE_ID_FN = 0x1539D0, 0xE0210, 0x205C60
INVOKER, DISPATCH = 0x202300, 0xE5AB0
WEAPON_VTABLE = 0xA04174
DEACTIVATE, SET_USER, INITIALIZE, ACTIVATE, SET_OWNER = 0x244860, 0x2445E0, 0x2449E0, 0x244610, 0x243590
CAN_HOLD, VT4, VT_UPDATE, VT_READY = 0x301CA0, 0x2E3800, 0x2E0BA0, 0x2E2F00
WRITE_U8, SELECT_ANIMATIONS, SET_NEW_ACTIVE, PROFILE_CTOR = 0x1F3DE0, 0x2D9690, 0x2D8210, 0x2F73F0
PROFILE_SIZE, KIT_STRIDE, KIT_SLOTS, ITEMS, ITEM = 0x4634, 0x704, 0x98, 0x1568, 0xB4
MEMORY_IAT, WRITE_IAT = 0x870164, 0x870108
SPAWN_GUN, SPAWN_DONE = 0x2DADC0, 0x2DAE52
SAVE_SITE, SAVE_AFTER, LOAD_SITE, LOAD_AFTER = 0x2DAF70, 0x2DAF76, 0x2DB4CF, 0x2DB4D5
RESTORED_SITE, RESTORED_AFTER = 0x2DB7F3, 0x2DB7F9   # pickup.animation_restored (base_player::deserialize)
FIND_HOLDER = 0x392530                               # find_object_holder: ECX begin, ESI end, EDI &object
TREE = 0xE850
RECOIL_DRIVER, SHAKE_DRIVER, LOOK_DRIVER, CORE_DRIVER = 0x2E3840, 0x2E39B0, 0x2FBF90, 0x340BC0
WEIGHT_DRIVERS, TIME_DRIVERS = 0x2E4300, 0x2E4380   # the weapon's vtable +8Ch, +90h (out, index); ret 8
REMOVE_SITE, REMOVE_AFTER, KILLED, KILLED_PAST = 0x2DA790, 0x2DA796, 0x2DA3DF, 0x2DA3E5
CLIENT, OPTIONS_HOLDER = 0x33000000, 0x34000000
RESERVED, CAPACITY, OWN_ROUNDS = 195, 30, 90
SLOT7, SLOT8 = 7, 8


def reserved(place, role):
    """vostok::pickup::RegistryId::reserved: three ids a place from 195 (slot 7's pick, slot 10's, the
    pending gun)."""
    return RESERVED + 3 * place + {7: 0, 10: 1, "pending": 2}[role]


class Guns(Hands):
    """Hands with patch 85's engine around a cook and a weapon switch: the allocator's free, the
    query (kept), its completion through the game's boost invoker 0x202300 from
    dispatch_callbacks (a cooked inventory of the profile copy's slot-7 and slot-8 items), the
    weapon's own calls (kept; initialize binds its stack, loads it when +5F4h asks), its asks
    (ready to be put away while `ready`), the record's byte writer, the address space's look and
    the log's lines."""

    def __init__(self, data):
        super().__init__(data)
        emu = self.emu
        emu.mem_map(CLIENT, 0x200000, UC_PROT_ALL)
        emu.mem_map(OPTIONS_HOLDER, 0x60000, UC_PROT_ALL)
        self.word(CLIENT, 0x9FFB14)                        # the live client: its options are virtual
        self.word(CLIENT + 0x1F1C48, OPTIONS_HOLDER)
        self.word(OPTIONS_HOLDER + 0xC + 0x577B0, 0x5EED)  # the match's seed: its id
        self.queries, self.done, self.weapon_calls, self.written, self.lines, self.made = [], 0, [], bytearray(), [], []
        self.clips = self.allocate(0x10054)
        self.clip_ids = self.allocate(64)
        self.initial_clip = self.allocate(0x20)
        self.word(self.clip_ids, self.initial_clip)
        self.word(self.clips + 0xE044, self.clip_ids)
        self.word(self.clips + 0xE048, self.clip_ids + 4)
        self.word(self.clips + 0xE04C, self.clip_ids + 64)
        self.registered_clips, self.quiet = {}, set()
        self.ready = True
        self.item_vtable, self.bare_ret = self.allocate(0x40), self.allocate(0x10)
        emu.mem_write(self.bare_ret, b"\xC3")
        self.word(self.item_vtable + 0x28, SET_OWNER)
        self.word(self.item_vtable + 0x34, self.bare_ret)
        self.holder_vtable = self.allocate(0x10)
        self.word(self.holder_vtable + 4, SET_NEW_ACTIVE)
        self.imports = self.allocate(0x20)
        emu.mem_write(self.imports, b"\xCC" * 0x20)
        self.word(MEMORY_IAT, self.imports)
        self.word(WRITE_IAT, self.imports + 0x10)
        for at in (FREE, RELEASE, TYPE_ID_FN, DISPATCH, DEACTIVATE, SET_USER, INITIALIZE, ACTIVATE,
                   CAN_HOLD, VT4, VT_UPDATE, VT_READY, WRITE_U8, SELECT_ANIMATIONS, 0x2DF720, self.imports, self.imports + 0x10):
            emu.hook_add(ctb.UC_HOOK_CODE, self.engine, begin=at, end=at)

    def present(self, emu, address, size, user):
        # The battery fixture already hooks query_resources. Handle the inventory
        # query here so only one callback reads its arguments and pops the return.
        if address == ctb.QUERY_ONE:
            sp = emu.reg_read(ctb.UC_X86_REG_ESP)
            callback, users = self.read(sp + 4), self.read(sp + 12)
            assert emu.reg_read(ctb.UC_X86_REG_ECX) == 1
            self.queries.append({"callback": bytes(emu.mem_read(callback, 0x20)),
                                 "recipe": self.read(self.read(users) + 8)})
            self.ret(0, 0)
            return
        super().present(emu, address, size, user)

    def engine(self, emu, address, size, user):
        sp = emu.reg_read(ctb.UC_X86_REG_ESP)
        arg = lambda n: self.read(sp + 4 * n)
        ecx = emu.reg_read(ctb.UC_X86_REG_ECX)
        if address == FREE:                                # ECX allocator, EAX memory, [esp+4] &pointer
            self.word(arg(1), 0)
            self.ret(0, 0)
        elif address == 0x2DF720:
            # Stand in for the weapon's resource cook. The real append, ID assignment and
            # preservation of the starter ID run in the patched executable.
            assert arg(1) == self.clips
            head, entry = self.clips + 0xE034, self.allocate(0x24)
            node = entry + 12
            for offset in (0, 4, 8):
                self.word(head + offset, node)
            self.word(node, head)
            self.word(entry + 8, 0xFFFF)
            self.registered_clips[ecx] = entry
            self.ret(0, 4)
        elif address in (RELEASE, TYPE_ID_FN):
            self.ret(0x1234, 0)
        elif address == DISPATCH:
            self.dispatch()
        elif address == DEACTIVATE:
            self.weapon_calls.append(("deactivate", ecx, arg(1)))
            self.word(ecx + 8, 0)
            self.ret(0, 4)
        elif address == SET_USER:
            self.weapon_calls.append(("set_user", ecx, arg(1)))
            self.word(ecx + 8, arg(1))
            self.ret(0, 4)
        elif address == INITIALIZE:                        # binds the retained stack (0x2E2A99), loads it
            slots, selected = self.read(ecx + 0x5AC), self.read(ecx + 0x5B1, 1)
            stack = self.read(self.read(ecx + 0x10 + 0x250) + 0x10C + 4 * self.read(slots + 4 * selected))
            self.word(ecx + 0x538, stack)
            load, count = self.read(ecx + 0x5F4, 1), self.read(stack + 0x260, 2) if stack else 0
            self.weapon_calls.append(("initialize", ecx, load, count))
            if load and stack:
                loaded = min(CAPACITY, count)
                self.emu.mem_write(ecx + 0x5E5, bytes([loaded]))
                self.emu.mem_write(stack + 0x260, struct.pack("<H", count - loaded))
                self.emu.mem_write(ecx + 0x5F4, b"\0")
            self.ret(0, 0)
        elif address == ACTIVATE:
            self.weapon_calls.append(("activate", ecx, arg(1)))
            self.ret(0, 4)
        elif address in (CAN_HOLD, VT4):
            self.ret(1, 4)
        elif address == VT_UPDATE:
            self.ret(0, 0)
        elif address == VT_READY:
            self.ret(1 if self.ready else 0, 0)
        elif address == WRITE_U8:                          # EAX &value, the writer; ret 14h
            self.written.append(self.read(emu.reg_read(ctb.UC_X86_REG_EAX), 1))
            self.ret(0, 0x14)
        elif address == SELECT_ANIMATIONS:
            self.ret(0, 4)
        elif address == self.imports:                      # GlobalMemoryStatusEx(status)
            emu.mem_write(arg(1), struct.pack("<II7Q", 64, 37, 4 << 30, 1 << 30, 0, 0, 4 << 30, 3 << 30, 0))
            self.ret(1, 4)
        else:                                              # WriteFile(file, bytes, count, &written, overlapped)
            self.lines.append(bytes(emu.mem_read(arg(2), arg(3))).decode(errors="replace").strip())
            self.ret(1, 0x14)

    def dispatch(self):
        """dispatch_callbacks: every query not completed yet completed through the game's invoker
        with its functor and a queries_result of one inventory."""
        code, at = bytearray(), self.allocate(0x20 * len(self.queries) + 0x10)
        while self.done < len(self.queries):
            query = self.queries[self.done]
            self.done += 1
            functor, result = self.allocate(0x20), self.allocate(0x140)
            self.emu.mem_write(functor, query["callback"])
            self.word(result + 0x38, 1)
            self.word(result + 0x12C, self.cooked_of(query["recipe"]))
            code += b"\x68" + struct.pack("<I", result) + b"\x68" + struct.pack("<I", functor + 8)
            code += b"\xE8" + struct.pack("<i", INVOKER - (at + len(code) + 5)) + b"\x83\xC4\x08"
        self.emu.mem_write(at, bytes(code + b"\xC3"))
        self.emu.reg_write(ctb.UC_X86_REG_EIP, at)

    def cooked_of(self, recipe):
        """The cooked inventory of a recipe: its profile copy's kit's slot-7 gun and slot-8 stack; the
        copy's kit slot words kept in `kits`."""
        copy, kit = self.read(recipe), self.read(recipe + 4, 1)
        words = copy + KIT_SLOTS + KIT_STRIDE * kit
        self.kits = [(self.read(words + 4 * s, 2), self.read(words + 4 * s + 2, 2)) for s in range(23)]
        dict_of = lambda item: self.read(copy + ITEMS + ITEM * item + 4, 2)
        inventory = self.allocate(0x200)
        gun = self.gun(dict_of(self.kits[SLOT7][0]))
        self.put(inventory, SLOT7, gun + 0x10)
        self.put(inventory, SLOT8, self.stack(dict_of(self.kits[SLOT8][0]), 240))
        self.word(inventory + 0xD0, 1)
        self.made.append(gun)
        return inventory

    def entry(self, dict_id, clip=None):
        """A dictionary entry (its dict id at +0); an ammunition's config: parameters/clip_size and
        required_bags (entry +114h its config, +108h the root)."""
        entry = self.allocate(0x120)
        self.emu.mem_write(entry, struct.pack("<H", dict_id))
        if clip:
            config, holder = self.allocate(0x200), self.allocate(0x110)
            data = ctb.bcw.dump({"parameters": {"clip_size": clip, "required_bags": 1}})
            self.emu.mem_write(config, ctb.research.loaded(data, config))
            self.word(holder + 0x108, config)
            self.word(entry + 0x114, holder)
        return entry

    def gun(self, dict_id, loaded=0):
        """A client weapon (its inventory item at +10h, a weapon's kind): one ammunition, in slot 8."""
        gun = self.allocate(0x1820)
        self.word(gun, WEAPON_VTABLE)
        item = gun + 0x10
        self.word(item, self.item_vtable)
        self.word(item + 0xD0, 1)
        self.word(item + 0x24C, 2)
        self.word(item + 0x25C, self.entry(dict_id))
        self.emu.mem_write(item + 0x260, struct.pack("<f", 1.0))
        slots = self.allocate(0x20)
        self.word(slots, SLOT8)
        self.word(gun + 0x5AC, slots)
        self.emu.mem_write(gun + 0x5B0, bytes([1, 0]))
        self.emu.mem_write(gun + 0x5E4, bytes([CAPACITY, loaded]))
        self.emu.mem_write(gun + 0x5E9, b"\1")
        self.emu.mem_write(gun + 0x5F0, bytes([1, 0, 0, 0, 0]))
        return gun

    def stack(self, dict_id, count):
        item = self.allocate(0x280)
        self.word(item, self.item_vtable)
        self.word(item + 0xD0, 1)
        self.word(item + 0x25C, self.entry(dict_id, clip=CAPACITY))
        self.emu.mem_write(item + 0x260, struct.pack("<H", count))
        return item

    def put(self, inventory, slot, item):
        self.word(inventory + 0x10C + 4 * slot, item)
        self.word(item + 0x250, inventory)
        self.word(item + 0x254, slot)

    def slot(self, inventory, slot):
        return self.read(inventory + 0x10C + 4 * slot)

    def racer(self, player, place, game_world, registry, time):
        """`player` of `place` armed as the server arms an Arms Race profile (ladder()'s items: gun n
        item n, dict 1000 + n; ammunition items 15..18, dict 2000..2003): a constructed profile whose
        kit 0 has the first gun in slot 7 and its 90 rounds in slot 8, the rest empty; that gun in
        hand (registry id 6 x place), its stack bound."""
        profile = self.allocate(PROFILE_SIZE + 0x100)
        self.call(PROFILE_CTOR, regs={ctb.UC_X86_REG_ECX: profile})
        self.emu.mem_write(profile + 0x57, b"\x03")
        for kit in range(3):
            for slot in range(23):
                word = (0, 1) if (kit, slot) == (0, SLOT7) else (15, OWN_ROUNDS) if (kit, slot) == (0, SLOT8) \
                    else (0xFFFF, 0)
                self.emu.mem_write(profile + KIT_SLOTS + KIT_STRIDE * kit + 4 * slot, struct.pack("<HH", *word))
        for item in range(19):
            self.emu.mem_write(profile + ITEMS + ITEM * item + 4, struct.pack("<H", 1000 + item if item < 15
                                                                            else 2000 + item - 15))
        inventory, own = self.allocate(0x200), self.gun(1000, loaded=CAPACITY)
        ammo = self.stack(2000, OWN_ROUNDS)
        self.put(inventory, SLOT7, own + 0x10)
        self.put(inventory, SLOT8, ammo)
        self.word(inventory + 0x170, 23)
        self.word(inventory + 0x174, player + 0x108)
        self.word(player + 0x108, self.holder_vtable)
        self.emu.mem_write(own + 0xC, bytes([6 * place]))
        self.word(own + 4, ctb.CORE)
        self.word(own + 8, player)
        self.word(own + 0x538, ammo)
        self.word(registry + 4 * 6 * place, own)
        self.emu.mem_write(player + 0x114, bytes([place, 0]))
        for at, value in ((0x10C, inventory), (0x6B8, profile), (0xF474, game_world), (0xD0, 3), (0x128, own),
                          (0x12C, own), (0x324, time), (0x328, 1000)):
            self.word(player + at, value)
        return inventory, own, ammo

    def lohook(self, site, after, regs, stack=()):
        eip, _ = self.span(site, after, regs, stack)
        assert eip == after, (hex(site), hex(eip))

    def save(self, player):
        """The record base_player::serialize writes first (pickup.save, the native byte writer)."""
        self.written = bytearray()
        self.lohook(SAVE_SITE, SAVE_AFTER, {ctb.UC_X86_REG_EBX: player, ctb.UC_X86_REG_ESI: 0x5A5A0000})
        return bytes(self.written)

    def load(self, player, data):
        """The record base_player::deserialize reads first (pickup.load), the reader's begin, cursor, size."""
        at, reader = self.allocate(0x40), self.allocate(0x10)
        self.emu.mem_write(at, data)
        for off, value in ((0, at), (4, at), (8, len(data))):
            self.word(reader + off, value)
        self.weapon_calls = []
        self.lohook(LOAD_SITE, LOAD_AFTER, {ctb.UC_X86_REG_EBX: player, ctb.UC_X86_REG_ESI: reader})

    def rungs(self, progress):
        """The rule's state read through slot 16 (the snapshot's rules loop), each place's ladder
        kills `progress[place]` (30 the battery)."""
        data = bytes(progress) + b"\0" + struct.pack("<H", 21)
        source = self.allocate(0x40)
        self.emu.mem_write(source, data)
        self.word(ctb.research.FAKE + 0xB7EE4, source)
        self.word(ctb.research.FAKE + 0xB7EEC, source + len(data))
        eip, _ = self.span(0x2D2B1A, 0x2D2B5F, {ctb.UC_X86_REG_EBP: ctb.CORE, ctb.UC_X86_REG_EBX: ctb.research.FAKE},
                           [0] * 0x21 + [0x7E57])
        assert eip == 0x2D2B5F, hex(eip)

    def kill(self, killer, victim, gun, time, *, headshot=False):
        """generate_killed_event of `victim` (its site, after the enqueue) by a bullet of `gun`."""
        bullet = self.allocate(0x100)
        self.word(bullet + 0xC, gun + 0x10)
        self.word(bullet + 0x40, self.allocate(0x40))
        frame = [0] * 0x18
        frame[0x44 // 4], frame[0x48 // 4] = time, self.read(killer + 0x114, 1)
        # generate_killed_event keeps the bullet in EBP and reuses its argument at 0x2DA30F.
        frame[0x54 // 4] = (bullet & ~0xff) | int(headshot)
        self.lohook(KILLED, KILLED_PAST, {ctb.UC_X86_REG_ESI: victim, ctb.UC_X86_REG_EBP: bullet}, frame)

    def tick(self, player):
        if player not in self.quiet:
            self.quiet.add(player)
            quiet_player.quiet(self.emu, player, self.allocate(quiet_player.SIZE))
        self.emu.mem_write(player + SELECT, b"\0")
        self.lohook(PLAYER_TICK, quiet_player.tick_goes_on(self.emu, player), {ctb.UC_X86_REG_ECX: player},
                    [0, self.read(player + 0x324)])

    def active(self, player, ready):
        """The game's tick_active_object of `player` (run whole), the gun in hands ready to be put away
        or still holstering: the weapon's calls it made."""
        self.ready, self.weapon_calls, self.calls = ready, [], []
        self.call(TICK_ACTIVE, args=(0x1234,), regs={ctb.UC_X86_REG_EAX: player})
        return self.weapon_calls + [c for c in self.calls if c[0] == "forget"]

    def remove(self, player):
        """base_player::remove(1) of the respawn (its entry, pickup.remove), then what it does after:
        nothing in hands (0x2DA7FF, 0x2DA81E)."""
        self.weapon_calls, self.calls = [], []
        self.lohook(REMOVE_SITE, REMOVE_AFTER, {ctb.UC_X86_REG_ECX: player}, [0xDEADBEEF, 1])
        self.word(player + 0x128, 0)
        self.word(player + 0x12C, 0)

    def spawn(self, player, time):
        """The spawn's base_player::initialize from its kit's setup on (arms_race.spawn_gun 0x2DADC0)
        to its end (0x2DAE52), run whole: the gun in slot 7 taken in hand by the game's own code."""
        self.word(player + 0x324, time)
        self.word(player + 0x328, time)
        self.weapon_calls = []
        self.lohook(SPAWN_GUN, SPAWN_DONE, {ctb.UC_X86_REG_ESI: player, ctb.UC_X86_REG_EBX: 0})


def record(slot7=None, pending=None, wear7=1.0):
    """weapon_pickup::Record::encode (version 8) of a ladder pick in slot 7 and a ladder pickup
    waiting for its switch into slot 7: (taken ms, the ladder's gun), (taken ms, the ladder's gun,
    the picker's place)."""
    out = bytearray(29)
    out[0] = 8
    if slot7:
        taken, gun = slot7
        out[2] = (gun + 1) | 3 << 5
        out[3:7] = struct.pack("<I", taken)
        out[20:24] = struct.pack("<f", wear7)
    if pending:
        taken, gun, place = pending
        out[12] = 1 | place << 2
        out[13] = (gun + 1) | 3 << 5
        out[14:18] = struct.pack("<I", taken)
    return bytes(out)


def first_snapshot(run, place, pick, progress, check):
    """Run the network load hook with the kit prepared and no active places, before deserialize sets them."""
    import check_world_check_026g as worlds
    now = 90_000
    sections = worlds.sections(now)
    # Three respawn points, the FFA spawn history, Arms Race progress, then KD statistics.
    sections[4] = (sections[4][:27] + b"\xff" * 40 + bytes(progress) + struct.pack("<BH", 0, 21)
                   + sections[4][-102:])
    player = bytearray(worlds.player())
    player[2:2 + len(pick)] = pick
    state = worlds.state(worlds.body([(place, player, None)], sections), now)
    core = ctb.CORE
    run.word(CLIENT + 0x1F1C40, core - 0x1F8)
    # Add the respawn rule to the mode and time rules already in this fixture.
    rules = run.read(core + ctb.research.RULES)
    table, respawn = run.allocate(12), run.allocate(0x200)
    run.word(respawn, 0xA06D1C)
    run.word(respawn + 0x19C, 3)
    run.emu.mem_write(table, bytes(run.emu.mem_read(rules, 8)) + struct.pack("<I", respawn))
    run.word(core + ctb.research.RULES, table)
    run.word(core + ctb.research.RULES + 4, table + 12)
    active = run.read(core + ctb.research.ACTIVE_PLACES)
    run.word(core + ctb.research.ACTIVE_PLACES, 0)
    at, frame = run.allocate(len(state)), ctb.STACK + 0x8000
    run.emu.mem_write(at, state)
    for offset, value in ((-0x24, 0), (-0x20, at), (-0x1C, 0xF000), (-0x18, len(state))):
        run.word(frame + offset, value)
    stop = run.emu.hook_add(ctb.UC_HOOK_CODE, lambda emu, *_: emu.emu_stop(),
                            begin=worlds.EPILOGUE, end=worlds.EPILOGUE)
    eip, _ = run.span(worlds.UNPACKED_SITE, worlds.LOAD,
                      {ctb.UC_X86_REG_EDI: CLIENT, ctb.UC_X86_REG_ESI: at, ctb.UC_X86_REG_EDX: len(state),
                       ctb.UC_X86_REG_ECX: core, ctb.UC_X86_REG_EBP: frame}, [core, frame - 0x14, 1, 8])
    run.emu.hook_del(stop)
    check("a first snapshot with an advanced gun reaches deserialize using its holder's prepared kit",
          eip == worlds.LOAD and len(run.registered_clips) == 14, hex(eip))
    run.word(core + ctb.research.ACTIVE_PLACES, active)


def gun_cases(run, players, registry, time_rule, check):
    """The rung's gun through patch 85's machinery, in the world of the battery's case."""
    engine = run.read(0x1F1D310)
    client_game = run.read(engine + 0x2D0)
    game_world = client_game + 0x18
    run.word(client_game + 0x53AC, CLIENT)
    run.word(client_game + 0x53A4, 0xD1C7)
    run.word(ctb.CORE - 0x1F8 + 0x130, 0x5BA7)
    run.word(ctb.CORE - 0x1F8 + 0x19238, run.clips)
    killer, victim, zero, loaded, last = players[6], players[7], players[10], players[8], players[9]
    progress = [0] * 20
    progress[8], progress[9] = 8, 29          # gun 4; gun 14 one kill made
    progress[11] = 2                          # gun 1 (the rollback across a respawn, last)
    run.rungs(progress)
    # The match's clock (a kill counts in play): the timelimit rule among the core's rules, after the state's read.
    rules = run.allocate(8)
    run.word(rules, run.read(run.read(ctb.CORE + ctb.research.RULES)))
    run.word(rules + 4, time_rule)
    run.word(ctb.CORE + ctb.research.RULES, rules)
    run.word(ctb.CORE + ctb.research.RULES + 4, rules + 8)
    inventory, own, own_ammo = run.racer(killer, 6, game_world, registry, 61_000)
    run.racer(victim, 7, game_world, registry, 61_000)

    queries = len(run.queries)
    run.kill(killer, victim, own, 61_000)
    run.tick(killer)
    check("the first kill keeps the starting gun", len(run.queries) == queries and run.read(killer + HELD) == own)
    # The second kill, a headshot this time, advances the rung; the next tick starts the switch.
    run.kill(killer, victim, own, 62_000, headshot=True)
    queries = len(run.queries)
    run.tick(killer)
    copy = run.made[-1] if run.made else 0
    kit = getattr(run, "kits", [])
    check("a kill's tick: the ladder's gun 1 cooked from the killer's own profile (one query; its kit holds only "
          "that gun's item in slot 7 and its ammunition's in slot 8)", len(run.queries) == queries + 1 and
          kit[SLOT7] == (1, 1) and kit[SLOT8] == (16, OWN_ROUNDS) and
          all(word[0] == 0xFFFF for n, word in enumerate(kit) if n not in (SLOT7, SLOT8)), str(kit[SLOT7:SLOT8 + 1]))
    entry = run.registered_clips.get(copy)
    check("the new gun's clip has a usable ID before selection and the starter clip keeps its ID",
          entry is not None and run.read(entry + 8) == 1 and run.read(run.clip_ids + 4) == entry
          and run.read(run.clip_ids) == run.initial_clip)
    pending_id = reserved(6, "pending")
    check("... registered under the killer's pending id and made his pending object, the switch looked at now "
          "(+33Eh), the gun in hands still his own", run.read(killer + PENDING) == copy and
          run.read(killer + HELD) == own and run.read(registry + 4 * pending_id) == copy and
          run.read(copy + 0xC, 1) == pending_id and run.read(killer + SELECT, 1) == 1)
    saved = run.save(killer)
    check("... the record's pending pickup is the ladder's gun 1 (kit bits 3) into slot 7, nothing picked yet",
          saved == record(pending=(61_000, 1, 6)), saved.hex())
    calls = run.active(killer, ready=False)
    check("tick_active_object with the gun in hands not ready to be put away: nothing put away, the ladder's gun "
          "still pending", calls == [] and run.read(killer + PENDING) == copy and run.read(killer + HELD) == own,
          str(calls))
    calls = run.active(killer, ready=True)
    want = [("deactivate", own, 1), ("set_user", copy, killer), ("initialize", copy, 0), ("activate", copy, 1),
            ("forget", own)]
    check("... ready: the game's switch puts the own gun away and draws the ladder's (deactivate(1), "
          "set_user, initialize, activate(1), forget_active_object), in slot 7 under slot 7's reserved id",
          [c[:3] for c in calls] == want and run.slot(inventory, SLOT7) == copy + 0x10 and run.read(killer + HELD) == copy and
          run.read(killer + PENDING) == copy and run.read(registry + 4 * reserved(6, 7)) == copy and
          run.read(registry + 4 * pending_id) == 0 and run.read(registry + 4 * 36) == own, str(calls))
    stack = run.slot(inventory, SLOT8)
    check("... its stack in slot 8 (the own one parked in the cooked inventory) holds the kit's 3 bags in its "
          "rounds, the full magazine inside (90 less 30)", stack != own_ammo and
          run.read(stack + 0x260, 2) == OWN_ROUNDS - CAPACITY and run.read(copy + 0x5E5, 1) == CAPACITY,
          f"{run.read(stack + 0x260, 2)} rounds")
    saved = run.save(killer)
    check("... the record saved with the pick: slot 7 the ladder's gun 1, nothing pending",
          saved == record(slot7=(61_000, 1)), saved.hex())
    queries = len(run.queries)
    run.tick(killer)
    check("the next tick: the rung's gun in slot 7, nothing started", len(run.queries) == queries and
          run.read(killer + PENDING) == copy and run.save(killer) == saved)
    run.kill(killer, victim, copy, 63_000)
    run.tick(killer)
    check("the third kill, using the newly drawn gun, keeps it in hand",
          run.read(killer + HELD) == copy and run.save(killer) == saved and len(run.queries) == queries)

    # At a respawn: the removal lets the pick go, the spawn takes the rung's gun in hand as the kit's own.
    run.remove(killer)
    check("the respawn's removal: the own gun back in slot 7, the ladder's gun let go, the record empty",
          run.slot(inventory, SLOT7) == own + 0x10 and run.slot(inventory, SLOT8) == own_ammo and
          run.save(killer) == record() and run.read(registry + 4 * reserved(6, 7)) == 0)
    queries = len(run.queries)
    run.spawn(killer, 70_000)
    loaded_at_spawn = [c for c in run.weapon_calls if c[0] == "initialize"]
    check("the spawn (base_player::initialize from 0x2DADC0, run whole): the rung's gun taken in hand by the "
          "game's own code (inventory::action, set_user, initialize, activate), the copy let go re-used (no "
          "cook)", len(run.queries) == queries and run.read(killer + HELD) == copy and
          run.read(killer + PENDING) == copy and run.slot(inventory, SLOT7) == copy + 0x10 and
          [c[:2] for c in run.weapon_calls] == [("set_user", copy), ("initialize", copy), ("activate", copy)],
          str(run.weapon_calls))
    check("... its magazine loaded by its own initialize (+5F4h) from a stack of the kit's 3 bags (90 rounds)",
          loaded_at_spawn == [("initialize", copy, 1, OWN_ROUNDS)] and
          run.read(run.slot(inventory, SLOT8) + 0x260, 2) == OWN_ROUNDS - CAPACITY, str(loaded_at_spawn))
    saved = run.save(killer)
    check("... the record: the pick at the spawn's time", saved == record(slot7=(70_000, 1)), saved.hex())
    _, zero_own, _ = run.racer(zero, 10, game_world, registry, 70_000)
    run.remove(zero)
    run.spawn(zero, 70_000)
    check("a spawn on the first gun's rung: the kit's own gun in hand, nothing cooked or installed",
          run.read(zero + HELD) == zero_own and len(run.queries) == queries and run.save(zero) == record())

    # After a world load: a late joiner's record names gun 3 picked and gun 4 pending (no copy here).
    _, loaded_own, _ = run.racer(loaded, 8, game_world, registry, 80_000)
    loaded_inventory = run.read(loaded + 0x10C)
    queries = len(run.queries)
    run.load(loaded, record(slot7=(75_000, 3), pending=(79_000, 4, 8)))
    gun3 = run.slot(loaded_inventory, SLOT7) - 0x10
    gun4 = run.read(registry + 4 * reserved(8, "pending"))
    check("a world's record (a late joiner's: no copy) naming the ladder's gun 3 picked and gun 4 pending: both "
          "cooked in the load's wait, gun 3 installed with no weapon call, gun 4 registered under the pending id",
          len(run.queries) == queries + 3 and gun3 in run.registered_clips and gun4 in run.registered_clips
          and run.weapon_calls == [] and
          run.slot(loaded_inventory, SLOT7) == gun3 + 0x10 and run.read(registry + 4 * reserved(8, 7)) == gun3 and
          run.read(registry + 4 * reserved(8, "pending")) == gun4 and run.read(gun3 + 8) == 0, str(run.weapon_calls))
    # The reader: held and pending from the state's ids (its set_user of the held one).
    run.word(loaded + HELD, gun3)
    run.word(loaded + PENDING, gun4)
    run.word(gun3 + 8, loaded)
    queries = len(run.queries)
    run.tick(loaded)
    check("... its tick starts nothing more (a switch under way)", len(run.queries) == queries and
          run.read(loaded + PENDING) == gun4)
    calls = run.active(loaded, ready=True)
    check("... and the game's switch finishes it: gun 3 put away and let go, gun 4 drawn in slot 7",
          [c[:2] for c in calls] == [("deactivate", gun3), ("set_user", gun4), ("initialize", gun4),
                                     ("activate", gun4), ("forget", gun3)] and
          run.slot(loaded_inventory, SLOT7) == gun4 + 0x10 and run.save(loaded) == record(slot7=(79_000, 4)),
          str(calls))
    check("... the own gun hidden throughout (its id and entry kept)", run.read(registry + 4 * 48) == loaded_own)

    # Against the battery rung: the last gun's second kill puts the place on the battery.
    run.racer(last, 9, game_world, registry, 90_000)
    last_inventory = run.read(last + 0x10C)
    first_snapshot(run, 9, record(slot7=(85_000, 14)), progress, check)
    run.load(last, record(slot7=(85_000, 14)))
    gun14 = run.slot(last_inventory, SLOT7) - 0x10
    run.word(last + HELD, gun14)
    run.word(last + PENDING, gun14)
    run.word(gun14 + 8, last)
    run.kill(last, victim, gun14, 90_000)
    queries = len(run.queries)
    run.tick(last)
    battery = run.read(registry + 4 * (FIRST_BATTERY + 9))
    check("the last gun's second kill: the place on the battery, whose tick makes the battery pending (the switch "
          "looked at) and starts no gun switch; the ladder's gun 14 stays in slot 7",
          run.read(last + PENDING) == battery and run.read(last + SELECT, 1) == 1 and len(run.queries) == queries
          and run.slot(last_inventory, SLOT7) == gun14 + 0x10 and run.save(last) == record(slot7=(85_000, 14)))
    check("the log says each step", any("arms race: the rung's gun (the gun in hands holstering)" in line
                                         for line in run.lines) and
          any("arms race: installed at the spawn" in line for line in run.lines), "\n".join(run.lines[-12:]))

    # A rollback across a respawn that took back the copy its removal let go (the live 0x648efcd0 at
    # 190700 ms): the world it loads has that copy in those hands (its animation tree names it), so
    # the reinstall takes that copy and no other idle copy of the same gun.
    rejoined = players[11]
    rejoined_inventory, rejoined_own, _ = run.racer(rejoined, 11, game_world, registry, 71_000)
    run.remove(rejoined)
    run.spawn(rejoined, 71_000)
    second = run.slot(rejoined_inventory, SLOT7) - 0x10
    run.remove(rejoined)
    run.spawn(rejoined, 72_000)
    check("a second copy of the ladder's gun 1, cooked for another place's spawn while the first is in "
          "hands, and taken back at its next spawn", second not in (copy, -0x10) and
          run.slot(rejoined_inventory, SLOT7) == second + 0x10 and run.save(rejoined) == record(slot7=(72_000, 1)))
    run.load(killer, record())
    check("... a rollback to before the killer's spawn gives the first copy back to its drop (idle, cooked "
          "first)", run.slot(inventory, SLOT7) == own + 0x10)
    run.load(rejoined, record(slot7=(71_000, 1)))
    check("... and the rollback to before the second spawn reinstalls the copy that first spawn's pick had, "
          "not the other idle copy of the gun", run.slot(rejoined_inventory, SLOT7) == second + 0x10,
          f"{run.slot(rejoined_inventory, SLOT7) - 0x10:#x}, {second:#x} wanted, {copy:#x} the other")
    extra = players[12]
    extra_inventory, _, _ = run.racer(extra, 12, game_world, registry, 75_000)
    hands_cases(run, check, registry, killer, inventory, rejoined, rejoined_inventory, rejoined_own, copy, second,
                (extra, extra_inventory))


# ---- the hands' animation tree after a load from this game's own history (pickup.animation_restored) ----

def core_of(run, gun, user):
    """A client weapon's core (+278h), as its drivers read it: +4Ch its user."""
    core = run.read(gun + 0x278)
    if not core:
        core = run.allocate(0x200)
        run.word(gun + 0x278, core)
    run.word(core + 0x4C, user)
    return core


def animation_tree(run, player, hands, holders=((None, 0), (None, 1))):
    """A player's mixing tree as capture_state keeps it, its hands bound to the copy `hands` then held
    (`hands` 0: a hands holder bound to nothing): its holders (by default the player, role 0, and the
    hands, role 1) and its nodes: the player's pose, the hands' pose (+30h), the drivers of weight
    roles 1 (the look: the core's user), 2 (the gun's recoil), 4 (a part of its core) and of time role 1
    (the gun's shake), each bound as the gun's own vtable binds it. {tree, nodes}."""
    tree = run.allocate(0x40)
    table = run.allocate(len(holders) * 0x88)
    run.word(tree, 1)
    run.word(tree + 0x18, table)
    run.word(tree + 0x24, len(holders))
    for i, (_, role) in enumerate(holders):
        run.word(table + 0x88 * i + 0x80, player if role == 0 else hands)
        run.emu.mem_write(table + 0x88 * i + 0x84, bytes([role, 0, 0, 0]))
    core = core_of(run, hands, player) if hands else 0
    nodes, previous = [], tree + 4
    for posed_role, weight, time in ((0, 0xFF, 0xFF), (1, 0xFF, 0xFF), (0, 1, 0xFF), (0, 2, 0xFF), (0, 4, 0xFF),
                                     (0, 0xFF, 1)):
        node = run.allocate(0x60)
        run.word(node, 0xA23EEC)
        run.word(node + 0x30, player if posed_role == 0 else hands)
        bound = {1: (player, LOOK_DRIVER), 2: (hands, RECOIL_DRIVER), 4: (core + 0x18 * 4, CORE_DRIVER)}
        if weight in bound and hands:
            run.word(node + 8, bound[weight][0])
            run.word(node + 0xC, bound[weight][1])
        if time == 1 and hands:
            run.word(node + 0x10, hands)
            run.word(node + 0x14, SHAKE_DRIVER)
        run.emu.mem_write(node + 0x5D, bytes([posed_role, weight, time]))
        run.word(previous, node)
        previous = node + 0x34
        nodes.append(node)
    run.word(player + TREE, tree)
    return {"tree": tree, "nodes": nodes}


def tree_bytes(run, player):
    """Every byte of the player's tree, its holders and its nodes (to see that nothing was written)."""
    tree = run.read(player + TREE)
    holders, count = run.read(tree + 0x18), run.read(tree + 0x24)
    out, node = bytes(run.emu.mem_read(tree, 0x40) + run.emu.mem_read(holders, 0x88 * count)), run.read(tree + 4)
    while node:
        out += bytes(run.emu.mem_read(node, 0x60))
        node = run.read(node + 0x34)
    return out


def driver(run, held, function, role):
    """What the held weapon's own vtable gives a node's driver of `role` (base_player's resolvers)."""
    if role == 0:
        return (0, 0)
    out = run.allocate(8)
    run.call(function, args=(out, role - 1), regs={ctb.UC_X86_REG_ECX: held})
    return (run.read(out), run.read(out + 4))


def hands_bound(run, player):
    """The invariant the engine's animation relies on, as resolve_links makes it for a world: every
    holder and pose of the hands' role is the held object, every driver what the held object's vtable
    gives for its role, and the game's own lookup (find_object_holder) finds the held object's holder."""
    tree, held = run.read(player + TREE), run.read(player + HELD)
    holders, count = run.read(tree + 0x18), run.read(tree + 0x24)
    ok = all(run.read(holders + 0x88 * i + 0x80) == held for i in range(count)
             if run.read(holders + 0x88 * i + 0x84, 1))
    node = run.read(tree + 4)
    while node:
        posed, weight, time = run.read(node + 0x5D, 1), run.read(node + 0x5E, 1), run.read(node + 0x5F, 1)
        ok &= not posed or run.read(node + 0x30) == held
        ok &= weight == 0xFF or (run.read(node + 8), run.read(node + 0xC)) == driver(run, held, WEIGHT_DRIVERS, weight)
        ok &= time == 0xFF or (run.read(node + 0x10), run.read(node + 0x14)) == driver(run, held, TIME_DRIVERS, time)
        node = run.read(node + 0x34)
    end = holders + 0x88 * count
    cell = run.allocate(4)
    run.word(cell, held)
    found, _ = run.call(FIND_HOLDER, regs={ctb.UC_X86_REG_ECX: holders, ctb.UC_X86_REG_ESI: end,
                                           ctb.UC_X86_REG_EDI: cell})
    return ok and found != end


def restored(run, player, resolves=0):
    """base_player::deserialize past deserialize_state: pickup.animation_restored with its frame's fifth
    argument (1: a world read from the network, which resolve_links binds). False: the game stopped."""
    frame = run.allocate(0x40)
    run.word(frame + 0x18, resolves)
    try:
        eip, _ = run.span(RESTORED_SITE, RESTORED_AFTER, {ctb.UC_X86_REG_EBX: player, ctb.UC_X86_REG_EBP: frame})
    except Exception:
        return False
    return eip == RESTORED_AFTER


def read_held(run, player, registry, held_id):
    """The native reader's held object (0x2DB626..0x2DB654): the registry's entry for the id the state
    saved, set_user'd (0x2DB675); its core's user the player."""
    gun = run.read(registry + 4 * held_id)
    run.word(player + HELD, gun)
    run.word(player + PENDING, gun)
    if gun:
        run.word(gun + 8, player)
        run.emu.mem_write(gun + 0xD, b"\1")       # animated (activate's; 0x2D9034 tests it)
        core_of(run, gun, player)
    return gun


def hands_cases(run, check, registry, killer, inventory, rejoined, rejoined_inventory, rejoined_own, copy, second,
                extra):
    """After every rollback that has an object in hands, the held object is its tree's, whichever copy
    the load installed."""
    killer_pick, rejoined_pick = reserved(6, 7), reserved(11, 7)
    # (b) A third pick of one copy within the history's reach: the oldest is no longer remembered. The
    # killer's copy (cooked first) is in his hands while place 11's respawns take back its own, then
    # idle again when place 11's rollback looks for one.
    run.load(killer, record(slot7=(70_000, 1)))
    check("(the killer's rollback takes back the copy his pick had)", read_held(run, killer, registry, killer_pick) == copy)
    run.remove(rejoined)
    run.spawn(rejoined, 73_000)
    run.remove(rejoined)
    run.spawn(rejoined, 74_000)
    run.load(killer, record())
    read_held(run, killer, registry, 6 * 6)
    run.load(rejoined, record(slot7=(71_000, 1)))
    gun = read_held(run, rejoined, registry, rejoined_pick)
    animation_tree(run, rejoined, second)
    unbound = not hands_bound(run, rejoined)
    stopped = not restored(run, rejoined)
    check("a copy's third pick in reach: the rollback naming its first gets another copy (the oldest pick "
          "is not remembered), and its tree, which names the copy then in hands, is bound to it: holders, "
          "poses and the drivers of weight roles 1 (the core's user), 2 and 4 (a part of its core) and of "
          "time role 1 as the held gun's own vtable gives them",
          gun not in (second, 0) and unbound and not stopped and hands_bound(run, rejoined), f"{gun:#x}, {second:#x}")
    taken = gun                                   # the other copy, now in place 11's hands

    # (a) A handover read in the wrong order: place 6 (read first) held `taken` at the restored time; it
    # is in place 11's hands now (read after), so place 6's load cannot have it and installs another.
    run.load(killer, record(slot7=(70_000, 1)))
    gun = read_held(run, killer, registry, killer_pick)
    animation_tree(run, killer, taken)
    unbound = not hands_bound(run, killer)
    bound_first = restored(run, killer) and hands_bound(run, killer)
    run.load(rejoined, record())
    own = read_held(run, rejoined, registry, 6 * 11)
    animation_tree(run, rejoined, own)
    before = tree_bytes(run, rejoined)
    check("a handover read in place order: the first place's exact copy is still the later place's, it "
          "gets another and its tree is bound to it; the later place's own gun back, its tree untouched",
          gun not in (taken, 0) and unbound and bound_first and own == rejoined_own and restored(run, rejoined)
          and tree_bytes(run, rejoined) == before and hands_bound(run, rejoined), f"{gun:#x}, {taken:#x}")

    # A hands holder bound to nothing (an earlier load's refused install) while a gun is held.
    animation_tree(run, killer, 0)
    check("a hands holder of 0 with a gun held: bound to it", restored(run, killer) and hands_bound(run, killer))

    # (c) No idle copy of the gun: a fresh one is cooked in the load and bound.
    run.remove(rejoined)
    run.spawn(rejoined, 75_000)
    other, other_inventory = extra
    queries = len(run.queries)
    run.load(other, record(slot7=(75_000, 1)))
    fresh = read_held(run, other, registry, reserved(12, 7))
    animation_tree(run, other, second)
    check("no idle copy of the gun: the load cooks a fresh one, and its tree is bound to it",
          len(run.queries) == queries + 1 and fresh not in (copy, second, 0) and restored(run, other)
          and hands_bound(run, other), f"{fresh:#x}")

    # A refused reinstall: a record that does not decode is read as empty, the pick is given back, its
    # reserved entry emptied, and the reader's held id (the pick's) names nothing. The game goes on out
    # of step until a resync, the tree as restored (no write: the hands' transform skips an empty hand).
    run.load(other, b"\x63" + bytes(28))
    empty = read_held(run, other, registry, reserved(12, 7))
    animation_tree(run, other, fresh)
    before = tree_bytes(run, other)
    lines = len(run.lines)
    check("a reinstall refused (a record that does not decode): nothing in hands, the game goes on, the tree "
          "left as restored, the log says so",
          empty == 0 and restored(run, other) and tree_bytes(run, other) == before
          and any("which hold nothing" in line for line in run.lines[lines:]))

    # A world read from the network: resolve_links binds its tree (its fifth argument 1); nothing here.
    run.load(other, record(slot7=(75_000, 1)))
    read_held(run, other, registry, reserved(12, 7))
    animation_tree(run, other, second)
    before = tree_bytes(run, other)
    check("a world from the network: its tree left to resolve_links",
          restored(run, other, resolves=1) and tree_bytes(run, other) == before)

    # The drivers' getters (vtable +8Ch, +90h) are only the weapon's and the weapon core's in the exe.
    getters = [at for at in range(0x9E0000, 0xA80000, 4) if run.read(at) in (WEIGHT_DRIVERS, TIME_DRIVERS)]
    check("the exe's vtables with the drivers' getters are the client weapon's and the weapon core's only",
          getters == [0xA04174 + 0x8C, 0xA04174 + 0x90, 0xA11094 + 0x8C, 0xA11094 + 0x90],
          " ".join(f"{at:#x}" for at in getters))

    # A held object of another class (a battery) and an unbound tree: no driver of its called, no stop.
    battery = run.allocate(0x200)
    run.word(battery, 0xA042AC)
    run.emu.mem_write(battery + 0xD, b"\1")
    run.word(other + HELD, battery)
    animation_tree(run, other, second)
    before = tree_bytes(run, other)
    lines = len(run.lines)
    check("a held battery and a tree naming a gun: left as restored (no driver called), the game goes on",
          restored(run, other) and tree_bytes(run, other) == before
          and any("no gun: left as restored" in line for line in run.lines[lines:]))

    # No holder of the hands for a held gun: while it is animated, its transform would be written past
    # the holders. A state a load of this game's own never makes (its held id names nothing when its
    # tree has no hands): the game stops and says why; not animated, nothing is written: it goes on.
    read_held(run, other, registry, reserved(12, 7))
    animation_tree(run, other, second, holders=((None, 0),))
    gun = run.read(other + HELD)
    run.emu.mem_write(gun + 0xD, b"\0")
    lines = len(run.lines)
    check("a restored tree with no holder for a held gun not animated: the game goes on, the log says so",
          restored(run, other) and any("not animated" in line for line in run.lines[lines:]))
    run.emu.mem_write(gun + 0xD, b"\1")
    lines = len(run.lines)
    check("... animated: the game stops before the write, the log says why",
          not restored(run, other) and any("stopped before its transform" in line for line in run.lines[lines:]))

if __name__ == "__main__":
    main()
