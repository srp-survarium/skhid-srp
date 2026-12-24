#!/usr/bin/env python3
"""Run patch 59 (the Rattle, artefact type 8: rattle_026g.asm, rattle_026g.c)
in the default build on made-up cooks, inventories, players, weapons, sound
proxies and propagators, beside the original exe where they differ.

    python check_rattle_026g.py <original survarium.exe> [--pack <rattle-8 folder>]

Requires Python `unicorn`. The built exe's sections are loaded as they are
and its code (the arena's block rattle.code, linked by link_026g.py) runs as
machine code; the game's own code runs where the patch
calls it or is called from it: the artefact cook's construct and size
(0x25E660, 0x25E770), Rattle's constructor 0x25FA10 (artefact_base's
0x312FD0, the config's look-ups 0xF6B10/0xF6C00), set_game_world, the
inventory slot and added_to_inventory slots, artefact_base::action 0x313300
(patch 54's hook: one press fires every ready Rattle), artefact_base::tick
0x313200 with decrement_amount, the modifiers' getter 0x2D5AE0, the hud's
info 0x313880, serialize and deserialize 0x313670/0x313760 with the field
writer 0x1F48A0, on_player_sound_event 0x2A6470, 0x657C0 to its point and
hud proxies, play_sound_callback 0x297E20 to its point proxy,
calculate_hdr_audio_frame's two stores (0x5CA37, 0x5C8BA). Intercepted
(answered here): the allocator, the proxies' makers 0x64F80, 0x65670 and
0x65100, a sound's and a scene's
vtables, on_landing's step 0x23FBE0. With --pack (or SRP_RATTLE_PACK) the
cook reads the content pack's own artefact_rattle.options, and the active's
glow is the pack's: artefact_base::action plays the Rattle's effect on its
holder (0x313350: the resource's emit 0x329050, game_effect_player::add
0x2DE090 answered here) with the artefact's own calculator 0x313640, which
ends it when the active ends; the pack's effect_artefact_rattle is read by
the particle effect cook (0x25A86F, `view`) as the other kinds' glows are:
a third-person child and a first-person twin. Each slot of
ours is reached through the game's own caller too (the cases `driven: ...`,
which patch_026g.py's INSTALLED_VTABLES names): the hud's quick slot
(0x23A25B), artefact_base::action and tick, decrement_amount, and
generic_anomaly_core's serialize and deserialize loops; the Coil (type 13, the
cook's size and construct through patch 59's Rust at the Sponge's sites) under
its own vtable with the same slots, each reached through the same callers, and
its resources loaded through the cook's callback 0x25E960 as the Rattle's (the
original's callback jumps out of its table for type 13).
Last, what a
listener hears of a carrier (SoundWorld, a fresh Run of the build and of
the original): his animation's foot event, his landing and his fire state's
sound run through the game's own code to the point proxy it plays, and a
listener's frame (the propagator the game makes of that proxy, 0x5C7A0, the
voice's volume) gives the volume; his own game in first person plays them
as hud proxies, quieted the same; another player's own sounds are not.
Rattle II (patch 109) exercises the real trap tick, contact filter, entry and
state change, with the physics contacts supplied by the fixture. The content
check covers both views of the mist at every wear tier.
What each case checks is printed.
"""
import argparse
import math
import os
import struct
import sys

from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_EDI, \
    UC_X86_REG_EBX, UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_XMM0, UC_X86_REG_FPSW
from unicorn import UC_HOOK_CODE

import patch_026g as base
from check_sponge_026g import Run, Game, pe_sections, loaded, child, f32, bcw, config_resource, CORE, CONFIG, STACK

HERE = os.path.dirname(os.path.abspath(__file__))
# The arena's link (link_026g.py): the Rattle's entries, C functions and
# data, and rt_g, the steps' pending quiet (the block rattle.state).
ARENA = base.arena()
SYMBOLS = {name: va for name, va in ARENA.symbols.items() if name.startswith(("rt_", "rattle_"))}
STATE = SYMBOLS["rt_g"]
# the content pack (release/content.tsv rattle@8), in the main checkout's private folder
PACK = os.path.join(HERE, "..", "..", "..", "skhid-srp", "private", "content-packs", "rattle-8")
# struct rattle (rattle_026g.c's _Static_asserts)
R_DURATION, R_LEFT, R_PASSIVE_QUIET, R_ACTIVE_STEPS, R_ACTIVE_SHOTS, R_SIZE = 0x360, 0x364, 0x368, 0x36C, 0x370, 0x378
R_REACH, R_PASSIVE_REACH, R_INTERFERENCE = 0x368, 0x36C, 0x370   # a Coil's, in place of the Rattle's three factors
STATE_AT, COOLDOWN, ACTIVATED = 0x280, 0x28C, 0x2A0
QUIET = 0x3A                                       # a proxy's quiet (u16)
# the pack's numbers: carried, its quiet steps (patch 259: heard 15 % less far; its step volume
# the stock); active, 0.20e's own third-person step volume 0 and its shots 0 (the owner,
# 2026-10-25: an active Rattle dampens 100 %)
PASSIVE_QUIET, ACTIVE_STEPS, ACTIVE_SHOTS = 0.15, 0.0, 0.0
HUD_KIND = 0x80                                    # a proxy's kind: 3 a hud proxy (0x5A840), 0 a point one (0x5A6B0)


def rattle_options():
    """The pack's gameplay/items/artefacts/artefact_rattle.options, value for
    value (scripts/rattle/make_pack.py: 0.20e's made 0.26g's)."""
    return {
        "parameters": {"weight": f32(0.2)},
        "ui_desc": {"icon": [21, 1], "props_list": {},
                    "text_descriptions": {"name": "st_artefact_rattle_name",
                                          "description": "st_artefact_rattle_description"}},
        "object": {"model": "item/artefacts/artefact_pogremushka",
                   "particle_on_spawn": "fx/artifacts/emergence_zhivokost_single",
                   "sound_on_spawn": [257, "artefacts/artefact_appear_default"]},
        "data": {"activation_hint": "st_rattle_activation_hint", "pickup_hint": "st_rattle_pickup_hint",
                 "active": {"duration": 10, "shots_sound_volume_3rd_person": 0,
                            "steps_sound_volume_3rd_person": 0},
                 "passive": {"srp_quiet_steps_modifier": f32(PASSIVE_QUIET)},
                 "amount": -1, "cooldown_sec": 40, "effect": "artefact_rattle", "spawn_sec": 1, "type": 8}}


def coil_options():
    """The pack's gameplay/items/artefacts/artefact_coil.options, value for value
    (scripts/coil/make_pack.py: 0.26g's Spring's keys with the Coil's values)."""
    return {
        "parameters": {"weight": f32(0.2)},
        "ui_desc": {"icon": [18, 1], "props_list": {},
                    "text_descriptions": {"name": "st_artefact_coil_name",
                                          "description": "st_artefact_coil_description"}},
        "object": {"model": "item/artefacts/artefact_coil",
                   "particle_on_spawn": "fx/artifacts/emergence_spring",
                   "sound_on_spawn": [257, "artefacts/artefact_appear_default"]},
        "data": {"activation_hint": "st_coil_activation_hint", "pickup_hint": "st_coil_pickup_hint",
                 "active": {"duration": 10, "radius": 10}, "passive": {"radius": 10, "interference": f32(0.1)},
                 "amount": -1, "cooldown_sec": 60, "effect": "artefact_coil", "spawn_sec": 1, "type": 13}}


def quiet_of(gain):
    """rattle_026g.c's quiet() in float32 steps."""
    gain = min(max(f32(gain), 0.0), 1.0)
    q = f32(f32(f32(1.0 - gain) * 65535.0) + 0.5)
    return 0xFFFF if q >= 65535.0 else int(q)


class SoundWorld:
    """A made-up match around the game's own sound code, for one exe: a
    carrier (place 3; the Game's inventory is his) and another player (place
    4, an inventory of his own, empty), each with his equipment's sound
    effect and a weapon's fire state, the world they play in (its sound
    scene, step manager and client with the camera), and the sound thread's
    side (a propagator of a played proxy, the listener's frame, the voice).
    Answered here: the scene's pool of proxies (0x65450, a fresh block), the
    command that hands a played proxy to the sound thread (0x5CEA0,
    recorded), the foot's ray, the step sound of a material (0x306D50), the
    weapon's record of the sound events it played (0x245430, none yet), the
    voice maker (0x59E70) and the sounds' own vtables. Everything between
    runs as the game's code: the animation event to the step's proxy, the
    shot's scheduled callback to its proxy, the point and hud proxies' makers
    (0x64F80, 0x65100) and constructors, their position and play, the
    propagator's constructor 0x5CB00, the listener's frame 0x5C7A0 and the
    voice's volume (notify_listener2 0x5C710..0x5C748, 0x633F0)."""
    DISTANCE = 8.0                                  # metres: amplitude 2 / 8 = 0.25
    VOLUME = 0.8                                    # the sound's own volume: a voice at 0.25 x 0.8 = 0.2

    def __init__(self, r, game):
        self.r = r
        self.game = game
        # The step guard asks for the thread id and the optional step log switch.
        r.word(0x870118, r.stub(lambda r: 1, 0))
        r.word(0x8701B4, r.stub(lambda r: 0, 12))
        r.word(0x870048, r.stub(lambda r: 0xFFFFFFFF, 28))  # CreateFileA, log unavailable
        self.made, self.played, self.voices = [], [], []
        # the world (+94h the sound scene, +9Ch the client; slot 13 the step manager, slot 7 the
        # materials), the client (+53ACh the camera, +5350h the sound world's holder), the scene's pool
        self.world = world = r.allocate(0x5000)
        # the scene whole: its listener not set (+2FAh), so patch 259 leaves a carrier's steps where
        # they are (heard() puts every propagator at DISTANCE)
        client, scene, pool = r.allocate(0x6000), r.allocate(0x400), r.allocate(0x40)
        self.camera, holder, sound_world = r.allocate(0x10), r.allocate(0x10), r.allocate(0x200)
        steps = r.allocate(0x40)
        r.word(world, r.vtable({7: (lambda r: 0x7777, 0), 13: (lambda r: steps, 0)}))
        r.word(world + 0x94, scene)
        r.word(world + 0x9C, client)
        r.word(client + 0x53AC, self.camera)
        r.word(client + 0x5350, holder)
        r.word(holder, r.vtable({2: (lambda r: sound_world, 0)}))
        r.word(scene + 0x188, pool)
        r.word(pool + 0x34, 16)                                       # 16 free, none taken
        r.stub(self.take, 0, at=0x65450, name="the scene's pool")
        r.stub(lambda r: self.played.append(r.arg(1)), 8, at=0x5CEA0, name="the sound thread's command")
        # the step manager (+4 the world) and its foot's ray: a hit (+1Ch of the ray's result) on material 7
        hit, collision, middle = r.allocate(0x10), r.allocate(0x10), r.allocate(0x200)
        r.word(steps + 4, world)
        r.word(world + 0x4D4C, middle)
        r.word(middle + 0x130, collision)
        r.word(middle + 0x12C, 0x7777)  # material manager
        r.word(hit, r.vtable({4: (lambda r: 7, 8)}))
        # Current step_ground calls the ray directly. Stock goes through the vtable. The direct one
        # replaces the Game's ray_test stub (the Sponge's cloud) at 0x75E20.
        def floor(r):
            result = r.arg(0)
            r.floats(result, [0.0, 0.0, 0.0, 0.5, 0.0, 1.0, 0.0])
            r.word(result + 0x1C, hit)
            r.word(result + 0x20, 7)
            r.emu.mem_write(result + 0x24, b"\0")
        r.word(collision, r.vtable({18: (floor, 0x20)}))
        r.stub(floor, 0x20, at=0x75E20, name="foot ray")
        # a sound (its intrusive count +D0h) and the step sound of the material
        self.sound = r.allocate(0x200)
        r.word(self.sound, r.vtable({7: (lambda r: 0x5555, 0)}))
        r.word(self.sound + 0xD0, 5)
        record = r.allocate(0x80)
        r.word(record + 0x20, self.sound)
        r.stub(lambda r: record, 0, at=0x306D50, name="the step sound of a material")
        # the carrier, and another player with no Rattle
        self.carrier = self.person(game.inventory, game.PLACE)
        self.player, self.effect, self.shot = self.carrier
        self.other = self.person(r.allocate(0x200), game.PLACE + 1)
        # the sound thread: the sound's interface for its propagators (slot 1 the envelope, +110h its
        # length; slot 2 the description: +4 dB at 1 m, +8 its volume), the voice maker
        self.description = r.allocate(0x40)
        r.float(self.description + 8, self.VOLUME)
        envelope, envelope_vt, holder_ = r.allocate(0x200), r.allocate(0x40), r.allocate(0x10)
        loud = r.allocate(0x20)                                       # `fld 1.0 / ret 8`: full loudness
        r.float(loud + 0x10, 1.0)
        r.emu.mem_write(loud, b"\xD9\x05" + struct.pack("<I", loud + 0x10) + b"\xC2\x08\x00")
        r.word(envelope_vt + 0x1C, loud)
        r.word(envelope, envelope_vt)
        r.word(envelope + 0x110, 1000)
        r.word(holder_, envelope)
        self.interface = r.allocate(0x10)
        r.word(self.interface, r.vtable({1: (lambda r: holder_, 4), 2: (lambda r: self.description, 0)}))
        r.stub(self.voice, 0xC, at=0x59E70, name="the voice maker")
        # XAudio2's source voice (the mixer's +10h): SetOutputVoices (vt+4) and SetVolume (vt+30h,
        # its volume what the speakers get), recorded
        self.set_volume = []
        self.xaudio = r.allocate(0x10)
        r.word(self.xaudio, r.vtable({1: (lambda r: 0, 8), 12: (lambda r: self.set_volume.append(
            struct.unpack("<f", struct.pack("<I", r.arg(1)))[0]), 0xC)}))
        r.stub(lambda r: 0, 0, at=0x245430, name="the weapon's played events")

    def person(self, inventory, place):
        """a player in `place` with `inventory`, his equipment's sound effect and his weapon's fire
        state's: (player, effect, shot)"""
        r, world = self.r, self.world
        # the game's player (+10Ch the inventory, +114h the place, +120h the world's core, +F474h the
        # world, +F470h the view (+358h 0: first person), +118h his transform's holder)
        player = r.allocate(0x10000)
        r.word(player + 0x10C, inventory)
        r.emu.mem_write(player + 0x114, bytes([place, 0]))
        r.word(player + 0x120, CORE)
        r.word(player + 0xF474, world)
        r.word(player + 0xF470, r.allocate(0x400))
        transform = r.allocate(0x80)
        r.word(player + 0x118, r.vtable({10: (lambda r: transform, 0)}))
        r.word(player + 0xD0, 5)                                      # his intrusive count (the camera's hold)
        r.float(player + 0x310, 1000.0)                               # no fall damage at the landing
        r.word(player + 0xF460, r.allocate(0x40))                     # the landing's steps (0x23FBE0): their
        r.floats(player + 0xF464, [1.0, 5.0])                         # sounds' table, speeds for a step and a
        r.word(player + 0xF46C, 0)                                    # hard one, the last one's time
        # his equipment's sound effect (+3Ch the player, +38h his movement, +40h the world, +44h feet set)
        effect = r.allocate(0x80)
        movement, inner = r.allocate(0x40), r.allocate(0x40)
        r.word(effect + 0x3C, player)
        r.word(effect + 0x38, inner)
        r.word(inner + 0x20, movement)
        r.word(movement + 0x24, 2)  # stand_run has a foot material
        r.word(effect + 0x40, world)
        r.emu.mem_write(effect + 0x44, b"\x01")
        # his weapon (+8 the user, +594h the user's game object, +650h its position) and its fire state
        # (weapon_core_fire_state 0xA04EE4, its weapon_sound_effect at +168h: +30h the weapon, +34h the
        # world, +0 the first person's sounds and +0Ch the ones of them playing, +18h and +24h the third
        # person's, +3Ah at most)
        weapon = r.allocate(0x800)
        r.word(weapon + 8, player)
        r.word(weapon + 0x594, player + 0x110)
        state = r.allocate(0x400)
        r.word(state, 0xA04EE4)
        shot = state + 0x168
        r.word(shot + 0x30, weapon)
        r.word(shot + 0x34, world)
        sounds = r.allocate(0x10)
        r.word(sounds, self.sound)
        for at in (0, 0x18):
            playing = r.allocate(0x40)
            r.word(shot + at, sounds)
            r.word(shot + at + 4, sounds + 4)
            r.word(shot + at + 0xC, playing)
            r.word(shot + at + 0x10, playing)
            r.word(shot + at + 0x14, playing + 0x40)
        r.emu.mem_write(shot + 0x3A, b"\x08")
        return player, effect, shot

    def take(self, r):
        proxy = r.allocate(0x90, 0xCD)
        self.made.append(proxy)
        return proxy

    def voice(self, r):
        voice, mixer = r.allocate(0x40), r.allocate(0x40)
        r.word(voice + 0x14, mixer)
        r.word(mixer + 0x10, self.xaudio)
        self.voices.append(mixer)
        return voice

    def view(self, player):
        """the camera on `player` in first person (his own game), or on no one (None: another's)"""
        self.r.word(self.camera + 4, player or 0)

    def step(self, first_person=False, who=None):
        """an animation's foot event of `who` (the carrier when None; 0x2A6470, event 0), in his own
        game in first person or in another's: the proxies played"""
        r = self.r
        player, effect, _ = who or self.carrier
        self.view(player if first_person else None)
        event = r.allocate(0x40)
        r.word(event, player)
        r.word(CORE + 0x18FC4, r.read(CORE + 0x18FC4) + 300)  # a fresh step for the replay guard
        r.word(event + 0x10, r.read(CORE + 0x18FC4) + 100)           # after the world's time
        before = len(self.played)
        value, cleanup = r.thiscall(0x2A6470, effect, event)
        return self.played[before:], (value, cleanup)

    def landing(self, speed=7.5, first_person=False):
        """the carrier's player::on_landing 0x1F3B30 at `speed`, 60 ms after the last, in his own
        game in first person or in another's: the proxies played"""
        r = self.r
        self.view(self.player if first_person else None)
        r.word(self.player + 0xF46C, 0)
        r.word(self.player + 0x324, 60)
        before = len(self.played)
        r.emu.reg_write(UC_X86_REG_XMM0, struct.unpack("<I", struct.pack("<f", speed))[0])
        _, cleanup = r.call(0x1F3B30, (struct.unpack("<I", struct.pack("<f", speed))[0],),
                            {UC_X86_REG_ECX: self.player})
        return self.played[before:], cleanup

    def fire(self, first_person=False, who=None):
        """the fire state's sound of `who`'s weapon (the carrier's when None), as the timer runs it
        (play_sound_callback 0x297E20 with the effect 0x2981A0 bound, sound 0, played), in his own
        game in first person or in another's: the proxies played"""
        r = self.r
        player, _, shot = who or self.carrier
        self.view(player if first_person else None)
        before = len(self.played)
        for at in (0xC, 0x24):                                        # nothing playing
            r.word(shot + at + 4, r.read(shot + at))
        r.emu.reg_write(UC_X86_REG_EBX, 0)
        _, cleanup = r.call(0x297E20, (0, 0, 0, 1), {UC_X86_REG_ECX: shot})
        return self.played[before:], cleanup

    def heard(self, proxy):
        """a propagator of `proxy` (the game's 0x5CB00) at DISTANCE in a listener's frame (0x5C7A0),
        its voice's volume (notify_listener2 0x5C710..0x5C748) and the voice started (0x5DB30, as
        0x63200 starts a new one), to its XAudio2 SetVolume: (its proxy, amplitude, HDR loudness, the
        voice's volume or None for no voice, the volume XAudio2 gets: 0 for no voice)"""
        r = self.r
        propagator = r.allocate(0x60)
        r.call(0x5CB00, (0,), {UC_X86_REG_EAX: proxy, UC_X86_REG_ECX: self.interface, UC_X86_REG_ESI: propagator})
        r.word(propagator + 0x24, 10)                                 # started 10 ms ago
        r.word(propagator + 0x2C, 1000)
        r.float(propagator + 0x38, self.DISTANCE)
        listener, span, array = r.allocate(0x400), r.allocate(8), r.allocate(4)
        r.word(array, propagator)
        r.word(span, array)
        r.word(span + 4, array + 4)
        before = len(self.voices)
        r.call(0x5C7A0, (listener, span), {UC_X86_REG_EAX: 16})
        volume, audible = None, 0.0
        if len(self.voices) > before:
            r.span(0x5C710, 0x5C748, {UC_X86_REG_EDI: propagator}, [0] * 10 + [self.description] + [0] * 8)
            volume = r.readf(self.voices[-1] + 0x2C)
            calls = len(self.set_volume)
            r.call(0x5DB30, (), {UC_X86_REG_EAX: self.voices[-1]}, until=0x5DBA9)
            audible = self.set_volume[-1] if len(self.set_volume) == calls + 1 else None
        return r.read(propagator + 8), r.readf(propagator + 0x4C), r.readf(propagator + 0x40), volume, audible


def hold(emu, game, states):
    """the Game's inventory's artefact slots 13..18: a Rattle cooked by `emu`'s cook in each state"""
    emu.word(game.inventory + 0x168, game.inventory + 0x10C + 13 * 4)
    emu.word(game.inventory + 0x16C, 6)
    for slot in range(13, 19):
        emu.word(game.inventory + 0x10C + 4 * slot, 0)
    for slot, state in zip(range(13, 19), states):
        memory = emu.allocate(R_SIZE, 0xAB)
        emu.thiscall(0x25E660, game.cook, memory, game.resource_ptr, emu.allocate(4), game.scene)
        emu.word(memory + 0x25C, game.dict_item)
        emu.thiscall(emu.read(emu.read(memory) + 4 * 28), memory, CORE)
        emu.word(memory + STATE_AT, state)
        emu.word(game.inventory + 0x10C + 4 * slot, memory)


def trap_contacts(check, r, game, world, make):
    """Run an armed trap's tick, contact list, entry, owner checks and state change.
    Supply physics overlaps, answer removal from physics and record the damage call."""
    player, follower = world.player, world.other[0]
    for who, source in ((player, game.player), (follower, game.make_player(4))):
        r.word(who + 0x6B8, r.read(source + 0x6B8))
        r.word(who + 0x108, 0xA10B04)
        r.word(r.read(who + 0x10C) + 0x174, who + 0x108)
        r.emu.mem_write(who + 0x33C, b"\x01")
    hold(r, game, ())
    r.word(game.inventory + 0x168, game.inventory + 0x10C + 13 * 4)
    r.word(game.inventory + 0x16C, 2)
    item, _, _ = make(r, game, 14)  # second container, first empty
    motion = r.read(r.read(world.effect + 0x38) + 0x20) + 0x24
    carrier_team = r.read(player + 0x6B8) + 0x45EC
    other_team = r.read(follower + 0x6B8) + 0x45EC
    r.word(carrier_team, 1)
    r.word(other_team, 2)

    def body(who):
        # The loose_ptr points four bytes into the physics body. Its user
        # casts to a hit receiver (slot 0) and to its player (slot 2).
        holder, obj, user = r.allocate(16), r.allocate(32), r.allocate(4)
        r.word(holder, obj + 4)
        r.word(holder + 4, 1)
        r.word(obj + 0xC, user)
        r.word(user, r.vtable({0: (lambda r: user, 0), 2: (lambda r: who, 0)}))
        return holder, user

    runner, first_hit = body(player)
    behind, next_hit = body(follower)
    contacts, victims = [], []

    def overlaps(r):
        out = r.arg(1)
        for obj in contacts:
            r.word(r.read(out + 4), obj)
            r.word(out + 4, r.read(out + 4) + 4)
            r.word(obj + 4, r.read(obj + 4) + 1)

    def touching(r):
        obj = r.arg(0)
        r.word(obj + 4, r.read(obj + 4) - 1)
        return 1

    r.stub(overlaps, 8, at=0x3579F0)
    r.stub(touching, 4, at=0x357C20)
    r.stub(lambda r: None, 4, at=0x2F83C0)   # remove the use prompt
    r.stub(lambda r: r.emu.mem_write(r.arg(0) + 0x1C, b"\0"), 4, at=0x308170)  # take the sensor out
    r.stub(lambda r: victims.append(r.arg(3)), 16, at=0x304A40)

    def place(owner, table=0xA045AC):
        trap, kit = r.allocate(0x300), r.allocate(0x300)
        r.word(kit + 0x250, r.read(owner + 0x10C))
        r.word(kit + 0x28C, 8000)
        r.word(kit + 0x298, 8)
        r.word(trap + 0x194, kit)
        r.word(trap + 0x198, 1)
        r.word(trap + 0x260, 0xFFFFFFFF)
        sensor = trap + 0x10
        inside, geometries, geometry, ghost, obj = (r.allocate(n) for n in (8, 4, 32, 32, 0x120))
        r.word(sensor, table)
        r.word(sensor + 8, inside)
        r.word(sensor + 12, inside)
        r.word(sensor + 16, inside + 8)
        r.word(sensor + 20, geometries)
        r.word(sensor + 24, 1)
        r.word(sensor + 28, 1)
        r.word(geometries, geometry)
        r.word(geometry + 0x18, ghost)
        r.word(ghost + 0x18, obj)
        r.word(obj + 0x114, 2)  # room for the two possible contacts
        return trap

    def tick(trap, *bodies):
        contacts[:] = bodies
        victims.clear()
        _, pop = r.thiscall(0x304DB0, trap, 50, 100000, 1)
        assert pop == 12 and r.read(runner + 4) == r.read(behind + 4) == 1
        assert r.read(trap + 0x18) == r.read(trap + 0x1C)  # no protected body remembered
        return r.read(trap + 0x198), list(victims)

    safe, caught = (1, []), (2, [first_hit])
    game.modifier(40, 1 << 19)
    # The controller's effective crouch is independent of the requested stance.
    wrapper, controller = r.allocate(8), r.allocate(0x300)
    r.word(player + 0x494, wrapper)
    r.word(wrapper, controller)

    def crouch(on):
        r.emu.mem_write(controller + 0x201, bytes([int(on)]))

    crouch(False)
    r.word(player + 0x330, 0x100)
    check("passive Rattle II: pressing crouch while still standing triggers the trap",
          tick(place(follower), runner) == caught)
    r.word(player + 0x330, 0)
    crouch(True)
    r.word(motion, 1)  # crouch_walk
    game.modifier(40, 0)
    check("crouching with a passive Rattle needs Rattle II", tick(place(follower), runner) == caught)
    game.modifier(40, 1 << 19)
    r.word(game.inventory + 0x16C, 1)
    check("crouching with Rattle II needs a carried Rattle", tick(place(follower), runner) == caught)
    r.word(game.inventory + 0x16C, 2)
    trap = place(follower)
    check("passive Rattle II: crouch across the trap and leave it armed for the next player",
          tick(trap, runner) == safe and tick(trap) == safe and tick(trap, behind) == (2, [next_hit]))
    trap = place(follower)
    check("effective crouch protects after the key is released", tick(trap, runner) == safe)
    crouch(False)
    check("standing up on the same trap triggers it immediately", tick(trap, runner) == caught)
    r.thiscall(r.read(r.read(item) + 11 * 4), item, 1, 90000)
    game.modifier(40, 1 << 18)
    check("an active Rattle without Rattle II gives no protection", tick(place(follower), runner) == caught)
    game.modifier(40, (1 << 19) | (1 << 18))
    r.word(motion, 3)  # stand_sprint
    steps, _ = world.step()
    trap = place(follower)
    check("Rattle II sprint: quiet step, enemy trap still armed after crossing",
          len(steps) == 1 and r.read(steps[0] + QUIET, 2) == 65535
          and tick(trap, runner) == safe and tick(trap) == safe)
    check("the same trap can catch a pursuer", tick(trap, behind) == (2, [next_hit]))
    check("a protected first contact does not mask another entrant in the same tick",
          tick(place(player), runner, behind) == (2, [next_hit]))
    r.word(other_team, 1)
    r.word(motion, 2)
    check("Rattle II also crosses allied and own traps",
          tick(place(follower), runner) == safe and tick(place(player), runner) == safe)
    table = r.allocate(0x48)
    r.emu.mem_write(table, r.bytes(0xA045AC, 0x48))
    check("unrelated sensors still see this player", tick(place(follower, table), runner) == caught)
    r.word(motion, 0)
    trap = place(player)
    before = tick(trap, runner)
    r.thiscall(r.read(r.read(item) + 29 * 4), item, 10000, 100000)
    check("standing on a trap at expiry: caught without leaving and re-entering",
          before == safe and r.read(item + STATE_AT) == 3 and tick(trap, runner) == caught)

    crouch(True)
    check("Rattle II also protects a crouched carrier during cooldown",
          r.read(item + COOLDOWN) > 0 and tick(place(follower), runner) == safe)
    crouch(False)

    # Put the two sound emitters themselves in the core roster. A registered
    # Rattle takes its recipients on the press, including the 6 m boundary.
    for who in (player, follower):
        r.word(game.places + 0x30 * r.read(who + 0x114, 1), who)
    r.emu.mem_write(item + 0x27E, b"\x00")
    r.word(item + 0x248, CORE)
    r.word(item + COOLDOWN, 0)
    r.emu.mem_write(item + 0x286, b"\x00\x00")
    r.floats(player + 0x43C, [0.0, 0.0, 0.0])
    r.floats(follower + 0x43C, [0.0, 6.0, 0.0])
    cascade, rattle_ii = 1 << 8, 1 << 19
    game.modifier(40, cascade | rattle_ii)
    game.modifier(43, 1 << 20)
    r.thiscall(r.read(r.read(item) + 11 * 4), item, 1, 150000)
    r.floats(follower + 0x43C, [0.0, 30.0, 0.0])

    def quiet_marks(own):
        return [r.read(play(first_person=own, who=world.other)[0][0] + QUIET, 2)
                for play in (world.step, world.fire)]

    check("Cascade at 6 m silences the teammate's point and first-person step and shot after separation",
          quiet_marks(False) == quiet_marks(True) == [65535, 65535])
    trap = place(player)
    check("the carrier's Rattle II protects a teammate with no Rattle",
          tick(trap, behind) == safe)
    game.modifier(40, cascade)
    game.modifier(40, rattle_ii, follower)
    check("the recipient's own Rattle II cannot upgrade a shared Rattle",
          tick(place(player), behind) == (2, [next_hit]) and quiet_marks(False) == [65535, 65535])
    game.modifier(40, cascade | rattle_ii)
    r.thiscall(r.read(r.read(item) + 29 * 4), item, 10000, 160000)
    check("expiry restores the teammate's sound and the same trap catches them in place",
          tick(trap, behind) == (2, [next_hit]) and quiet_marks(True) == [0, 0])


def real_path(check, built, original, options, make):
    """The sounds of a carrier, from the game's own event to the volume
    XAudio2 gets, in another player's game and in his own, in the build and
    the original (SoundWorld)."""
    worlds = {}
    for name, data in (("build", built), ("original", original)):
        emu = Run(pe_sections(data))
        game = Game(emu, options)
        worlds[name] = (emu, game, SoundWorld(emu, game))
    r, game, w = worlds["build"]
    stock, stock_game, s = worlds["original"]
    full = SoundWorld.VOLUME * 2.0 / SoundWorld.DISTANCE              # 0.2: what everyone hears unquieted
    near = lambda a, b: a is not None and b is not None and abs(a - b) < 1e-4

    def one(world, played):
        """the one proxy played, made by the scene's pool, as a listener hears it: (the propagator's
        proxy is it, its quiet, amplitude, HDR loudness, the voice's volume, its kind +80h: 0 a point
        proxy, 3 a hud one, the volume XAudio2 gets)"""
        if len(played) != 1 or played[0] != world.made[-1]:
            return None
        proxy, amplitude, loudness, volume, audible = world.heard(played[0])
        return (proxy == played[0], world.r.read(played[0] + QUIET, 2), amplitude, loudness, volume,
                world.r.read(played[0] + HUD_KIND), audible)

    def gains(*heard):
        """the audible gain of each: the volume XAudio2 gets over the unquieted 0.2"""
        return [h and h[6] is not None and round(h[6] / full, 4) for h in heard]

    def sounds(make, kind, holds, label):
        """`make()` with the Rattles of each of `holds`, beside the original's with the last: the cases'
        heard, the original's, and whether each is one proxy of `kind` that the propagator holds"""
        heard = {}
        for states in holds:
            hold(r, game, states)
            heard[states] = one(w, make(w)[0])
        hold(stock, stock_game, holds[-1])
        original = one(s, make(s)[0])
        whole = all(h and h[0] and h[5] == kind for h in list(heard.values()) + [original])
        return [heard[k] for k in holds], original, whole

    steps = lambda own: (lambda world: world.step(first_person=own)[0:1])
    fires = lambda own: (lambda world: world.fire(first_person=own)[0:1])
    for own, kind, where in ((False, 0, "others hear (a point proxy: 0x64F80 at 0x65874, 0x65670 at 0x297F79)"),
                             (True, 3, "the carrier hears in his own game (in first person: a hud proxy, 0x65100 "
                                       "at 0x65803 and 0x297F5E)")):
        (none, passive, active), original, whole = sounds(steps(own), kind, ((), (3,), (4,)), "step")
        check(f"a step {where}, from his animation's foot event (on_player_sound_event 0x2A6470, on_foot_step, "
              "on_step 0x248AD0, play_sound 0x657C0, the proxy's constructor, position and play) to the volume "
              "XAudio2 gets (the propagator 0x5CB00, calculate_hdr_audio_frame 0x5C7A0, the voice's volume "
              "0x5C710..0x633F0, the voice started 0x5DB30, SetVolume): audible gain 1 with no Rattle (0.2 at 8 m, "
              f"the original's too with an active one) and carried (no mark: its steps are patch 259's, how far), "
              f"{ACTIVE_STEPS:g} active (no voice)",
              whole and gains(none, passive, active, original) == [1.0, 1.0, ACTIVE_STEPS, 1.0]
              and near(none[4], full) and near(none[6], full) and active[4] is None
              and [none[1], passive[1], active[1], original[1]] == [0, 0, 0xFFFF, 0]
              and abs(passive[3] - none[3]) < 1e-3,
              f"audible {gains(none, passive, active, original)} (the last the original's)")

        hold(r, game, (3, 3))
        played, cleanup = w.landing(first_person=own)
        landing = one(w, played)
        hold(r, game, (4, 3))
        played, active_cleanup = w.landing(first_person=own)
        active_landing = one(w, played)
        check(f"a landing {where}, from player::on_landing 0x1F3B30 (its step 0x23FBE0, on_step, 0x657C0): two "
              f"carried Rattles, audible gain 1 (not marked); one active and one carried, {ACTIVE_STEPS:g}; ret 4, "
              "nothing pending after",
              landing and landing[0] and landing[5] == kind and gains(landing) == [1.0] and landing[1] == 0
              and active_landing and gains(active_landing) == [ACTIVE_STEPS] and active_landing[1] == 0xFFFF
              and cleanup == active_cleanup == 4 and r.read(STATE) == 0, str(gains(landing, active_landing)))

        (bare, passive_shot, active_shot, two_active), original, whole = sounds(
            fires(own), kind, ((), (3,), (4,), (4, 4)), "shot")
        check(f"a shot {where}, from the fire state's sound as its timer runs it (play_sound_callback 0x297E20, "
              "the weapon_sound_effect at +168h of weapon_core_fire_state) to the volume XAudio2 gets: audible "
              f"gain 1 with no Rattle and carried (the original's 1 with two active), {ACTIVE_SHOTS:g} active, one "
              "or two (no voice)",
              whole and gains(bare, passive_shot, active_shot, two_active, original) == [1.0, 1.0, ACTIVE_SHOTS,
                                                                                         ACTIVE_SHOTS, 1.0]
              and active_shot[4] is None and two_active[4] is None and active_shot[1] == 0xFFFF,
              f"audible {gains(bare, passive_shot, active_shot, two_active, original)}")

    # Another player's own game while the carrier's two Rattles are active: his own sounds as they were.
    hold(r, game, (4, 4))
    step_played, (value, cleanup) = w.step(first_person=True, who=w.other)
    his_step = one(w, step_played)
    shot_played, shot_cleanup = w.fire(first_person=True, who=w.other)
    his_shot = one(w, shot_played)
    check("another player's own step and shot in his own game (hud proxies), the carrier's two Rattles "
          "active: not marked, audible gain 1 each; eax 0, ret 4 and 10h, nothing pending after",
          his_step and his_shot and his_step[0] and his_shot[0] and [his_step[5], his_shot[5]] == [3, 3]
          and [his_step[1], his_shot[1]] == [0, 0] and gains(his_step, his_shot) == [1.0, 1.0]
          and (value, cleanup, shot_cleanup, r.read(STATE)) == (0, 4, 0x10, 0),
          f"audible {gains(his_step, his_shot)}")

    trap_contacts(check, r, game, w, make)


def check_mist(check, pack, tiers):
    """Both views and their worn variants use the dimmer light and thinner mist."""
    def asset(name):
        return bcw.load(os.path.join(pack, "files", name))

    def rgb(value):
        return tuple(round(c, 3) for c in value[:3])

    grey = (0.26, 0.27, 0.28)
    materials = [asset(f"material_instances/fx/artifacts/{name}_rattle.material")
                 for name in ("up", "stroke_scroll", "rays")]
    check("active Rattle mist uses cool grey for all three emissive materials",
          all(rgb(m["material"]["forward"]["effect"]["constant_emissive"]["value"]) == grey for m in materials))

    def mist(suffix, intensity):
        tree = asset(f"particles/fx/artifacts/human_rattle{suffix}.particle")
        sources = tree["data_sources"]
        emitters = tree["LOD 0"]["children"].values()
        lights = [action["properties"]["LightColor"] for e in emitters for action in e["children"].values()
                  if "LightColor" in action["properties"]]
        if len(lights) != 1 or any(rgb(light["source"]["data"]["ramp"]["key0"]["value"]) != grey
                                   for light in (lights[0], sources["color"]["color0"])):
            return False
        rates = {}
        for emitter in emitters:
            props = emitter["properties"]
            rate = props["Rate"]
            if rate["source"] != sources["float"][rate["selected_source"]]["source"]:
                return False
            rates[props["Name"]] = rate["source"]["data"]["curve0"]["key0"]["position"][1]
            # MaxParticles has a floor of one, even when tier 28 emits nothing.
            if props["Name"] == "up" and props["MaxParticles"] != max(1, math.ceil(650 * intensity)):
                return False
        return all(math.isclose(rates[name], full * intensity, abs_tol=0.0001)
                   for name, full in (("up", 65), ("up_light", 13), ("rays", 130), ("distortion", 13)))

    check("cool grey light, 65% base emission and normal wear in first and third person",
          all(mist(("" if not tier else f"_wear_{tier}") + view, round(255 * 0.8**tier) / 255)
              for tier in [0, *tiers] for view in ("", "_fp")))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original")
    parser.add_argument("--pack", default=os.environ.get("SRP_RATTLE_PACK", PACK),
                        help="the content pack's folder (rattle@8: private/content-packs/rattle-8)")
    args = parser.parse_args()
    original = open(args.original, "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    options = bcw.dump(rattle_options())
    results = []

    def check(what, ok, detail=""):
        results.append(bool(ok))
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f": {detail}" if detail else ""))

    run, stock = Run(pe_sections(built)), Run(pe_sections(original))
    game, stock_game = Game(run, options), Game(stock, options)
    r = run
    vt = lambda emu, obj, slot: emu.read(emu.read(obj) + 4 * slot)
    pending = lambda: r.read(STATE)
    # Each slot of ours, as entered: its name and the return address on the stack (who called it).
    entered = []
    for name in ("rt_ui_info", "rt_serialize", "rt_deserialize", "rt_tick_impl", "rt_enable_active",
                 "rt_disable_active", "rt_active_effect_ended"):
        r.emu.hook_add(UC_HOOK_CODE, lambda emu, address, size, name: entered.append(
            (name, r.read(emu.reg_read(UC_X86_REG_ESP)))), name, begin=SYMBOLS[name], end=SYMBOLS[name])
    rust = next((base.IMAGE_BASE + rva, base.IMAGE_BASE + rva + size)
                for name, rva, size, *_ in base.Headers(built).sections(built) if name.rstrip(b"\0") == b".srpx")
    called_from = lambda name, start, end: [ret for n, ret in entered if n == name and start <= ret < end]

    # 1. The cook: the size and the object.
    size, cleanup = r.thiscall(0x25E770, game.cook, game.resource_ptr)
    stock_size, _ = stock.thiscall(0x25E770, stock_game.cook, stock_game.resource_ptr)
    check("the artefact cook's size for type 8 is the Rattle's (378h; the original 360h), ret 4",
          size == R_SIZE and cleanup == 4 and stock_size == 0x360, f"{size:#x}, the original {stock_size:#x}")

    def make(emu, fixture, slot=None):
        memory = emu.allocate(R_SIZE, 0xAB)
        made, cleanup = emu.thiscall(0x25E660, fixture.cook, memory, fixture.resource_ptr, emu.allocate(4),
                                     fixture.scene)
        emu.word(memory + 0x25C, fixture.dict_item)
        emu.thiscall(vt(emu, memory, 28), memory, CORE)
        if slot is not None:
            emu.emu.mem_write(memory + 0x260, struct.pack("<H", 1))
            emu.word(memory + 0xD0, 2)
            emu.word(fixture.inventory + 0x10C + 4 * slot, memory)
            emu.thiscall(vt(emu, memory, 10), memory, fixture.inventory, slot)
            emu.thiscall(vt(emu, memory, 12), memory)
        return memory, made, cleanup

    rattle, made, cleanup = make(r, game)
    stock_rattle, _, _ = make(stock, stock_game)
    check("construct for type 8: Rattle's object (its drawable's vtable 0xA061B8, the scene) under the Rattle's "
          "vtable; the original's vtable 0xA06124; ret 10h",
          made == rattle and cleanup == 0x10 and r.read(rattle) == SYMBOLS["rt_vtable"] + 4
          and r.read(rattle + 0x340) == 0xA061B8 and r.read(rattle + 0x34C) == game.scene
          and stock.read(stock_rattle) == 0xA06124 and r.read(rattle + 0x27C, 2) == 0xFFFF
          and r.read(rattle + 0x274) == 40000 and r.read(rattle + 0x278) == 1000,
          f"vtable {r.read(rattle):#x}, amount {r.read(rattle + 0x27C, 2):#x}, cooldown {r.read(rattle + 0x274)}, "
          f"spawn {r.read(rattle + 0x278)}")
    check(f"the config's numbers: duration 10000 ms (data/active), passive quiet steps {PASSIVE_QUIET:g} (for patch "
          f"259), active steps {ACTIVE_STEPS:g}, active shots {ACTIVE_SHOTS:g}, nothing left of an active",
          r.read(rattle + R_DURATION) == 10000 and r.readf(rattle + R_PASSIVE_QUIET) == f32(PASSIVE_QUIET)
          and r.readf(rattle + R_ACTIVE_STEPS) == ACTIVE_STEPS and r.readf(rattle + R_ACTIVE_SHOTS) == ACTIVE_SHOTS
          and r.read(rattle + R_LEFT) == 0)
    from check_sponge_026g import config_resource, sponge_options
    pointer = config_resource(r, CONFIG + 0x8000, sponge_options())
    memory = r.allocate(0x700, 0xAB)
    made, _ = r.thiscall(0x25E660, game.cook, memory, pointer, r.allocate(4), game.scene)
    check("type 12 is still the Sponge's (the Sponge's switch before the type 8 case)",
          made == memory and r.read(memory) == ARENA.symbols["sponge_artefact_vtable"] + 4, f"{r.read(memory):#x}")

    # 2. In an inventory, the press, the active's ticks; the original beside it.
    first, _, _ = make(r, game, 13)
    second, _, _ = make(r, game, 14)
    stock_one, _, _ = make(stock, stock_game, 13)
    check("picked up: state 3 (passive)", r.read(first + STATE_AT) == 3 and r.read(second + STATE_AT) == 3
          and stock.read(stock_one + STATE_AT) == 3)
    game.modifier(39, 0.2)
    entered.clear()
    _, cleanup = r.thiscall(vt(r, first, 11), first, 1, 100000)
    check("driven: slot 32, enable_active(time), through artefact_base::action 0x313300 (patch 54's press of "
          "every ready one of the kind, returning to native action): both Rattles active from it (state 4, +2A0h "
          "the time), each for its duration as the holder's artefact_duration modifier makes it (10000 x 1.2 = "
          "12000 ms); ret 8",
          cleanup == 8 and len(called_from("rt_enable_active", *rust)) == 2 and [r.read(x + STATE_AT) for x in (first, second)] == [4, 4]
          and [r.read(x + ACTIVATED) for x in (first, second)] == [100000, 100000]
          and [r.read(x + R_LEFT) for x in (first, second)] == [12000, 12000],
          str([(r.read(x + STATE_AT), r.read(x + R_LEFT)) for x in (first, second)]))
    game.modifier(39, 0.0)
    stock.thiscall(vt(stock, stock_one, 11), stock_one, 1, 100000)
    stock.thiscall(vt(stock, stock_one, 29), stock_one, 50, 100050)
    check("the original's Rattle: active (state 4) at the press, back to its passive at the first tick with its "
          "cooldown (40000 ms) running: 0.20e's stub active_effect_ended is true at once",
          stock.read(stock_one + STATE_AT) == 3 and stock.read(stock_one + COOLDOWN) == 40000,
          f"state {stock.read(stock_one + STATE_AT)}, cooldown {stock.read(stock_one + COOLDOWN)}")
    info = r.allocate(8)
    r.thiscall(vt(r, first, 18), first, info)
    check("the hud's info while active: artefact_base's (the dict id, the count) and the seconds left, ceil(12000 / "
          "1000) = 12", r.read(info + 2, 2) == 12 and r.read(info + 4, 2) == 1, r.bytes(info, 8).hex())
    time, ticks = 100000, 0
    entered.clear()
    while r.read(first + STATE_AT) == 4 and ticks < 1000:
        time += 50
        r.thiscall(vt(r, first, 29), first, 50, time)
        ticks += 1
        if ticks == 239:
            left_before_end = r.read(first + R_LEFT)
    check("ticked every 50 ms: active for 240 ticks (12000 ms; 50 left at the 239th), then its passive (state 3) "
          "with the cooldown cooldown_sec x 1000 (40000)",
          ticks == 240 and left_before_end == 50 and r.read(first + STATE_AT) == 3 and r.read(first + COOLDOWN) == 40000
          and r.read(first + R_LEFT) == 0, f"{ticks} ticks, state {r.read(first + STATE_AT)}, "
          f"cooldown {r.read(first + COOLDOWN)}")
    check("driven: slot 30, tick_impl(dt, time), through artefact_base::tick 0x313200: called by it at each of "
          "the 240 ticks, the time left taken down by dt (50), not by the time",
          len(called_from("rt_tick_impl", *rust)) == 240 and left_before_end == 50)
    check("driven: slot 35, active_effect_ended, through artefact_base::tick 0x313200: asked at each tick, true "
          "at the 240th (the cooldown started then, not before)",
          len(called_from("rt_active_effect_ended", *rust)) == 240 and r.read(first + COOLDOWN) == 40000)
    check("driven: slot 34, disable_active, through artefact_base::decrement_amount 0x313530: once, at the "
          "active's end (amount -1: the Rattle is not used up)",
          len(called_from("rt_disable_active", *rust)) == 1 and len(entered) == 240 * 2 + 1
          and r.read(first + 0x27C, 2) == 0xFFFF, str(sorted(set((n, hex(a)) for n, a in entered))))
    r.thiscall(vt(r, first, 18), first, info)
    check("the hud's timer at 0 after it", r.read(info + 2, 2) == 0)
    _, cleanup = r.thiscall(vt(r, first, 11), first, 1, time)
    check("a press while cooling fires the ready one (the second, still active, is not): nothing new",
          cleanup == 8 and r.read(first + STATE_AT) == 3 and r.read(second + STATE_AT) == 4)

    # 3. Serialization: the time left in state 4, nothing more in the others.
    def write(emu, obj):
        writer, buffer = emu.allocate(0x20), emu.allocate(0x10)
        emu.word(writer + 0x14, buffer)
        emu.word(buffer + 4, emu.allocate(0x10))
        emu.word(buffer + 8, 0x10)
        emu.emu.mem_write(0x1F1D32C, b"\x00\x00")
        _, cleanup = emu.thiscall(vt(emu, obj, 26), obj, writer, 0)
        return emu.bytes(emu.read(buffer + 4), emu.read(buffer + 0xC)), cleanup

    def load(emu, obj, blob):
        reader, source = emu.allocate(12), emu.allocate(len(blob) + 16)
        emu.emu.mem_write(source, blob)
        emu.word(reader, source)
        emu.word(reader + 8, len(blob))
        emu.word(reader + 4, source)
        _, cleanup = emu.thiscall(vt(emu, obj, 27), obj, reader, 0, 0)
        return emu.read(reader + 4) - source, cleanup

    def resize(emu):                                   # a writer's buffer grows (the Sponge's check's)
        buffer, size = emu.emu.reg_read(UC_X86_REG_EAX), emu.arg(0)
        if size > emu.read(buffer + 8):
            grown = emu.allocate(size + 0x400)
            emu.emu.mem_write(grown, emu.bytes(emu.read(buffer + 4), emu.read(buffer + 0xC)))
            emu.word(buffer + 4, grown)
            emu.word(buffer + 8, size + 0x400)
        emu.word(buffer + 0xC, size)
    for emu in (r, stock):
        emu.stub(resize, 4, at=0x7AB30)
    r.word(second + R_LEFT, 4321)
    active_blob, cleanup = write(r, second)
    passive_blob, _ = write(r, first)
    stock_blob, _ = write(stock, stock_one)
    fresh, _, _ = make(r, game)
    read, read_cleanup = load(r, fresh, active_blob)
    check("serialize in state 4: artefact_base's then the u32 time left (4321); deserialize reads it all back "
          "(state 4, the time, +2A0h); ret 8 and 0Ch",
          cleanup == 8 and read_cleanup == 0xC and read == len(active_blob) and active_blob.endswith(struct.pack("<I", 4321))
          and r.read(fresh + STATE_AT) == 4 and r.read(fresh + R_LEFT) == 4321 and r.read(fresh + ACTIVATED) == 100000,
          f"{len(active_blob)} bytes, read {read}")
    again, _ = write(r, fresh)
    r.word(fresh + R_LEFT, 777)
    read, _ = load(r, fresh, passive_blob)
    check("in state 3 artefact_base's alone (the original's Rattle's bytes, its length); loaded, nothing left of "
          "an active", again == active_blob and len(passive_blob) == len(stock_blob) and read == len(passive_blob)
          and r.read(fresh + STATE_AT) == 3 and r.read(fresh + R_LEFT) == 0,
          f"{len(passive_blob)} and the original {len(stock_blob)} bytes")

    # 4. The quiet of a player's steps and shots.
    r.word(game.inventory + 0x168, game.inventory + 0x10C + 13 * 4)
    r.word(game.inventory + 0x16C, 6)
    rt_steps, rt_shot = SYMBOLS["rt_steps"], SYMBOLS["rt_shot"]
    slots = [game.inventory + 0x10C + 4 * s for s in range(13, 19)]

    def holding(states):
        """the player's artefact slots: a Rattle in each given state"""
        for at in slots:
            r.word(at, 0)
        for at, state in zip(slots, states):
            obj, _, _ = make(r, game)
            r.word(obj + STATE_AT, state)
            r.word(at, obj)

    def steps_quiet(player):
        _, cleanup = r.call(rt_steps, (player,))
        return pending(), cleanup

    weapon, handler, pistol, other = r.allocate(0x600), r.allocate(0x400), r.allocate(0x400), r.allocate(0x400)
    r.word(weapon + 8, game.player)
    for obj, vtable, at in ((handler, 0xA04EE4, 0x168), (pistol, 0xA05248, 0x170), (other, 0xA04E00, 0x168)):
        r.word(obj, vtable)
        r.word(obj + at + 0x30, weapon)

    def shot_quiet(effect):
        proxy, out = r.allocate(0x90), r.allocate(4)
        r.word(out, proxy)
        _, cleanup = r.call(rt_shot, (effect, out))
        return r.read(proxy + QUIET, 2), cleanup

    cases = []
    A, S = ACTIVE_STEPS, ACTIVE_SHOTS
    for states, steps, shots in (((), 1.0, 1.0), ((3,), 1.0, 1.0), ((3, 3, 3), 1.0, 1.0),
                                 ((4,), A, S), ((4, 4), A * A, S * S), ((4, 4, 4, 4), A ** 4, S ** 4),
                                 ((4, 3), A, S), ((5, 5), 1.0, 1.0)):
        holding(states)
        step_q, step_cleanup = steps_quiet(game.player)
        shot_q, shot_cleanup = shot_quiet(handler + 0x168)
        g_steps = 1.0
        for s in states:
            g_steps *= {4: f32(A)}.get(s, 1.0)
        cases.append((states, step_q, quiet_of(g_steps), shot_q, quiet_of(shots), step_cleanup, shot_cleanup))
        check(f"Rattles in states {states or 'none'}: steps x{steps:g} (quiet {step_q}), shots x{shots:g} "
              f"(quiet {shot_q}); stdcall, 4 and 8",
              step_q == quiet_of(g_steps) and shot_q == quiet_of(shots) and step_cleanup == 4 and shot_cleanup == 8,
              f"expected {quiet_of(g_steps)}, {quiet_of(shots)}")
    holding((4,))
    check("a pistol's fire state (its effect at +170h, 0xA05248) is a shot too; another handler state's sound "
          "(reload, show, ...) and a weapon without a user are not quieted",
          shot_quiet(pistol + 0x170)[0] == quiet_of(S) and shot_quiet(other + 0x168)[0] == 0
          and (r.word(weapon + 8, 0) or shot_quiet(handler + 0x168)[0] == 0))
    r.word(weapon + 8, game.player)
    check(f"percent (gain, from the quiet): carried steps 100 % for one and three (not marked); active steps and "
          f"shots {A * 100:g} and {S * 100:g} % for one, two, four",
          [c[1] for c in cases[1:3]] == [0, 0]
          and [round(1 - c[1] / 65535, 4) for c in cases[3:6]] == [A] * 3
          and [round(1 - c[3] / 65535, 4) for c in cases[3:6]] == [S] * 3)

    # Worn copies (patch 109 counts a copy's uses at +286h; each keeps 80 % of its power, the holder no
    # Artifact-master): a factor f is 1 - (1 - f) x the power, the active's the power it fired with.
    worn = []
    for state, spent, steps, shots in ((3, 1, 1.0, 1.0), (3, 2, 1.0, 1.0), (4, 1, A, S),
                                       (4, 2, 1 - (1 - A) * 0.8, 1 - (1 - S) * 0.8),
                                       (4, 3, 1 - (1 - A) * 0.64, 1 - (1 - S) * 0.64)):
        holding((state,))
        r.emu.mem_write(r.read(game.inventory + 0x10C + 4 * 13) + 0x286, spent.to_bytes(2, "little"))
        worn.append((steps_quiet(game.player)[0], shot_quiet(handler + 0x168)[0], quiet_of(steps), quiet_of(shots)))
    check("a worn active Rattle takes off its share of full power's part (rt's gains ask patch 109, "
          "artefact.rattle_gains): a carried one after one or two uses not marked; its second "
          f"activation (the first fired at full power) steps and shots x{1 - (1 - A) * 0.8:g}, its third "
          f"x{1 - (1 - A) * 0.64:g}",
          all((a, b) == (c, d) for a, b, c, d in worn), str(worn))

    # 5. The hooks in the game's code.
    holding((4,))
    # on_player_sound_event: the steps' quiet pending while it runs, none after
    seen = []
    r.emu.hook_add(UC_HOOK_CODE, lambda emu, address, size, user: seen.append(r.read(STATE)),
                   begin=0x2A6475, end=0x2A6475)
    sound_effect, event, someone = r.allocate(0x80), r.allocate(0x40), r.allocate(0x200)
    r.word(sound_effect + 0x3C, game.player)
    r.word(game.player + 0x120, 0)
    r.word(event, someone)
    value, cleanup = r.thiscall(0x2A6470, sound_effect, event)
    check(f"on_player_sound_event (0x2A6470): runs with the player's steps' quiet pending (an active Rattle: quiet of "
          f"{A * 100:g} %), its own code after the entry's two instructions; nothing pending after it; eax 0, ret 4",
          seen == [quiet_of(A)] and pending() == 0 and value == 0 and cleanup == 4, f"{seen}, {pending()}")

    # 0x657C0's point proxy, marked with what is pending
    made_proxies = []

    def new_point(emu):
        proxy = emu.allocate(0x90)
        made_proxies.append(proxy)
        emu.word(emu.arg(0), proxy)
        return emu.arg(0)
    r.stub(new_point, 0x10, at=0x64F80, name="new_point_sound_instance_proxy")
    scene_ptr, scene, sound, position = r.allocate(4), r.allocate(0x100), r.allocate(0x200), r.allocate(16)
    r.word(scene_ptr, scene)
    r.word(sound, r.vtable({7: (lambda emu: 0, 0)}))

    def point(quiet):
        r.word(STATE, quiet)
        eip, _ = r.span(0x657C0, 0x65879, {UC_X86_REG_ECX: scene_ptr, UC_X86_REG_EAX: 0},
                        stack=(0xDEAD, sound, position, 0))
        return eip, r.read(made_proxies[-1] + QUIET, 2)
    marked, unmarked = point(quiet_of(0.49)), point(0)
    r.word(STATE, 0)
    check("0x657C0 (a step's or a rustle's sound for another player): its point proxy marked with the pending "
          "quiet; none pending, none marked",
          marked == (0x65879, quiet_of(0.49)) and unmarked == (0x65879, 0), f"{marked}, {unmarked}")

    # 0x657C0's hud proxy (its flag set: one's own step in first person), the same
    hud_scenes = []

    def new_hud(emu):
        hud_scenes.append(emu.emu.reg_read(UC_X86_REG_EAX))
        return new_point(emu)
    r.stub(new_hud, 0x10, at=0x65100, name="new_hud_sound_instance_proxy")

    def hud(quiet):
        r.word(STATE, quiet)
        eip, _ = r.span(0x657C0, 0x65808, {UC_X86_REG_ECX: scene_ptr, UC_X86_REG_EAX: 0},
                        stack=(0xDEAD, sound, position, 1))
        out = r.emu.reg_read(UC_X86_REG_EAX)
        return eip, r.read(out) == made_proxies[-1], r.read(made_proxies[-1] + QUIET, 2)
    marked, unmarked = hud(quiet_of(0.49)), hud(0)
    r.word(STATE, 0)
    check("0x657C0 with its hud flag (one's own step or rustle in first person): its hud proxy (0x65100 at "
          "0x65803, eax the scene) marked with the pending quiet; none pending, none marked; eax &the proxy",
          marked == (0x65808, True, quiet_of(0.49)) and unmarked == (0x65808, True, 0)
          and hud_scenes == [scene, scene], f"{marked}, {unmarked}")

    # play_sound_callback 0x297E20 to its point proxy: a fire state's effect, the weapon's user's shot quiet
    holding((4, 4))

    def emit_point(emu):
        proxy = emu.allocate(0x90)
        made_proxies.append(proxy)
        emu.word(emu.arg(0), proxy)
        return emu.arg(0)
    r.stub(emit_point, 8, at=0x65670, name="emit_point_sound")
    world, client, camera, holder_ = r.allocate(0x200), r.allocate(0x6000), r.allocate(0x10), r.allocate(0x10)
    r.word(world + 0x9C, client)
    r.word(client + 0x53AC, camera)
    r.word(camera + 4, 0)                                            # no player in first person here
    r.word(client + 0x5350, holder_)
    r.word(holder_, r.vtable({2: (lambda emu: 0x1234, 0)}))
    owner = r.allocate(0x10)
    r.word(weapon + 0x594, owner)
    effect = handler + 0x168
    sounds = r.allocate(0x10)
    r.word(sounds, sound)
    r.word(effect + 0x18, sounds)
    r.word(effect + 0x34, world)

    def callback(effect_at):
        r.word(effect_at + 0x18, sounds)
        r.word(effect_at + 0x34, world)
        r.emu.reg_write(UC_X86_REG_EBX, 0)
        r.call(0x297E20, (0, 0, 0, 1), {UC_X86_REG_ECX: effect_at}, until=0x297F7E)
        out = r.emu.reg_read(UC_X86_REG_EAX)
        return r.read(out) == made_proxies[-1], r.read(made_proxies[-1] + QUIET, 2)
    got = callback(effect)
    r.word(other + 0x168 + 0x30, weapon)
    reload = callback(other + 0x168)
    check("play_sound_callback (0x297E20) for another player's weapon: its point proxy (0x65670 at 0x297F79, the "
          "effect at [esp+2Ch] there) marked with the user's shot quiet (two active: silent); another state's "
          "sound not; eax as 0x65670 left it (&the proxy)",
          got == (True, quiet_of(S * S)) and reload == (True, 0),
          f"{got}, {reload}")

    # on_landing's step: everything 0x23FBE0 takes passed on, the quiet pending only during it
    landing = []

    def landing_step(emu):
        landing.append((emu.emu.reg_read(UC_X86_REG_ECX) & 0xFF, emu.emu.reg_read(UC_X86_REG_EDX),
                        emu.emu.reg_read(UC_X86_REG_XMM0) & 0xFFFFFFFF, [emu.arg(i) for i in range(4)], emu.read(STATE)))
        return 0
    r.stub(landing_step, 0x10, at=0x23FBE0, name="landing step")
    holding((4, 3))
    r.emu.reg_write(UC_X86_REG_XMM0, struct.unpack("<I", struct.pack("<f", 7.5))[0])
    _, cleanup = r.call(SYMBOLS["rattle_landing"], (11, 22, 33, 44),
                        {UC_X86_REG_ECX: 0x1, UC_X86_REG_EDX: 123456, UC_X86_REG_EDI: game.player})
    check("on_landing's step (0x1F3BB6): 0x23FBE0 gets cl, edx, xmm0 and its four arguments as they were, with "
          f"the player's steps' quiet (one active Rattle and one carried: {A * 100:g} %) pending; nothing pending after; "
          "ret 10h",
          landing == [(1, 123456, struct.unpack("<I", struct.pack("<f", 7.5))[0], [11, 22, 33, 44], quiet_of(A))]
          and pending() == 0 and cleanup == 0x10, str(landing))

    # 6. The sound thread: a propagator's amplitude and HDR loudness by its proxy's quiet.
    propagator, proxy = r.allocate(0x50), r.allocate(0x90)
    r.word(propagator + 8, proxy)

    def sound_store(site, until, field, value, quiet):
        r.emu.mem_write(proxy + QUIET, struct.pack("<H", quiet))
        r.emu.reg_write(UC_X86_REG_XMM0, struct.unpack("<I", struct.pack("<f", value))[0])
        top = (r.emu.reg_read(UC_X86_REG_FPSW) >> 11) & 7
        eip, moved = r.span(site, until, {UC_X86_REG_ESI: propagator})
        return eip, moved, r.readf(propagator + field), top == (r.emu.reg_read(UC_X86_REG_FPSW) >> 11) & 7

    amps = [sound_store(0x5CA37, 0x5CA3C, 0x4C, 0.8, quiet) for quiet in (0, quiet_of(0.7), quiet_of(0.25), 0xFFFF)]
    check("0x5CA37 (calculate_hdr_audio_frame, sound thread): the amplitude stored x the proxy's gain: 0.8 as it "
          "was, x0.7, x0.25, 0 silent; on to 0x5CA3C, the stack and the x87 stack as they were",
          all(a[0] == 0x5CA3C and a[1] == 0 and a[3] for a in amps)
          and all(abs(a[2] - w) < 2e-5 for a, w in zip(amps, (0.8, 0.56, 0.2, 0.0))) and amps[0][2] == f32(0.8)
          and amps[3][2] == 0.0, str([round(a[2], 6) for a in amps]))
    louds = [sound_store(0x5C8BA, 0x5C8BF, 0x40, -20.0, quiet) for quiet in (0, quiet_of(0.7), quiet_of(0.5), 0xFFFF)]
    want = [-20.0, -20.0 + 20 * math.log10(0.7), -20.0 + 20 * math.log10(0.5), -120.0]
    check("0x5C8BA: the HDR loudness stored + 20 log10(gain): -20 dB as it was, -23.1, -26.0, -120 silent; on to "
          "0x5C8BF, the stacks as they were",
          all(a[0] == 0x5C8BF and a[1] == 0 and a[3] for a in louds)
          and all(abs(a[2] - w) < 1e-3 for a, w in zip(louds, want)), str([round(a[2], 4) for a in louds]))

    # 7. Each slot of ours that no case above reaches through the game's own caller.
    print("  through the game's own call sites")
    shown = r.allocate(4)
    r.word(second + R_LEFT, 4321)
    r.word(shown, second)
    entered.clear()
    eip, moved = r.span(0x23A25B, 0x23A267, {UC_X86_REG_ECX: second})
    info_at = STACK + 0x8000 + 8                       # esp+8 at the site (Run.span: esp at STACK+8000h)
    check("driven: slot 18, fill_ui_info(info), through the hud's quick slot 0x23A25B (`mov edx,[ecx] / mov "
          "edx,[edx+48h] / lea eax,[esp+8] / push eax / call edx`): artefact_base's then ceil(4321 / 1000) = 5 "
          "seconds at +2, the stack as it was",
          eip == 0x23A267 and moved == 0 and r.read(info_at + 2, 2) == 5 and r.read(info_at + 4, 2) == 1
          and called_from("rt_ui_info", 0x23A267, 0x23A268), r.bytes(info_at, 8).hex())
    holder = r.allocate(0x200)                         # an anomaly core's +118h: its artefacts at +98h, count +9Ch

    def artefacts_of(*objs):
        array = r.allocate(4 * len(objs))
        for i, obj in enumerate(objs):
            r.word(array + 4 * i, obj)
        r.word(holder + 0x98, array)
        r.word(holder + 0x9C, len(objs))
    direct, _ = write(r, second)
    writer, buffer = r.allocate(0x20), r.allocate(0x10)
    r.word(writer + 0x14, buffer)
    r.word(buffer + 4, r.allocate(0x10))
    r.word(buffer + 8, 0x10)
    artefacts_of(second)
    eip, moved = r.span(0x31B074, 0x31B089, {UC_X86_REG_EBX: holder, UC_X86_REG_ESI: 0, UC_X86_REG_EDI: writer,
                                              UC_X86_REG_EBP: r.allocate(0x20)})
    through = r.bytes(r.read(buffer + 4), r.read(buffer + 0xC))
    check("driven: slot 26, serialize(writer, dumper), through generic_anomaly_core::serialize's loop 0x31B074 (a "
          "Rattle in an anomaly's list, active): the same bytes as written directly, the time left last",
          eip == 0x31B089 and moved == 0 and through == direct and through.endswith(struct.pack("<I", 4321)),
          f"{len(through)} / {len(direct)} bytes")
    fresh, _, _ = make(r, game)
    reader, source = r.allocate(12), r.allocate(len(direct) + 16)
    r.emu.mem_write(source, direct)
    r.word(reader, source)
    r.word(reader + 8, len(direct))
    r.word(reader + 4, source)
    artefacts_of(fresh)
    eip, moved = r.span(0x31B1A0, 0x31B1BB, {UC_X86_REG_EDI: holder, UC_X86_REG_ESI: 0, UC_X86_REG_EBX: reader},
                        [0] * 8)
    again, _ = write(r, fresh)
    check("driven: slot 27, deserialize(reader, a, b), through generic_anomaly_core::deserialize's loop 0x31B1A0: "
          "every byte read, the same state written again (state 4, 4321 ms left)",
          eip == 0x31B1BB and moved == 0 and r.read(reader + 4) - source == len(direct) and again == direct
          and r.read(fresh + STATE_AT) == 4 and r.read(fresh + R_LEFT) == 4321)

    # 7b. The Coil (type 13, docs/notes/coil.md): Rattle's object with a vtable of its own and the
    # Rattle's slots, which the game reaches through the same callers.
    print("  the Coil: type 13, the Rattle's slots in its own vtable")
    from types import SimpleNamespace
    coil_pointer = config_resource(r, CONFIG + 0xE000, coil_options())
    coil_game = SimpleNamespace(cook=game.cook, resource_ptr=coil_pointer, scene=game.scene, dict_item=game.dict_item,
                                inventory=game.inventory)
    coil_vt = ARENA.symbols["coil_vtable"] + 4
    size, cleanup = r.thiscall(0x25E770, game.cook, coil_pointer)
    coil, made, cleanup = make(r, coil_game)
    check("type 13: the cook's size the Rattle's object's (378h), and construct Rattle's object (its drawable's "
          "vtable 0xA061B8) under the Coil's vtable (not the Rattle's), its config's duration (10000 ms), reach "
          "(10 m), Interference reach (10 m) and share (0.1), and cooldown (60000 ms); ret 4 and 10h",
          size == R_SIZE and made == coil and cleanup == 0x10 and r.read(coil) == coil_vt
          and coil_vt != SYMBOLS["rt_vtable"] + 4 and r.read(coil + 0x340) == 0xA061B8
          and r.read(coil + R_DURATION) == 10000 and r.readf(coil + R_REACH) == 10.0
          and r.readf(coil + R_PASSIVE_REACH) == 10.0 and r.readf(coil + R_INTERFERENCE) == f32(0.1)
          and r.read(coil + 0x274) == 60000 and r.read(coil + R_LEFT) == 0,
          f"size {size:#x}, vtable {r.read(coil):#x}, duration {r.read(coil + R_DURATION)}, "
          f"reach {r.readf(coil + R_REACH)}")
    # Its resources: the stock query (the model, the particle and the sound) binds the cook's callback
    # on_derived_resources_loaded 0x25E960, whose switch on data/type jumps through a table of the types
    # 3 to 8 without a bound (revision 98 crashed at every match load there: the hidden pool's Coils).
    asked, finished = [], []

    def query(run):
        asked.append((run.emu.reg_read(UC_X86_REG_ECX), run.bytes(run.arg(0), 0x20)))
        return 0
    r.stub(query, 0, at=0xE5B60, name="query")
    r.stub(lambda run: finished.append(tuple(run.emu.reg_read(reg) for reg in (
        UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_EDI))), 0, at=0x2EE8D0)
    _, cleanup = r.thiscall(0x25E800, game.cook, r.allocate(0x40), coil, coil_pointer)
    count, function = asked[-1] if asked else (0, bytes(0x20))
    words = struct.unpack("<8I", function)
    loaded_result, query_done = r.allocate(3 * 0x2E0 + 0x200), r.allocate(0x40)
    r.word(loaded_result + 0x20, query_done)
    resources = [r.allocate(0x480) for _ in range(3)]
    for i, resource in enumerate(resources):
        r.word(resource + 0xD0, 1)
        r.word(loaded_result + 0x12C + 0x2E0 * i, resource)
    copy = r.allocate(0x20)
    r.emu.mem_write(copy, function)
    invoker = r.read((words[0] & ~1) + 4)
    _, invoked_cleanup = r.call(invoker, (copy + 8, loaded_result))
    check("type 13's resources: the stock query's three requests and its callback on_derived_resources_loaded "
          "0x25E960 bound to {the cook, the Coil, its config}; driven through the game's invoker 0x2FAA90, the Coil "
          "loaded as the Rattle (on_rattle_resources_loaded 0x2605F0: the model, particle and sound at "
          "+354h..+35Ch), then the cook's finish (the cook, &config, the Coil, the query); ret 0Ch",
          cleanup == 0xC and count == 3 and words[2:7] == (0x25E960, 0, game.cook, coil, r.read(coil_pointer))
          and invoker == 0x2FAA90 and invoked_cleanup == 0
          and [r.read(coil + 0x354 + 4 * i) for i in range(3)] == resources
          and finished == [(game.cook, copy + 8 + 0x10, coil, query_done)],
          f"requests {count}, functor {[hex(w) for w in words]}, finished {finished}")
    stock_pointer = config_resource(stock, CONFIG + 0xE000, coil_options())
    try:
        stock.call(0x25E960, (stock.allocate(3 * 0x2E0 + 0x200), stock.allocate(R_SIZE), stock_pointer),
                   {UC_X86_REG_ECX: stock_game.cook})
        stock_fault = "returned"
    except RuntimeError as error:
        stock_fault = str(error)
    check("the original's callback for type 13: a jump to 0xF38B5550, the bytes of the code after its table "
          "(push eax / push ebp / mov esi,ebx at 0x25EA1C) read as the eleventh entry: revision 98's crash",
          "eip 0xf38b5550 " in stock_fault, stock_fault[:160])
    for at in [game.inventory + 0x10C + 4 * s for s in range(13, 19)]:
        r.word(at, 0)
    coil, _, _ = make(r, coil_game, 13)
    entered.clear()
    _, cleanup = r.thiscall(vt(r, coil, 11), coil, 1, 600000)
    check("driven: the Coil's slot 32, enable_active(time), through artefact_base::action 0x313300: active (state "
          "4, +2A0h the time) for its duration (10000 ms, a fresh copy's whole power), a use spent; ret 8",
          cleanup == 8 and len(called_from("rt_enable_active", *rust)) == 1
          and r.read(coil + STATE_AT) == 4 and r.read(coil + ACTIVATED) == 600000 and r.read(coil + R_LEFT) == 10000
          and r.read(coil + 0x286, 2) == 1, f"state {r.read(coil + STATE_AT)}, left {r.read(coil + R_LEFT)}")
    r.word(coil + R_LEFT, 4321)
    r.word(shown, coil)
    entered.clear()
    eip, moved = r.span(0x23A25B, 0x23A267, {UC_X86_REG_ECX: coil})
    check("driven: the Coil's slot 18, fill_ui_info(info), through the hud's quick slot 0x23A25B: ceil(4321 / 1000) "
          "= 5 seconds at +2",
          eip == 0x23A267 and moved == 0 and r.read(info_at + 2, 2) == 5 and called_from("rt_ui_info", 0x23A267, 0x23A268),
          r.bytes(info_at, 8).hex())
    direct, _ = write(r, coil)
    writer, buffer = r.allocate(0x20), r.allocate(0x10)
    r.word(writer + 0x14, buffer)
    r.word(buffer + 4, r.allocate(0x10))
    r.word(buffer + 8, 0x10)
    artefacts_of(coil)
    eip, moved = r.span(0x31B074, 0x31B089, {UC_X86_REG_EBX: holder, UC_X86_REG_ESI: 0, UC_X86_REG_EDI: writer,
                                              UC_X86_REG_EBP: r.allocate(0x20)})
    through = r.bytes(r.read(buffer + 4), r.read(buffer + 0xC))
    check("driven: the Coil's slot 26, serialize(writer, dumper), through generic_anomaly_core::serialize's loop "
          "0x31B074: the bytes written directly, its time left last (the Rattle's record)",
          eip == 0x31B089 and moved == 0 and through == direct and through.endswith(struct.pack("<I", 4321)))
    fresh, _, _ = make(r, coil_game)
    reader, source = r.allocate(12), r.allocate(len(direct) + 16)
    r.emu.mem_write(source, direct)
    r.word(reader, source)
    r.word(reader + 8, len(direct))
    r.word(reader + 4, source)
    artefacts_of(fresh)
    eip, moved = r.span(0x31B1A0, 0x31B1BB, {UC_X86_REG_EDI: holder, UC_X86_REG_ESI: 0, UC_X86_REG_EBX: reader},
                        [0] * 8)
    check("driven: the Coil's slot 27, deserialize(reader, a, b), through generic_anomaly_core::deserialize's loop "
          "0x31B1A0: every byte read, state 4 and 4321 ms left, still a Coil",
          eip == 0x31B1BB and moved == 0 and r.read(reader + 4) - source == len(direct)
          and r.read(fresh + STATE_AT) == 4 and r.read(fresh + R_LEFT) == 4321 and r.read(fresh) == coil_vt)
    time, ticks = 600000, 0
    entered.clear()
    while r.read(coil + STATE_AT) == 4 and ticks < 1000:
        time += 50
        r.thiscall(vt(r, coil, 29), coil, 50, time)
        ticks += 1
    check("driven: the Coil's slot 30, tick_impl(dt, time), through artefact_base::tick 0x313200: 87 ticks of 50 ms "
          "take its 4321 ms", len(called_from("rt_tick_impl", *rust)) == 87 and ticks == 87)
    check("driven: the Coil's slot 35, active_effect_ended, through artefact_base::tick 0x313200: true at the 87th, "
          "its cooldown (60000 ms) started then",
          len(called_from("rt_active_effect_ended", *rust)) == 87 and r.read(coil + COOLDOWN) == 60000
          and r.read(coil + STATE_AT) == 3)
    check("driven: the Coil's slot 34, disable_active, through artefact_base::decrement_amount 0x313530: once, at the "
          "active's end (amount -1: never used up)",
          len(called_from("rt_disable_active", *rust)) == 1 and r.read(coil + 0x27C, 2) == 0xFFFF)
    coil_pack = os.path.join(args.pack, "..", "coil-2", "files", "gameplay", "items", "artefacts", "artefact_coil.options")
    if os.path.isfile(coil_pack):
        check("the coil pack's artefact_coil.options is the config these cases ran on, value for value",
              bcw.loads(open(coil_pack, "rb").read()) == bcw.loads(bcw.dump(coil_options())))
    else:
        print(f"  --  the coil pack's config not read (no {coil_pack})")

    # 8. The content pack's own config.
    pack_config = os.path.join(args.pack, "files", "gameplay", "items", "artefacts", "artefact_rattle.options")
    if os.path.isfile(pack_config):
        data = open(pack_config, "rb").read()
        check("the pack's artefact_rattle.options is the config these cases ran on, value for value",
              bcw.loads(data) == bcw.loads(options))
    else:
        print(f"  --  the pack's config not read (no {pack_config})")

    # 9. The active's glow: played on the holder at the press, ended by the artefact's calculator
    # when the active ends.
    glowing, _, _ = make(r, game, 15)
    emitted, played = [], []

    def emit(r):                                       # the resource's emitter: a new effect, one reference
        effect = r.allocate(0x60)
        r.word(effect + 0x1C, 1)
        r.word(r.arg(0), effect)
        emitted.append(effect)

    def add(r):                                        # game_effect_player::add: it keeps a reference
        effect = r.read(r.arg(0))
        r.word(effect + 0x1C, r.read(effect + 0x1C) + 1)
        played.append((r.emu.reg_read(UC_X86_REG_EDI) - 0x358, effect, r.arg(1), r.arg(2), r.arg(3), r.arg(4)))
    resource, emitter = r.allocate(0x120), r.allocate(4)
    r.word(emitter, r.vtable({8: (emit, 0xC), 10: (lambda r: None, 4)}))
    r.word(resource + 0x108, emitter)
    r.float(resource + 0x114, 1.0)
    r.word(glowing + 0x290, resource)                  # the effect its config's data/effect names, loaded
    r.stub(add, 0x14, at=0x2DE090)
    pressed = 500000
    r.thiscall(vt(r, glowing, 11), glowing, 1, pressed)
    calculator = glowing + 0x268

    def glow_ended():
        out = r.allocate(12)
        r.thiscall(r.read(r.read(calculator)), calculator, out, 0, 0, 0)
        return r.read(out + 8, 1)
    check("the press plays the Rattle's own effect (+290h, emitted once by 0x329050) on its holder's effect "
          "player at the press's time, with the artefact's calculator (+268h, 0x313640): started with the active",
          r.read(glowing + STATE_AT) == 4 and len(emitted) == 1 and r.read(emitted[0] + 0x10) == resource
          and played == [(game.player, emitted[0], pressed, 0, 2, calculator)] and r.read(calculator) == 0xA15A68
          and glow_ended() == 0, f"{len(emitted)} emitted, played {played}")
    check("and spends a use of the copy, as every combat artefact's activation does (patch 109 at 0x31331C, +286h): "
          "1 after its first press, the two pressed once before 1 each",
          [r.read(x + 0x286, 2) for x in (glowing, first, second)] == [1, 1, 1],
          str([r.read(x + 0x286, 2) for x in (glowing, first, second)]))
    ticks, ended_early = 0, 0
    while r.read(glowing + STATE_AT) == 4 and ticks < 1000:
        ended_early |= glow_ended()
        ticks += 1
        r.thiscall(vt(r, glowing, 29), glowing, 50, pressed + 50 * ticks)
    check("the calculator goes on through the active's 200 ticks (10000 ms) and ends the effect when the active "
          "ends (state 3): stopped with it, played once",
          ticks == 200 and not ended_early and glow_ended() == 1 and len(played) == 1,
          f"{ticks} ticks, ended early {ended_early}, ended {glow_ended()}")
    pack_effects = os.path.join(args.pack, "files", "gameplay", "effects")
    if os.path.isdir(pack_effects):
        def composite(name):
            """A glow of the pack as every kind's is made: the views the game's particle effect cook reads
            for the children of a composite (110) of two particle effects (114) playing `name` and its twin."""
            data = open(os.path.join(pack_effects, f"effect_{name}.options"), "rb").read()
            effect = bcw.loads(data)["effect"]
            system = "fx/artifacts/human_" + name[len("artefact_"):]
            if effect.get("type") != 110 or [(kid["type"], kid["particle_system"]) for kid in effect["effects"]] != [
                    (114, system), (114, system + "_fp")]:
                return None
            at = CONFIG + 0xC000
            r.emu.mem_write(at, loaded(data, at))
            kids = r.read(child(r, at, "effect", "effects"))
            views = []
            for k in range(2):
                r.span(0x25A86F, 0x25A8A2, {UC_X86_REG_EBX: kids + 24 * k})
                views.append(r.read(r.emu.reg_read(UC_X86_REG_ESP) + 0x1C))
            return views
        check("the pack's effect_artefact_rattle is the glow the other kinds have: a composite of the particle "
              "effect everyone else sees (the cook 0x25A86F reads view 1, the third-person presenters') and its "
              "first-person twin human_rattle_fp (view 0, the carrier's own presenter's)",
              composite("artefact_rattle") == [1, 0], str(composite("artefact_rattle")))
        tiers = sorted(int(name[len("effect_artefact_rattle_wear_"):-len(".options")])
                       for name in os.listdir(pack_effects) if name.startswith("effect_artefact_rattle_wear_"))
        check("and a worn copy's 23 tiers effect_artefact_rattle_wear_<1..21, 24, 28>, each made the same way",
              tiers == [*range(1, 22), 24, 28]
              and all(composite(f"artefact_rattle_wear_{tier}") == [1, 0] for tier in tiers), str(tiers))
        check_mist(check, args.pack, tiers)
    else:
        print(f"  --  the pack's glow not read (no {pack_effects})")

    # 10. The real path: what a listener hears, from the game's own event to the voice.
    print("  from the carrier's event to the voice a listener hears")
    real_path(check, built, original, options, make)

    failed = results.count(False)
    if failed:
        sys.exit(f"{failed} case(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
