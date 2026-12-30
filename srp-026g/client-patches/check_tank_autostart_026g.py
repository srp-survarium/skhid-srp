#!/usr/bin/env python3
"""Run patch 252 (the oxygen tank switched on at a spawn: rust/patches/src/tank_autostart.rs at the
input builder's end and game_world::on_deactivate; docs/notes/tank-autostart.md) in the default build
on made-up game objects, beside the original.

    python check_tank_autostart_026g.py <original survarium.exe>

Requires Python `unicorn`. check_hud_options_026g.py's harness (the console variables registered by
on_configs_loaded's start, 0x1EA210, patch 83's `srp_tank_autostart` among them, set as a user.cfg
line sets it: its cc_bool's byte) with check_item_hotkeys_026g.py's made-up game world, local player
and kits. The game's own code runs: process_first_person_mode (0x241250 to its `ret 8`) on a handler
whose game world's network client's local player (alive +33Ch, its life's spawn time +328h) holds a
kit, the oxygen pack on the back (oxygen_tank's vtable 0xA1C874, on +268h, air +26Ch), which has no
quick slot (patch 254):

- the setting off: the original's mask, also at a new life;
- on: the first input of a life with the tank off and air left is the original's mask with the tank's
  command (bit 29, no quick bit), also over a key the player holds (forward); every
  input after it the same while the tank reads off; none once it reads on, nor after it is off again in
  that life, nor after a death and the same life again (a rollback, a loaded world); a new life (another
  spawn time) presses again;
- a life whose tank is on or empty, a kit with no tank, a replay's network client
  (replay_network_client's vtable 0x9FF344): the original's mask;
- game_world::on_deactivate (0x1F9520 to past its lohook, the other patches' hooks there, then this
  one, order 5): the same spawn time in the next match presses again;
- "Use oxygen tank" (57h) down or held: the tank's command, in a kit with no container or a full one;
  released, a kit with no tank: nothing;
- every run keeps the builder's registers and stack.
"""
import struct
import sys

from unicorn import UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_ECX, UC_X86_REG_EDI

import patch_026g as base
import check_hide_ui_026g as hide
import check_blackout_026g as blackout
import check_hud_options_026g as hud
import check_item_hotkeys_026g as hk
import whole_life_026g as whole_life

TANK, AMOUNT = 0x268, 0x26C                        # oxygen_tank: m_active (u8), m_amount_ms (u32)
ALIVE, SPAWNED = 0x33C, 0x328                      # the player: m_is_alive, m_inserted_time_in_ms
REPLAY_CLIENT_VTABLE = 0x9FF344
DEACTIVATE = 0x1F9520                              # game_world::on_deactivate; its lohook's 5 bytes
FORWARD = 0x0B                                     # the builder's first action (bit 1)
BANDAGES, TANK_ID = 66, 9                          # a pocket's bandages; scav_oxygen_1


class Game(hud.Run):
    """The settings' harness with the item keys' made-up world (check_item_hotkeys_026g.Game)."""

    def __init__(self, data):
        super().__init__(data)
        self.emu.mem_map(hk.WORLD, 0x10000, UC_PROT_ALL)
        self.emu.mem_map(blackout.WORK, 0x10000, UC_PROT_ALL)

    kit, push, build = hk.Game.kit, hk.Game.push, hk.Game.build

    def life(self, spawned, alive=True, tank=None, replay=False, containers=0):
        """The local player in the life `spawned`; `tank` (on, air ms) the back's oxygen pack, None none."""
        fixed = {13: BANDAGES}
        if tank is not None:
            fixed[3] = (TANK_ID, hk.OXYGEN_VTABLE, {TANK: ("B", tank[0]), AMOUNT: ("I", tank[1])})
        self.kit(fixed, [None] * containers)
        self.emu.mem_write(hk.PLAYER + ALIVE, bytes([alive]))
        self.word(hk.PLAYER + SPAWNED, spawned)
        if replay:
            self.word(hk.CLIENT, REPLAY_CLIENT_VTABLE)

    def tank(self, on, amount=30000):
        """The back's tank (the kit's second item) switched, as the game's set_active leaves it."""
        item = hk.ITEMS + 0x800
        self.emu.mem_write(item + TANK, bytes([on]))
        self.word(item + AMOUNT, amount)

    def deactivate(self):
        sp = hide.STACK + 0x8000
        self.word(sp, hide.SENTINEL)
        regs, esp = self.run(DEACTIVATE, (DEACTIVATE + 5, hide.SENTINEL), sp, {**hide.GAME, UC_X86_REG_ECX: hk.GW})
        # its 5 bytes, push ebx / push esi / push edi / mov edi,ecx, done after the chain
        return self.stopped == DEACTIVATE + 5 and esp == sp - 12 and regs[UC_X86_REG_EDI] == hk.GW


def kit_rollback(data):
    """Replay the kit lifecycle from match 0x81c232 on one retained kit object."""
    from check_artefact_carry_026g import Run, STACK, STOP
    from quiet_player_026g import PROFILE

    game = Run(data)
    env_missing = game.block(16)   # GetEnvironmentVariableA: diagnostics disabled
    game.emu.mem_write(env_missing, bytes.fromhex("31 c0 c2 0c 00"))
    game.word(0x8701B4, env_missing)
    player, inventory = game.players[0], game.inventories[0]
    # The current kit is 1. The native world loader compares it with the
    # incoming kit, then calls this player's real +24h virtual remove.
    game.word(player, 0x9FB35C)
    game.word(game.roster + 4, player)
    game.emu.mem_write(game.roster + 0x0C, b"\x01")
    game.emu.mem_write(player + 0x115, b"\x01")
    for kit in range(3):                                     # nothing is in its slots: the tank is there already
        game.emu.mem_write(game.read(player + PROFILE) + 0x98 + 0x704 * kit, struct.pack("<HH", 0xFFFF, 0) * 23)
    tank = game.block(0x300)
    game.word(inventory + 0x10C + 3 * 4, tank)
    game.word(tank, hk.OXYGEN_VTABLE)
    game.word(tank + 0x248, game.world)
    game.word(tank + 0x250, inventory)
    # The native tick obtains the living player from the inventory holder.
    holder_vtable = game.block(16)
    get_player = game.block(8)
    game.emu.mem_write(get_player, b"\xb8" + struct.pack("<I", player) + b"\xc3")
    game.word(holder_vtable + 12, get_player)
    game.word(player + 0x108, holder_vtable)
    game.word(inventory + 0x174, player + 0x108)
    game.word(tank + 0x270, 145_000)
    tick_list = game.world + 0x188A0

    def tank_state():
        return (game.emu.mem_read(tank + TANK, 1)[0], game.read(tank + AMOUNT),
                tuple(game.read(tick_list + i) for i in (0, 4, 8)))

    def carry_bytes():
        return game.save(player)[:32]

    def spawn():
        # With the same spawn time again; setup_from_profile calls the tank's refill.
        game.life(player).is_born(314_650)
        game.site(0x33E590, [STOP], ecx=tank)

    def press():
        game.input(player, 314_700, 1 << 16)
        game.site(0x33E3A0, [STOP], (1, 314_700), ecx=tank)

    def load_kit(kit):
        game.word(STACK - 0x100 + 0x7C, 0)  # place already in the world
        with whole_life.up_to(game.emu, player + whole_life.INSERTED, writes=True):
            game.goes(0x2D2A3A, (), ebx=kit, edi=game.roster, ecx=0)

    def tick(now):
        if game.read(tick_list + 4):
            assert game.read(tick_list + 4) == tank + 0x274
            game.site(0x33E5D0, [STOP], (50, now, 0), ecx=tank)

    spawn()
    tick(314_650)
    fresh = tank_state(), carry_bytes()
    assert fresh[0] == (0, 145_000, (0, 0, 0))
    press()
    active = tank_state(), carry_bytes()
    assert active[0] == (1, 145_000, (1, tank + 0x274, tank + 0x274))
    assert struct.unpack_from('<II', active[1], 5) == (1 << 16, 1 << 16)
    # A same-kit load keeps its registrations for the native reader.
    load_kit(1)
    assert (tank_state(), carry_bytes()) == active
    # A rollback to a different kit passes unload=1 to the outgoing player.
    load_kit(0)
    spawn()
    tick(314_650)
    replayed = tank_state(), carry_bytes()
    press()
    for now in range(314_700, 317_651, 50):
        tick(now)
    after = tank_state()
    used = struct.unpack('<H', game.emu.mem_read(tank + 0x292, 2))[0]
    assert (replayed, after, used) == (fresh, (1, 142_000, active[0][2]), 3000), (replayed, after, used)
    game.emu.mem_write(player + ALIVE, b"\x01")
    game.input(player, 318000, 1 << 29)
    assert tank_state()[0] == 0, "direct press turns the active tank off"
    game.input(player, 318050, 1 << 29)
    assert tank_state()[0] == 0, "holding the dedicated button toggled twice"
    game.input(player, 318100, 0)
    game.input(player, 318150, 1 << 29)
    assert tank_state()[0] == 1, "pressing the dedicated button again turns the tank on"
    print("ok: Firestation kit rollback, replayed spawn and next tank press match a fresh kit")


def registered(run):
    """configs.start: `srp_tank_autostart`'s cc_bool's value (its byte), None when not registered."""
    before = run.read(hud.language.LIST_HEAD)
    _, _, head = run.start()
    for node in hud.registered(run, head, before):
        if run.text(run.read(node + 0x10)) == b"srp_tank_autostart":
            return hud.console_bool(run, node)[3]
    return None


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    failed = 0

    def report(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    stock, ours = Game(original), Game(built)
    # bandages (pocket 0Dh) and the tank (the back, 3): the tank's command is bit 29 alone
    stock.life(1000, tank=(0, 30000))
    nothing, stock_kept = stock.build()
    walk, _ = stock.build([(FORWARD, hk.DOWN)])
    press, walk_press = nothing | 1 << 29, walk | 1 << 29
    report(stock_kept, f"the original: nothing {nothing:#x}, forward {walk:#x}")

    print("srp_tank_autostart (registered by configs.start, patch 83)")
    value = registered(ours)
    report(value is not None and ours.read(value, 1) == b"\0", "srp_tank_autostart registered, off")
    setting = lambda on: ours.emu.mem_write(value, bytes([on]))

    def builds(steps):
        """[(what, life args or None, tank switch or None, events, the original's mask)]: each build's mask
        against the want, the registers and stack kept."""
        for what, life, switch, events, want in steps:
            if life is not None:
                ours.life(*life[:1], **life[1])
            if switch is not None:
                ours.tank(*switch)
            mask, kept = ours.build(events)
            report(kept and mask == want, f"{what}: {mask:#x} (want {want:#x})")

    print("the input (process_first_person_mode 0x241250, its end's chain: patch 252, 206, 149, then 78's chord)")
    builds([("off: a new life with the tank off", (1000, {"tank": (0, 30000)}), None, [], nothing)])
    setting(1)
    builds([
        ("on: the same life (unticked at its first input): not that life", None, None, [], nothing),
        ("a new life (spawn 9000), the tank off with air: the tank's command", (9000, {"tank": (0, 30000)}), None, [], press),
        ("its next input, the tank still off: held", None, None, [], press),
        ("held over a key the player holds (forward)", None, None, [(FORWARD, hk.DOWN)], walk_press),
        ("the tank on: released", None, (1, 29950), [], nothing),
        ("the tank off again in that life (the player's key): nothing", None, (0, 29000), [], nothing),
        ("dead", (9000, {"alive": False, "tank": (0, 29000)}), None, [], nothing),
        ("the same life again (a rollback, a loaded world): nothing", (9000, {"tank": (0, 29000)}), None, [], nothing),
        ("a new life (spawn 17250): the tank's command", (17250, {"tank": (0, 30000)}), None, [], press),
        ("dead while pressing", (17250, {"alive": False, "tank": (0, 30000)}), None, [], nothing),
        ("that life again: nothing", (17250, {"tank": (0, 30000)}), None, [], nothing),
        ("a new life with the tank on: nothing", (25000, {"tank": (1, 30000)}), None, [], nothing),
        ("a new life with the tank empty: nothing", (33000, {"tank": (0, 0)}), None, [], nothing),
        ("a new life with no tank: nothing", (41000, {}), None, [], nothing),
        ("a replay's network client: nothing", (49000, {"tank": (0, 30000), "replay": True}), None, [], nothing),
    ])
    print("game_world::on_deactivate (0x1F9520): the match left")
    builds([("a life, pressed then on", (1000, {"tank": (0, 30000)}), None, [], press),
            ("on", None, (1, 29950), [], nothing)])
    ran = ours.deactivate()
    report(ran, f"on_deactivate's chain ran to past its hook, its own first instructions done (stopped at {ours.stopped or 0:#x})")
    builds([("the next match, the same spawn time: the tank's command", (1000, {"tank": (0, 30000)}), None, [], press)])

    print("Use oxygen tank (57h): the tank's command in any kit")
    setting(0)
    for containers in (0, 5):
        builds([(f"{containers} containers: its key down", (51000, {"tank": (0, 30000), "containers": containers}),
                 None, [(hk.OXYGEN_KEY, hk.DOWN)], press),
                (f"{containers} containers: held", None, None, [(hk.OXYGEN_KEY, hk.HOLD)], press),
                (f"{containers} containers: released", None, None, [], nothing),
                (f"{containers} containers: quick key 1 the pocket's", None, None, [(hk.QUICK_USE, hk.DOWN)],
                 nothing | 1 << 14)])
    builds([("no tank: its key does nothing", (51000, {}), None, [(hk.OXYGEN_KEY, hk.DOWN)], nothing)])
    setting(1)
    builds([("five containers: the start at a spawn", (52000, {"tank": (0, 30000), "containers": 5}), None, [], press),
            ("on after the spawn", None, (1, 29950), [], nothing)])
    kit_rollback(built)
    print("FAIL" if failed else "pass")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
