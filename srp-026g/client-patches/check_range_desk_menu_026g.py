"""check_range_desk_menu_026g.py <original 0.26g exe>

Exercise the desk's actual handler table from the game's input world in Unicorn. The
keyboard fixture supplies a poll, then the native priority sort, tick and keyboard
dispatch reach the generated entries. The key's last handoff to Flash is recorded. Then send
the movie callbacks through the real range hooks. Use the pickup check's renderer,
inventory and network fixtures to count queries and model registrations before and
after a host commit. Any synchronous dispatch of inventory callbacks fails this test.
"""

import math
import struct
import sys
from pathlib import Path

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import (
    UC_X86_REG_EAX,
    UC_X86_REG_EBX,
    UC_X86_REG_ECX,
    UC_X86_REG_EDX,
    UC_X86_REG_EBP,
    UC_X86_REG_ESI,
    UC_X86_REG_EDI,
    UC_X86_REG_EIP,
    UC_X86_REG_ESP,
)

import check_hide_ui_026g as hide
import check_match_keys_026g as keys
import check_weapon_pickup_026g as drop
import patch_026g as base

ADD, REMOVE = 0x3B7D60, 0x3B7E70
OPTIONS_KEY = 0x2015E0
DESK = keys.HANDLER + 0x6800
# Two more handlers of the input world: the menus, the chat and the console rank 5 there, the player's 10.
MENUS, PLAYER = keys.HANDLER + 0x6900, keys.HANDLER + 0x6A00
RANKS = {MENUS: 5, PLAYER: 10}
# lobby_menu::scaleform_callback past the patches' place, and its end.
LOBBY_TAKES, LOBBY_DONE, ITS_FRAME = 0x28C2C7, 0x28C2FD, 0x14
PASSED = "set_mouse_cursor", "sound_play", "handle_drag_start", "handle_drag_end", "request_players_range"


class Desk(keys.Run):
    def __init__(self, data, table):
        super().__init__(data)
        self.handler(0, False)
        self.emu.mem_map(hide.IMPORTS, 0x1000)
        for i, (slot, code) in enumerate(hide.IMPORT_STUBS):
            self.word(slot, hide.IMPORTS + i * 0x40)
            self.emu.mem_write(hide.IMPORTS + i * 0x40, code)
        self.word(DESK, table)
        for handler, rank in RANKS.items():
            self.word(handler, handler + 0x10)
            self.word(handler + 0x10 + 0x10, handler + 0x80)
            self.emu.mem_write(handler + 0x80, b"\xB8" + struct.pack("<I", rank) + b"\xC3")
        self.priority = []
        self.forwarded = []
        self.events = []
        for address, callback in [
            (self.read(table + 0x10), self.rank),
            (self.read(table), self.key),
            (OPTIONS_KEY, self.options),
        ]:
            self.emu.hook_add(UC_HOOK_CODE, callback, begin=address, end=address)

    def rank(self, emu, address, size, data):
        self.priority.append((emu.reg_read(UC_X86_REG_ECX), self.read(emu.reg_read(UC_X86_REG_ESP))))

    def args(self):
        sp = self.emu.reg_read(UC_X86_REG_ESP)
        return (self.emu.reg_read(UC_X86_REG_ECX), *(self.read(sp + n) for n in (4, 8, 12)))

    def key(self, emu, address, size, data):
        self.events.append(self.args())

    def options(self, emu, address, size, data):
        self.forwarded.append(self.args())
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_ESP, sp + 16)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))
        # Even when the movie did not take it, the player must not receive the key.
        emu.reg_write(UC_X86_REG_EAX, 0)

    def change(self, address, handler=DESK):
        sp = keys.STACK + 0xF000
        self.word(sp, keys.SENTINEL)
        self.word(sp + 4, handler)
        _, after = super().run(address, keys.SENTINEL, sp, {UC_X86_REG_ECX: keys.INPUT})
        assert after == sp + 8

    def handlers(self):
        return [self.read(at) for at in range(self.read(keys.INPUT + 12), self.read(keys.INPUT + 16), 4)]

    def run(self, start, until, sp, regs):
        # keys.Run.tick has just made the input world with the stock game-world handler.
        assert start == keys.INPUT_TICK
        self.word(keys.INPUT + 0x14, keys.HANDLERS + 32)
        self.change(ADD)
        check(
            (DESK, 0x3B7E06) in self.priority and self.handlers() == [DESK, keys.HANDLER],
            "driven: add_handler's input_priority (0x3B7E04)",
        )
        for handler in RANKS:
            self.change(ADD, handler)
        check(
            self.handlers() == [MENUS, DESK, keys.HANDLER, PLAYER],
            "the desk hears a key after the main menu, the chat and the console, before the game world and the player",
        )
        for handler in RANKS:
            self.change(REMOVE, handler)
        return super().run(start, until, sp, regs)


def check(ok, label):
    if not ok:
        raise AssertionError(label)
    print("ok", label)


class Range(drop.Alone):
    """Reuse the pickup check's match, GameWorld and renderer to exercise desk hooks."""

    def stub(self, emu, address, size, data):
        if address == hide.INVOKE:
            sp = emu.reg_read(UC_X86_REG_ESP)
            if self.text(self.read(sp + 4)) == b"root.get_mouse_over":
                # 0x225220 asks both the lobby and chat movies for a hit.
                movie = emu.reg_read(UC_X86_REG_ECX)
                assert movie in (hide.HUD_MOVIE, hide.ICONS_MOVIE)
                self.hits.append(movie)
                hit = self.over if movie == hide.HUD_MOVIE else self.chat_over
                emu.mem_write(self.read(sp + 8) + 4, struct.pack("<II", 2, hit))
                return self.ret(16, 1)
        return super().stub(emu, address, size, data)

    def begin(self):
        self.setup()
        self.queries.clear()
        self.link()
        # Read the range tag through the static match options hook.
        self.emu.hook_add(UC_HOOK_CODE, self.lookup, begin=0x1F0090, end=0x1F0090)
        dictionary = self.blk(0x800)
        self.word(0xA96848 + 0x53A4, dictionary)
        self.word(drop.GAME + 0x53A4, dictionary)
        address, frame = self.blk(0x120), self.blk(0x60) + 0x30
        info = b"SRPX\x0d\x01\x01"
        self.emu.mem_write(address, info)
        for i, v in enumerate([address, address, len(info)]):
            self.word(frame - 0x2C + 4 * i, v)
        self.word(address + 0x40, address + 0x40)
        self.lohook(
            0x27B92D,
            0x27B932,
            {UC_X86_REG_ESI: drop.OPTIONS_HOLDER + 12, UC_X86_REG_EBP: frame, UC_X86_REG_EDI: address + 0x40},
        )
        # The project, with two vector nodes and the two display rows, in front of the picker.
        project, binary, root, desk = self.blk(0x240), self.blk(0x120), self.node(3), self.node(3)
        self.word(project + 0x17C, binary)
        self.word(project + 0x180, self.blk(0x100))
        self.word(binary + 0x108, root)
        self.cfg[root, b"srp_range_desk"] = desk
        for key, vector in [(b"position", (0.0, 1.0, 1.0)), (b"half_sizes", (0.48, 0.43, 0.81))]:
            data = self.blk(12)
            self.emu.mem_write(data, struct.pack("<3f", *vector))
            self.cfg[desk, key] = self.node(7, data)
        self.cfg[desk, b"rotation_y"] = self.node(2)
        entries = self.blk(48)
        array = self.node(4, entries)
        self.cfg[desk, b"display"] = array
        self.emu.mem_write(array + 22, struct.pack("<H", 2))
        for i, (gun, ammo) in enumerate([(3, 217), (15, 22)]):
            row = entries + i * 24
            self.word(row + 20, 3)
            self.cfg[row, b"gun"] = self.node(1, gun)
            self.cfg[row, b"round"] = self.node(1, ammo)
        self.project = project
        self.lohook(0x285750, 0x285756, {UC_X86_REG_ECX: project}, sp=drop.BIG_STACK + 0xF0000)
        # One frame asks for both prop guns.
        self.step()
        assert len(self.queries) == 2
        assert self.hud() == [("st_srp_desk_change",)]
        assert self.build(drop.USE) == 0
        # The lobby movie and cursor are the two fixture movies from hide.Run.
        self.movies(self.ui, True, True)
        self.lobby = lobby = self.blk(0x720)
        self.word(drop.GAME + 0x5390, lobby)
        self.word(lobby + 0x690, hide.HUD_HOLDER)
        self.word(lobby + 0x68C, hide.ICONS_HOLDER)
        self.word(drop.GAME + 0x18 + 0xD4, 1)
        self.input, self.handlers = self.blk(0x100), self.blk(32)
        self.word(drop.GAME + 0x5358, self.input)
        for offset, size in [(12, 0), (16, 0), (20, 32)]:
            self.word(self.input + offset, self.handlers + size)
        self.end_frame()
        assert self.invokes() == [(hide.HUD_MOVIE, "root.srp_desk_open", (0,) * 8)]
        assert self.read(self.input + 16) == self.handlers + 4
        self.bench_input()

    def bench_input(self):
        # The real 0x3B9D90 dispatcher, vtable, 0x283D30 camera move and
        # patch 45 left latch. Only window, mouse, UI and OS calls are stubs.
        self.mouse = mouse = self.blk(0x60)
        overlay, window = self.blk(0x30), self.blk(0x40)
        self.word(mouse + 0x2C, self.input)
        self.word(self.lobby + 0x9C, drop.GAME)
        self.word(drop.GAME + 0x5398, overlay)
        self.word(overlay + 0x14, hide.ICONS_HOLDER)
        self.word(drop.GAME + 0x5348, window)
        self.word(0xA74AEC, 0x40000000)  # mouse_sensitivity 2
        self.over = self.chat_over = False
        self.hits = []
        self.forwarded = []
        self.taken = []
        self.moves = []
        self.released = []

        def cursor(emu, address, *_):
            sp = emu.reg_read(UC_X86_REG_ESP)
            self.word(self.read(sp + 4), 373)
            self.word(self.read(sp + 8), 281)
            self.ret(8)

        def size(emu, address, *_):
            point = self.read(emu.reg_read(UC_X86_REG_ESP) + 4)
            self.emu.mem_write(point, struct.pack("<ff", 2560., 1440.))
            self.ret(4, point)

        def restored(emu, address, *_):
            sp = emu.reg_read(UC_X86_REG_ESP)
            self.released.append((self.read(sp + 4), self.read(sp + 8)))
            self.ret(8)

        def menu(emu, address, *_):
            sp = emu.reg_read(UC_X86_REG_ESP)
            self.forwarded.append(struct.unpack("<iii", self.read(sp + 8, 12)))
            self.ret(16, 1)

        def moved(emu, address, *_):
            camera = emu.reg_read(UC_X86_REG_ESI)
            self.moves.append(struct.unpack("<fff", self.read(camera + 0xC8, 12)))

        for i, (obj, slot, call) in enumerate([
            (self.input, 0x28, lambda *_: self.ret(0, mouse)),
            (mouse, 0, lambda *_: self.ret(0, mouse + 4)),
            (self.lobby, 0x24, None),
            (self.lobby + 0x100, 0, cursor),
            (window, 0x1C, size),
        ]):
            vt, address = self.blk(0x40), drop.STUBS + 0xC00 + i * 0x10
            self.word(obj, vt)
            if call is None:
                self.word(vt + slot, 0x225220)  # lobby_menu::is_mouse_over_ui
                continue
            self.word(vt + slot, address)
            self.emu.mem_write(address, b"\xc3")
            self.emu.hook_add(UC_HOOK_CODE, call, begin=address, end=address)
        # A held button reaches slot 2 before the movement's slot 3.
        for address, call in [(0x201080, lambda *_: self.ret(0)),  # advance the two fixture movies
                              (0x2016D0, lambda *_: self.ret(12, 1)), (0x29A680, restored),
                              (0x2017A0, menu), (0x283EA1, moved), (LOBBY_TAKES, self.lobby_takes)]:
            self.emu.hook_add(UC_HOOK_CODE, call, begin=address, end=address)

    def lobby_takes(self, emu, *_):
        """A call of the movie that the desk leaves to the lobby: written down, not played."""
        sp = emu.reg_read(UC_X86_REG_ESP) + ITS_FRAME
        self.taken.append(self.text(self.read(sp + 8)).decode())
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.reg_write(UC_X86_REG_EIP, LOBBY_DONE)

    def move(self, dx, dy, wheel=0, buttons=1, over=False):
        self.over = over
        self.emu.mem_write(self.mouse + 4, struct.pack("<iiiB", dx, dy, wheel, buttons))
        self.word(self.mouse + 0x20, buttons)  # no new key edges
        self.call(0x3B9D90, self.mouse, (self.input + 12,))

    def link(self):
        # No animation assets in the fixture. The engine's registration call identifies
        # the accepted weapon, and the real finalizer walks an empty registry.
        self.packets, self.clips = [], []
        table = self.blk(0x10060)
        self.word(drop.MATCH + 0x19238, table)
        for offset in (0xE038, 0xE03C):
            self.word(table + offset, table + 0xE034)
        for offset in (0xE044, 0xE048):
            self.word(table + offset, table + 0xE050)
        self.word(table + 0xE04C, table + 0x10050)
        self.word(0x870090, self.read(drop.IAT["pid"]))  # fixed GetTickCount for game.tick
        self.pool, self.packet = self.blk(0x100), self.blk(0x400)
        self.word(drop.OPTIONS_HOLDER, 0xA08864)
        self.word(drop.OPTIONS_HOLDER + 0x578B0, self.pool)
        self.word(drop.CLIENT + 0x1F1C64, 2)
        self.word(self.pool + 0x34, 100)
        for address in [0x279FE0, 0x27A2A0, 0x7AC10, 0x2DF720]:
            self.emu.hook_add(UC_HOOK_CODE, self.host, begin=address, end=address)

    def host(self, emu, address, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        first = self.read(sp + 4)
        if address == 0x279FE0:
            assert first == 0xE0
            self.word(self.packet + 0x98, 0x40)
            self.ret(4, self.packet)
        elif address == 0x7AC10:
            assert first == self.packet + 0x2A8
            self.packet_data = self.read(self.read(sp + 8), emu.reg_read(UC_X86_REG_EDI))
            self.ret(8)
        elif address == 0x27A2A0:
            assert first == self.packet
            self.packets.append(self.packet_data)
            self.ret(4)
        else:
            self.clips.append(emu.reg_read(UC_X86_REG_ECX))
            self.ret(4)

    def tick_game(self):
        self.lohook(0x1EC8EC, 0x1EC8F2, {UC_X86_REG_EBX: drop.GAME}, sp=drop.BIG_STACK + 0xF0000)

    def relay(self, build):
        """Play the host reply one input per tick, through the actual place hook."""
        slot, lst, node = self.blk(0x100), self.blk(0x480 * 8), self.blk(0x40)
        self.word(slot, self.picker)
        self.word(slot + 0x28, drop.CORE)
        self.word(slot + 0x2C, 3)
        self.word(drop.CORE + 0x89D8, lst)
        self.word(drop.CORE + 0x18FBC, 50)
        self.word(lst + 0x480 * 3 + 8, node)
        bits = int.from_bytes(build, "little")
        for n, value in enumerate([0x81] + [0xC0 + ((bits >> i) & 63) for i in range(0, 136, 6)]):
            now = 15500 + n * 50
            sp = drop.BIG_STACK + 0xF0000
            self.word(sp + 8, now)
            self.word(node + 8, value)
            self.word(node + 0x20, now)
            self.lohook(0x321790, 0x321797, {UC_X86_REG_ECX: slot}, sp=sp)

    def end_frame(self):
        self.lohook(0x1ECC47, 0x1ECC4D, {UC_X86_REG_EBX: drop.GAME, UC_X86_REG_EDI: 16})

    def lookup(self, emu, addr, *_):
        did = self.read(emu.reg_read(UC_X86_REG_ESP) + 4)
        category = {3: 8, 15: 14, 217: 9, 22: 19, 106: 15, 50: 20, 1415: 1, 1438: 1, 1755: 1}[did]
        entry = self.blk(0x3A0)
        self.word(entry, did)
        self.word(entry + 0x228, category)
        self.ret(4, entry)

    def measurements(self):
        """A stock rifle with a deliberately eccentric balance point, and a fitted set
        whose real locators move the centre in three axes. The grip has an explicit weight.
        """
        gun = (3, (0.03, -0.02, 0.21), 0.3, 3.0)
        rows = [gun, *sorted([
            ("weapons/gun_3/bare", (0.01, 0.0, 0.14), 0.2, None),
            ("weapons/modules/muzzlebrakes/ak74_m24x15_muzzlebrake", (0, 0, 0), 0.02, None),
            ("weapons/modules/forends_handguards/ak_midwest_extended_tactical_forend", (0, 0, 0), 0.05, None),
            ("weapons/modules/foregrips/fabdefence_miki_foregrip", (0, 0, 0.04), 0.005, 0.6),
        ])]
        self.stock_centre = gun[1]
        holder, root = self.blk(0x120), self.node(3)
        self.word(holder + 0x108, root)
        start = self.blk(24 * len(rows))
        group = self.node(4, start)
        self.emu.mem_write(group + 22, struct.pack("<H", len(rows)))
        self.cfg[root, b"srp_weapon_centres"] = group
        for i, (name, centre, area, kg) in enumerate(rows):
            row = start + i * 24
            self.word(row + 20, 3)
            if isinstance(name, int):
                self.cfg[row, b"gun"] = self.node(1, name)
            else:
                data = name.encode() + b"\0"
                text = self.blk(len(data))
                self.emu.mem_write(text, data)
                node = self.node(5, text)
                self.emu.mem_write(node + 22, struct.pack("<H", len(data)))
                self.cfg[row, b"model"] = node
            for key, value in [(b"area", area), (b"weight", kg)]:
                if value is not None:
                    self.cfg[row, key] = self.node(2, struct.unpack("<I", struct.pack("<f", value))[0])
            for key, v in [(b"lo", (-0.05, -0.05, -0.5)), (b"hi", (0.05, 0.05, 0.5)), (b"centre", centre)]:
                at = self.blk(12)
                self.emu.mem_write(at, struct.pack("<fff", *v))
                self.cfg[row, key] = self.node(7, at)
        allocate = self.blk(16)
        self.emu.mem_write(allocate, b"\xC3")
        self.word(0x87015C, allocate)

        def reserve(emu, address, *_):
            size = self.read(emu.reg_read(UC_X86_REG_ESP) + 8)
            self.ret(16, self.blk(size))

        self.emu.hook_add(UC_HOOK_CODE, reserve, begin=allocate, end=allocate)
        return holder

    def modules(self, measure=False):
        """Feed the attachment check's real sample table through dictionary_configs."""
        sample = Path(__file__).resolve().parents[1] / "crates/weapon-modules/tests/sample-v5.srpm"
        data = sample.read_bytes()
        queries, resource, node = self.blk(0x50 + 0x2E0 * 6), self.blk(0xF0), self.blk(0x34 + len(data))
        self.word(queries + 0x38, 6)
        if measure:
            self.word(queries + 0x12C, self.measurements())
        self.emu.mem_write(node + 0x34, data)
        self.word(resource + 0xD4, node)
        self.word(resource + 0x5C, len(data))
        self.word(resource + 0xDC, 1)
        self.word(queries + 0x128 + 0x2E0 * 5, resource)
        sp = drop.BIG_STACK + 0xF0000
        self.word(sp + 4, queries)
        self.lohook(0x2C8AA0, 0x2C8AA9, {UC_X86_REG_ECX: self.blk(0x40)}, sp=sp)
        assert any("the modules table, bytes" in line for line in self.log), self.log[-5:]

    def models(self, query, classes, fail=False):
        """Dispatch a real bound callback with a separate instance for every layer."""
        assert [(kind, user) for _, kind, user in query["batch"]] == [(kind, 0) for kind in classes], query["batch"]
        results = self.blk(0x50 + len(classes) * 0x2E0)
        self.word(results + 0x38, len(classes))
        made = []
        for i, kind in enumerate(classes):
            if fail and i + 1 == len(classes):
                break
            model, instance = self.blk(0x120), self.blk(0x6300 if kind == 16 else 0x150)
            self.word(model + 0xD0, 1)
            self.word(model + 0x108, instance)
            if kind == 16:
                self.word(instance + 0x62B4, self.read(self.copy() + 0x62B4))
            self.word(results + 0x12C + 0x2E0 * i, model)
            made.append((model, instance))
        self.emu.mem_write(drop.FUNCTOR, query["callback"])
        self.call(drop.INVOKER, args=(drop.FUNCTOR + 8, results))
        return made

    def movie(self, method, vals):
        name, args = self.blk(64), self.blk(24 * len(vals))
        self.emu.mem_write(name, method.encode() + b"\0")
        for i, n in enumerate(vals):
            self.emu.mem_write(args + 24 * i, struct.pack("<III", 0, 4, n))
        self.call(0x28C2C0, ecx=self.lobby + 0xF0, args=(hide.HUD_MOVIE, name, args, len(vals)))

    def camera(self):
        director = self.blk(0x90)
        self.emu.mem_write(director + 4, struct.pack("<32f", *drop.IDENTITY, *drop.IDENTITY))
        self.lohook(0x23DDD0, 0x23DDD8, {UC_X86_REG_EDX: director})

    def dispatch(self, emu, address, *args):
        raise AssertionError("the desk tried to wait for inventory callbacks")

    def cooked_copy(self, query, weapon, round_id):
        """Check the real profile sent to the query. Complete it with a distinct model."""
        recipe = struct.unpack_from("<I", query["variant"], 8)[0]
        profile = self.read(recipe)
        assert profile != drop.PROFILE
        count = self.read(profile + 0x1564, 1)[0]
        assert count >= 2
        for offset, expected in enumerate((weapon, round_id)):
            index = struct.unpack("<H", self.read(profile + drop.SLOTS + 4 * (7 + offset), 2))[0]
            assert index == count - 2 + offset
            assert self.read(profile + drop.ITEMS + 0xB4 * index + 4, 2) == struct.pack("<H", expected)
        inventory, gun = self.blk(0x200), self.gun(ammo_slot=8)
        self.word(inventory + 0x10C + 7 * 4, gun + 0x10)
        self.word(gun + 0x10 + 0x250, inventory)
        self.word(gun + 0x10 + 0x254, 7)
        ammo = self.stack(90)
        self.ammo_config(ammo, round_id, 30, 1)
        self.word(inventory + 0x10C + 4 * 8, ammo)
        self.word(ammo + 0x250, inventory)
        self.word(ammo + 0x254, 8)
        self.word(gun + 0x538, ammo)
        self.word(gun + 0x180C, drop.WORLD)
        model, instance = self.blk(0x120), self.blk(0x6300)
        self.word(gun + 0x1810, model)
        self.word(model + 0x108, instance)
        self.word(instance + 0x62B4, self.read(self.copy() + 0x62B4))
        self.complete(query, inventory)
        return gun, instance

    def take(self, build):
        self.movie("srp_desk_pick", build)
        self.end_frame()
        assert self.invokes() == [(hide.HUD_MOVIE, "root.srp_desk_close", ())]
        assert self.read(self.input + 16) == self.handlers
        assert self.build(0x20) == 0x20

    def approved(self, number, build, gun):
        """One desk request, same build and gun when committed. No additional queries."""
        count = len(self.queries)
        self.tick_game()
        assert len(self.packets) == number + 1
        data = self.packets[number]
        assert data[12:17] == struct.pack("<BBBH", 9, 0, 1, number)
        assert data[17:] == struct.pack("<5HBIH", *build)
        self.tick_game()
        assert len(self.packets) == number + 1
        self.relay(data[17:])
        assert len(self.queries) == count and self.clips[number:] == [gun]
        assert all("NOT made ready" not in msg for msg in self.log)


STOCK = (3, 0, 0, 0, 0, 0, 0, 217)
GRIP = (3, 0, 0, 1438, 0, 0, 0, 217)
SCOPED = (3, 1755, 0, 1438, 0, 0, 0, 217)
FITTED = (3, 1755, 1415, 1438, 0, 0, 0, 217)


def ready_editor(built):
    r = Range(built)
    r.begin()
    r.modules()
    r.movie("srp_desk_preview", STOCK)
    r.step()
    r.cooked_copy(r.queries[0], 3, 217)
    r.cooked_copy(r.queries[1], 15, 22)
    # The gun isn't ready yet. Finish that same inventory despite two changes.
    for build in (FITTED, GRIP):
        r.movie("srp_desk_preview", build)
        r.step()
    assert len(r.queries) == 3
    _, initial = r.cooked_copy(r.queries[2], 3, 217)
    r.step()
    r.camera()
    assert len(r.queries) == 4 and r.in_scene(initial), (len(r.queries), r.log[-6:])
    return r, initial


def point(matrix, local):
    return [matrix[12 + i] + sum(local[j]*matrix[4*j+i] for j in range(3)) for i in range(3)]


def close_to(actual, expected):
    assert max(abs(a-b) for a, b in zip(actual, expected, strict=True)) < 0.00001, (actual, expected)


def exercise_pivot(built):
    r = Range(built)
    r.begin()
    r.modules(measure=True)
    assert any("5 mesh measurements" in msg for msg in r.log), r.log[-6:]
    r.movie("srp_desk_preview", STOCK)
    r.step()
    r.cooked_copy(r.queries[0], 3, 217)
    r.cooked_copy(r.queries[1], 15, 22)
    _, instance = r.cooked_copy(r.queries[2], 3, 217)
    r.step()
    spot = (-0.5 * 0.52, 0.12 * 0.52, 0.52)
    r.movie("srp_desk_view", (250,))
    for dx, dy in [(2, 0), (150, 100), (300, -70), (450, 15), (300, 41), (595, -30)]:
        r.move(dx, dy)
        r.camera()
        drawn = next(m for op, i, m in reversed(r.scene) if i == instance and op in ("add", "update"))
        close_to(point(drawn, r.stock_centre), spot)
    check(True, "the native range view turns an off-centre gun about its measured pivot")

    r.movie("srp_desk_preview", GRIP)
    r.step()
    made = r.models(r.queries[3], [16, 15, 15, 15])
    r.step()
    for dx, dy in [(3, 5), (175, 70), (275, 350), (450, -300), (450, -450), (400, 86)]:
        r.move(dx, dy)
        mark = len(r.scene)
        r.camera()
        drawn = {i: m for op, i, m in r.scene[mark:] if op in ("add", "update")}
        masses = [2.0, 0.2, 0.5, 0.6]
        local = [(0.01, 0., 0.14), (0., 0., 0.), (0., 0., 0.), (0., 0., 0.04)]
        points = [point(drawn[i], centre) for (_, i), centre in zip(made, local)]
        close_to([sum(p[axis]*kg for p, kg in zip(points, masses)) / sum(masses) for axis in range(3)], spot)
    check(True, "each mounted model's actual drawn location contributes to the stationary fitted centre")
    r.movie("srp_desk_close", ())
    r.end_frame()
    assert not any(r.in_scene(i) for _, i in made)

    # A separate lobby player's item. Exercise carry.weapon after the bench's
    # native spin with a non-identity body bone, and its serialized camera copy.
    player, frame = r.blk(0x10000), r.blk(0x400) + 0x200
    fake = r.gun()
    r.word(player + 0x128, fake)
    model, rendered = r.blk(0x120), r.blk(0x6300)
    r.word(fake + 0x1810, model)
    r.word(model + 0x108, rendered)
    r.word(rendered + 0x62B4, r.read(r.copy() + 0x62B4))
    entry, _ = r.entry(fake + 0x10)
    r.word(entry, 3)
    idle = list(drop.IDENTITY)
    idle[12:15] = [-0.03, 0.02, 0.12]
    bones = r.blk(128)
    r.emu.mem_write(bones, struct.pack("<32f", *drop.IDENTITY, *idle))
    r.word(frame - 0xC, bones)
    r.word(frame - 0x18, 2)
    table, transform = 0xA428F00, frame - 0xE8
    bench = (4.25, 1.30, 3.05)
    r.word(table, 1)
    r.word(table + 0x28, 1)
    r.emu.mem_write(table + 0xA0, struct.pack("<3f", *bench))
    r.emu.mem_write(table + 0x30, struct.pack("<f", -1.))
    for sign in (1, -1):
        turn = [0., 0., sign, 0., 0., 1., 0., 0., -sign, 0., 0., 0., *bench, 1.]
        r.emu.mem_write(transform, struct.pack("<16f", *turn))
        r.lohook(0x2477C8, 0x2477CE, {UC_X86_REG_EAX: transform, UC_X86_REG_EBX: player, UC_X86_REG_EBP: frame})
        assert r.read(transform, 64) == r.read(table + 0x50, 64)
        at = struct.unpack("<16f", r.read(transform, 64))
        posed = point(idle, point(drop.INVERSE_BINDS[1], r.stock_centre))
        close_to(point(at, posed), bench)
    check(True, "lobby spin keeps the animated body on the bench and updates the matching camera transform")


def exercise_fitting(built):
    r, initial = ready_editor(built)
    held = r.models(r.queries[3], [16, 15, 15, 15])
    r.step()
    r.camera()
    assert not r.in_scene(initial) and all(r.in_scene(instance) for _, instance in held)
    body = held[0][1]
    check(
        len(r.queries) == 4 and all(r.read(model + 0xD0) == 2 for model, _ in held),
        "edits during preparation finish the gun once, then split its combined mesh once",
    )
    r.movie("srp_desk_preview", SCOPED)
    r.step()
    r.movie("srp_desk_view", (340,))
    r.move(-450, 70)
    mark = len(r.scene)
    r.camera()
    assert {event[:2] for event in r.scene[mark:]} == {("update", instance) for _, instance in held}
    assert len(r.queries) == 5
    ((scope, optic),) = r.models(r.queries[4], [15])
    r.step()
    r.camera()
    assert r.in_scene(optic)
    assert [event[:2] for event in r.scene[mark:] if event[0] != "update"] == [("add", optic)]
    poses = {p[1]: p[2] for p in r.scene[mark:]}
    check(poses[optic] != poses[body] and len(poses) == 5, "a scope loads one mesh at its locator, the body and grip keep turning")
    r.movie("srp_desk_preview", GRIP)
    r.step()
    r.camera()
    check(
        len(r.queries) == 5 and not r.in_scene(optic) and r.read(scope + 0xD0) == 1
        and all(r.in_scene(instance) for _, instance in held),
        "removing a scope releases just that model without any query",
    )
    r.movie("srp_desk_preview", SCOPED)
    r.step()
    r.movie("srp_desk_preview", FITTED)
    r.step()
    assert len(r.queries) == 6
    ((scope, optic),) = r.models(r.queries[5], [15])
    r.step()
    r.camera()
    assert len(r.queries) == 7 and not r.in_scene(optic)
    ((brake, muzzle),) = r.models(r.queries[6], [15])
    r.step()
    r.camera()
    check(
        r.in_scene(optic) and r.in_scene(muzzle) and r.in_scene(body) and not r.in_scene(held[1][1])
        and not r.clips and not r.packets,
        "an overtaken query supplies the scope for the newest fit, only its muzzle needs loading",
    )
    r.take(FITTED)
    assert not any(r.in_scene(instance) for _, instance in held) and not r.in_scene(optic) and not r.in_scene(muzzle)
    assert len(r.queries) == 7 and not r.packets
    r.step()
    assert len(r.queries) == 8 and r.read(scope + 0xD0) == 2
    gun, _ = r.cooked_copy(r.queries[7], 3, 217)
    r.approved(0, FITTED, gun)
    check(
        all(r.read(model + 0xD0) == 1 for model, _ in held) and r.read(scope + 0xD0) == r.read(brake + 0xD0) == 1,
        "control resumes before one final inventory query, approval registers only the playable gun and releases all preview models",
    )

    r, initial = ready_editor(built)
    late = r.queries[3]
    r.take(GRIP)
    r.step()
    assert len(r.queries) == 5 and not r.in_scene(initial)
    stale = r.models(late, [16, 15, 15, 15])
    r.camera()
    assert all(r.read(model + 0xD0) == 1 and not r.in_scene(instance) for model, instance in stale)
    gun, _ = r.cooked_copy(r.queries[4], 3, 217)
    r.approved(0, GRIP, gun)
    check(True, "Take before model delivery ignores the late callback and equips the chosen fit")

    r, _ = ready_editor(built)
    partial = r.models(r.queries[3], [16, 15, 15, 15], fail=True)
    r.step()
    assert all(r.read(model + 0xD0) == 1 for model, _ in partial)
    gun, fallback = r.cooked_copy(r.queries[4], 3, 217)
    r.camera()
    assert r.in_scene(fallback)
    r.take(GRIP)
    r.approved(0, GRIP, gun)
    check(len(r.queries) == 5, "a missing part releases partial results and falls back to one complete gun")


def exercise_range(built):
    r = Range(built)
    r.begin()
    first = (106, 0, 0, 0, 0, 0, 0, 50)
    r.movie("srp_desk_view", (250,))
    r.movie("srp_desk_preview", first)
    r.step()
    assert len(r.queries) == 3 and not r.packets
    _, front = r.cooked_copy(r.queries[0], 3, 217)
    _, back = r.cooked_copy(r.queries[1], 15, 22)
    gun, view = r.cooked_copy(r.queries[2], 106, 50)
    r.step()
    r.camera()
    assert [event[:2] for event in r.scene] == [
        (kind, model) for model in (front, back, view) for kind in ("add", "skin")
    ]
    a, b, preview = [r.scene[i][2] for i in (0, 2, 4)]
    check(
        a[12] > 0 > b[12] and abs(a[13] - 1.482) < 0.001 and a[13] == b[13] and a[10] == -b[10],
        "two table guns with separate transforms and a skinned preview",
    )
    assert preview[12] < 0 and abs(preview[14] - 0.52) < 0.001
    r.move(12, 4, 120, over=True)
    assert r.hits == [hide.HUD_MOVIE, hide.ICONS_MOVIE] * 2, r.hits
    r.move(-3, 6)
    r.move(4, 2, buttons=0)
    assert r.forwarded == [(12, 4, 120), (-3, 6, 0), (4, 2, 0)] and not r.moves, (r.forwarded, r.moves)
    r.move(-300, 112)
    r.move(-15, 17, over=True)
    r.move(2, 3, buttons=0)
    assert len(r.moves) == 2 and r.released == [(373, 281)], (r.moves, r.released)
    close_to(r.moves[0], (0., math.pi / 3, -112 / 180 * 0.2 * (1440 / 2560) * 3))
    assert r.forwarded[-1] == (2, 3, 0) and len(r.forwarded) == 4
    check(True, "driven: the input world's mouse dispatch to the bench and the movie")
    r.camera()
    check(
        r.scene[-1][:2] == ("update", view) and r.scene[-1][2] != preview and not r.clips,
        "turning moves the model and browsing registers no animations",
    )
    turned = r.scene[-1][2]
    r.move(0, 0, 120, buttons=0, over=True)
    r.end_frame()
    r.camera()
    close_to(r.scene[-1][2], turned)
    r.chat_over = True
    r.move(0, 0, 120, buttons=0)
    r.end_frame()
    r.camera()
    close_to(r.scene[-1][2], turned)
    r.chat_over = False
    r.move(0, 0, 120, buttons=0)
    r.end_frame()
    r.camera()
    zoomed = r.scene[-1][2]
    ratio = zoomed[5] / turned[5]
    check(ratio > 1., "the wheel over the model moves in, while the list keeps its own wheel")
    close_to(zoomed[:12], [ratio * v for v in turned[:12]])
    r.take(first)
    assert not r.in_scene(view) and r.in_scene(front) and r.in_scene(back)
    r.approved(0, first, gun)
    check(len(r.queries) == 3, "Take removes the preview and handler and reuses the visible gun on approval")

    # Pick while an earlier preview query is outstanding. A full connection gets a later frame.
    r.hud()
    assert r.build(drop.USE) == 0
    r.end_frame()
    assert r.invokes() == [(hide.HUD_MOVIE, "root.srp_desk_open", first)]
    last = (15, 0, 0, 0, 0, 0, 0, 22)
    r.movie("srp_desk_preview", (3, 0, 0, 0, 0, 0, 0, 217))
    r.step()
    r.movie("srp_desk_preview", last)
    r.take(last)
    r.tick_game()
    r.step()
    assert len(r.packets) == 1 and len(r.queries) == 4
    _, old = r.cooked_copy(r.queries[3], 3, 217)
    r.step()
    r.tick_game()
    assert len(r.packets) == 1 and len(r.queries) == 5 and not r.in_scene(old)
    next_gun, new = r.cooked_copy(r.queries[4], 15, 22)
    r.word(r.pool + 0x34, 16)
    r.tick_game()
    assert len(r.packets) == 1 and not r.in_scene(new)
    r.word(r.pool + 0x34, 100)
    r.approved(1, last, next_gun)
    check(
        len(r.queries) == 5,
        "early Take restores control before either query completes and sends only the final choice once",
    )

    # A failed cook is reported once to the HUD. A cancelled one can finish after teardown.
    r.hud()
    assert r.build(drop.USE) == 0
    r.end_frame()
    r.take(first)
    r.step()
    assert len(r.queries) == 6
    r.complete(r.queries[5], None)
    r.step()
    r.hud()
    assert len(r.packets) == 2 and any(args[0] == "st_srp_desk_refused" for _, _, args in r.invokes() if args)
    r.hud()
    assert r.build(drop.USE) == 0
    r.end_frame()
    r.movie("srp_desk_preview", first)
    r.step()
    assert len(r.queries) == 7
    r.movie("srp_desk_close", ())
    r.end_frame()
    check(r.read(r.input + 16) == r.handlers, "a failed preparation tells the HUD and leaves the desk usable")

    # project.removed's span pops edi and ebx then returns.
    top = drop.BIG_STACK + 0xF0000
    done = hide.SENTINEL + 0x20
    r.word(top + 8, done)
    r.lohook(0x285614, done, {UC_X86_REG_ESI: r.project}, sp=top)
    _, late = r.cooked_copy(r.queries[6], 106, 50)
    r.camera()
    check(
        len(r.packets) == 2 and all(not r.in_scene(i) for i in (front, back, view, old, new, late)),
        "removing the project clears both decorations and leaves no preview",
    )


def exercise_drop(built):
    """The range flag must not suppress a target's regular drop or undo a pickup."""
    r = Range(built)
    r.begin()
    build = (106, 0, 0, 0, 0, 0, 0, 50)
    r.movie("srp_desk_preview", build)
    r.step()
    # A primary in hand and a one-handed secondary.
    r.emu.mem_write(r.own_gun + 0x5E9, b"\0")
    primary = r.second()
    for off in (0x128, 0x12C):
        r.word(r.picker + off, primary)
    r.word(r.picker + 0x324, 18200)
    r.cooked_copy(r.queries[0], 3, 217)
    r.cooked_copy(r.queries[1], 15, 22)
    gun, _ = r.cooked_copy(r.queries[2], 106, 50)
    r.step()
    r.take(build)
    r.approved(0, build, gun)

    def player_tick():
        r.lohook(0x2DAA60, 0x2DAA65, {UC_X86_REG_ECX: r.picker}, sp=drop.BIG_STACK + 0xF0000)

    player_tick()
    assert r.tick() == gun
    target = r.add_picker(4, 4)
    (query,) = r.die(target.p, 18300)
    inventory, borrowed, _ = r.cooked_gun()
    r.complete(query, inventory)
    r.step()
    r.pick(4, 18400)
    assert r.read(r.picker + 0x128) == borrowed
    player_tick()
    check(
        r.read(r.picker + 0x12C) == borrowed and r.tick() == borrowed,
        "a range target's gun replaces a desk gun and stays in hand on the next player tick",
    )


def exercise_calls(built):
    """The movie's calls while the menus are up: the five harmless ones reach the lobby, every other none."""
    r = Range(built)
    r.begin()
    others = "equip_item", "srp_desk", "handle_drag"
    for method in (*PASSED, *others):
        r.movie(method, (1,))
    assert r.taken == list(PASSED), r.taken
    assert [method for method in others if any(f"the movie's {method} swallowed" in line for line in r.log)] == list(others)
    r.movie("srp_desk_close", ())
    r.end_frame()
    r.movie(others[0], (1,))
    check(r.taken == [*PASSED, others[0]], "while the desk's menus are up the lobby hears the movie's cursor, sounds, drags "
          "and ranking polls alone; closed, every call")


def main():
    with open(sys.argv[1], "rb") as f:
        stock = f.read()
    with open(base.default_bin("section"), "rb") as f, open(base.late_join_bin(), "rb") as late:
        built, _ = base.build(stock, "section", f.read(), None, late.read())
    # The first word is the original vtable's RTTI pointer.
    table = base.arena().symbols["range_desk_menu_handler_vtable"] + 4
    desk = Desk(bytes(built), table)
    escape, move = 1, 0x11
    _, actions, _, popped = desk.tick(0, [(escape, True), (move, True), (move, False)], [])
    want = [(DESK, keys.INPUT, key, kind) for key, kind in [(escape, keys.DOWN), (move, keys.DOWN), (move, keys.UP)]]
    check(
        popped == 8 and desk.events == want and not actions,
        "driven: a key through the input world's dispatch to the added handler",
    )
    check(desk.forwarded == want[1:], "Esc consumed and both edges of W sent to the movie only")
    desk.change(REMOVE)
    check(desk.handlers() == [keys.HANDLER], "closing removes just the desk's handler")
    exercise_calls(bytes(built))
    exercise_range(bytes(built))
    exercise_pivot(bytes(built))
    exercise_fitting(bytes(built))
    exercise_drop(bytes(built))


if __name__ == "__main__":
    main()
