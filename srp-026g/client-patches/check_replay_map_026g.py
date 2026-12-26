#!/usr/bin/env python3
"""Patch 135 (replay_map): a replay shows the enemies too (README "A replay
shows every player", docs/notes/replay-map.md).

    python check_replay_map_026g.py <original survarium.exe>

Its three sites run in the original and the patched exe on made-up objects.
What the game plays is its network client's class, as the patch reads it:
the player's (or the ui's) game world +9Ch the game, +53ACh its client, whose
vtable is the network_client's (0x9FFB14, a live match), the
replay_network_client's (0x9FF344, a replay), or there is no client (0). The
patch keeps no state of its own. The local player is on team 1; the other
player on team 1 (a teammate) or 2 (an enemy), spotted (+348h 5) or not (0).

- update_minimap_players' tests (0x2394EB, the team test, to where they part:
  the dot listed 0x23951B or dropped 0x23950D);
- render_name's tests (0x1F2B3D, ECX the local team, to where they part: the
  marker goes on 0x1F2B5D or is hidden 0x1F2B59), and with no local player
  (local team 2) every player going on;

  the original: a teammate goes on, an enemy only while spotted; the patched
  exe the same in a live match and with no client, every enemy in a replay;
  each with every
  register (ESP too) the original's where it stops (the original's ja
  between the two changes none);
- initialize_match before its root.set_enemy_icon_ids (0x235709, ESI the ui)
  to past the replayed `mov ecx,[esi+10h] / mov edx,[ecx+108h]` (0x235712):
  the icons movie ([[ui+10h]+108h]+4) told root.srp_show_enemies(false) in a
  live match and with no client, (true) in a replay; no icons movie (its holder's movie 0),
  nothing told; the registers and the stack at and above ESP the original's
  (Scaleform's Invoke 0x511600 a stub that records).
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base
import windows_026g as windows

THREAD_SLOT = 0x870118                    # GetCurrentThreadId's import
LIVE_CLIENT, REPLAY_CLIENT, NO_CLIENT = 0x9FFB14, 0x9FF344, None   # network_client's, replay_network_client's
TEAMMATE, ENEMY, NO_TEAM = 1, 2, 2

DOTS, DOT_LISTED, DOT_DROPPED = 0x2394EB, 0x23951B, 0x23950D
NAMES, NAME_ON, NAME_HIDDEN = 0x1F2B3D, 0x1F2B5D, 0x1F2B59
IDS, IDS_PAST = 0x235709, 0x235712
INVOKE = 0x511600                         # GFx::Movie::Invoke: thiscall (name, result, arguments, count), ret 10h
GFX_BOOL = 2

DATA = 0x30000000
LOCAL, PLAYER, LOCAL_TEAM, PLAYER_TEAM, THREAD, UI, HOLDER, MOVIE_UI, ICONS_MOVIE, WORLD, GAME_OBJ, CLIENT = (
    DATA + 0x10000 * i for i in range(12))
DATA_SIZE = CLIENT - DATA + 0x200000       # the network client the last, and as large as the game's
LINK, LINK_SIZE = 0x31000000, 0x60000      # the match link of a live game's client
STACK = 0x21000000
GAME = {UC_X86_REG_EBX: 0x0B0B0B0B, UC_X86_REG_ECX: 0x0C0C0C0C, UC_X86_REG_EDX: 0x0D0D0D0D,
        UC_X86_REG_EBP: 0x0019FF00, UC_X86_REG_ESI: 0, UC_X86_REG_EDI: 0x0E0E0E0E}
REGS = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP, UC_X86_REG_ESP)


class Game:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        windows.answer(emu)
        emu.mem_map(DATA, DATA_SIZE, UC_PROT_ALL)
        emu.mem_map(LINK, LINK_SIZE, UC_PROT_ALL)
        emu.mem_map(STACK, 0x10000, UC_PROT_ALL)
        emu.hook_add(UC_HOOK_CODE, self.stop)
        emu.hook_add(UC_HOOK_CODE, self.invoke, begin=INVOKE, end=INVOKE)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stop(self, emu, address, size, _):
        if address in self.stops and self.started:
            self.stopped = address
            emu.emu_stop()
        self.started = True

    def invoke(self, emu, *_):
        sp = emu.reg_read(UC_X86_REG_ESP)
        name, _result, arguments, count = (self.read(sp + 4 * i) for i in range(1, 5))
        values = [struct.unpack("<II", emu.mem_read(arguments + 24 * i + 4, 8)) for i in range(count)]
        self.told.append((emu.reg_read(UC_X86_REG_ECX), bytes(emu.mem_read(name, 64)).split(b"\0")[0].decode(),
                          tuple(v & 0xFF if t == GFX_BOOL else (t, v) for t, v in values)))
        emu.reg_write(UC_X86_REG_EAX, 1)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + 16)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def players(self, team, spotted, client):
        self.emu.mem_write(DATA, bytes(DATA_SIZE))
        for player in (LOCAL, PLAYER):
            self.word(player + 0xF474, WORLD)
        self.word(UI + 0x18, WORLD)
        self.word(WORLD + 0x9C, GAME_OBJ)
        if client is not None:
            self.word(GAME_OBJ + 0x53AC, CLIENT)
            self.word(CLIENT, client)
            self.word(CLIENT + 0x1F1C48, LINK if client == LIVE_CLIENT else 0)
        self.emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.word(THREAD_SLOT, THREAD)
        self.word(LOCAL + 0x6B8, LOCAL_TEAM)
        self.word(LOCAL_TEAM + 0x45EC, TEAMMATE)
        self.word(PLAYER + 0x6B8, PLAYER_TEAM)
        self.word(PLAYER_TEAM + 0x45EC, team)
        self.word(PLAYER + 0x348, spotted)

    def run(self, start, stops, regs, stack=()):
        sp = STACK + 0x8000
        self.emu.mem_write(STACK, bytes(0x10000))
        for i, value in enumerate(stack):
            self.word(sp + 4 * i, value)
        for reg, value in {**GAME, **regs}.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.stops, self.stopped, self.started, self.told = stops, None, False, []
        self.emu.emu_start(start, 0, count=500000)
        assert self.stopped is not None, hex(self.emu.reg_read(UC_X86_REG_EIP))
        return (self.stopped, {reg: self.emu.reg_read(reg) for reg in REGS},
                bytes(self.emu.mem_read(sp, 0x100)), self.told)

    def dot(self, team, spotted, client):
        self.players(team, spotted, client)
        return self.run(DOTS, (DOT_LISTED, DOT_DROPPED), {UC_X86_REG_EAX: PLAYER, UC_X86_REG_EDI: LOCAL})

    def name(self, team, spotted, client, local_team=TEAMMATE):
        self.players(team, spotted, client)
        return self.run(NAMES, (NAME_ON, NAME_HIDDEN), {UC_X86_REG_ESI: PLAYER, UC_X86_REG_ECX: local_team})

    def ids(self, movie, client):
        self.players(TEAMMATE, 0, client)
        self.word(UI + 0x10, HOLDER)
        self.word(HOLDER + 0x108, MOVIE_UI)
        self.word(MOVIE_UI + 4, ICONS_MOVIE if movie else 0)
        return self.run(IDS, (IDS_PAST,), {UC_X86_REG_ESI: UI})


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Game(original), Game(bytes(built))
    failed = 0

    def report(ok, text):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {text}")

    players = (("a teammate", TEAMMATE, 0), ("a teammate, spotted", TEAMMATE, 5),
               ("an enemy, not spotted", ENEMY, 0), ("an enemy, spotted", ENEMY, 5))
    stock_goes = (True, True, False, True)
    for client, match in ((LIVE_CLIENT, "a live match"), (NO_CLIENT, "no network client"),
                          (REPLAY_CLIENT, "a replay")):
        replay = client == REPLAY_CLIENT
        for (who, team, spotted), stock_on in zip(players, stock_goes):
            goes = stock_on or replay
            for what, run, on, off in (("its dot", Game.dot, DOT_LISTED, DOT_DROPPED),
                                       ("its marker and name", Game.name, NAME_ON, NAME_HIDDEN)):
                a = run(stock, team, spotted, client)
                b = run(patched, team, spotted, client)
                report(a[0] == (on if stock_on else off) and b[0] == (on if goes else off) and a[1] == b[1],
                       f"{match}, {who}: {what} {'shown' if goes else 'hidden'}; the registers the original's")
        a = stock.name(ENEMY, 0, client, NO_TEAM)
        b = patched.name(ENEMY, 0, client, NO_TEAM)
        report(a[0] == b[0] == NAME_ON and a[1] == b[1] and b[3] == [],
               f"{match}, no local player: an enemy's marker and name shown, as the original")

        for movie in (True, False):
            a = stock.ids(movie, client)
            b = patched.ids(movie, client)
            want = [(ICONS_MOVIE, "root.srp_show_enemies", (int(replay),))] if movie else []
            own = [told for told in b[3] if told[1] == "root.srp_show_enemies"]      # other patches tell it theirs here
            report(a[0] == b[0] == IDS_PAST and a[1] == b[1] and a[2] == b[2] and a[3] == [] and own == want,
                   f"{match}, initialize_match's enemy list: "
                   + (f"the icons movie told srp_show_enemies({replay})" if movie else "no icons movie, nothing told")
                   + "; the replayed movs, the registers and the stack the original's")

    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
