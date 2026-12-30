"""Native code that is gone: Rust does its work (docs/PLAN-RUST-ENGINE.md), nothing of the game reaches it any more, and
the build writes int3 over it (patch_026g.py). gone_026g.tsv lists it.

    python gone_026g.py <original survarium.exe>            what is gone and not listed, or listed and not gone
    python gone_026g.py <original survarium.exe> --write    writes the list anew: after a hook got `replaces = true`

What is gone is found from the original's code alone. A function in REGIONS lives when code that lives calls it, jumps to
it or names it, or when a table it is in is named by code that lives; code outside of the regions lives, what our own code
calls or names does (engine_026g.tsv, fields_026g.tsv), and what stands under a hook with `replaces = true` does not. Two
things a program cannot see are said here: whose methods nobody calls by their table any more (NOT_CALLED), and which few of
those somebody does (CALLED). Addresses are taken from the exe's own relocations, calls from the instructions, so nothing is
guessed from bytes that look alike.

Needs ndisasm (the dev shell)."""
import argparse
import bisect
import csv
import re
import struct
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

import engine_026g as engine
import hooks_026g as hooks

HERE = Path(__file__).resolve().parent
TABLE = HERE / "gone_026g.tsv"
FIELDS = ("from", "to", "functions", "what")
IMAGE_BASE = 0x10000

#: where this looks: the game's physics layer and Bullet 2.79, the match (game_core), what a gun does in a game with sounds
#: (weapon_sound_events_handler_state), and the destructors of Bullet's own
#: static objects, which Bullet's functions register at their first call
REGIONS = ((0x70000, 0xDDD60), (0x2507D0, 0x254A70), (0x2C4000, 0x347000), (0x38DCF0, 0x3B8000), (0x868610, 0x86861B), (0x868E10, 0x868E1B),
           (0x868E20, 0x868E2A))

#: the method tables of what Bullet made: the game's code still names some as it makes a ball or a body, and calls none of
#: their methods but the CALLED ones and those a hook replaces
NOT_CALLED = {
    0x9E2FCC: "btSphereShape", 0x9E4AFC: "btBoxShape", 0x9E4B9C: "btCylinderShape", 0x9E48A4: "btCapsuleShape",
    0x9E4A84: "btBvhTriangleMeshShape", 0x9E401C: "btConvexInternalShape", 0x9E40B8: "btRigidBody",
    0x9E4108: "btCollisionObject", 0x9E4124: "btCollisionObject's static one",
    # what a gun does without sounds: only ever a part of the same with them
    0xA14BEC: "show", 0xA14CC8: "hide", 0xA14D14: "reload", 0xA14D60: "chamber a round", 0xA14DAC: "fire",
    0xA14F58: "load one round", 0xA14FEC: "end loading", 0xA15088: "reload two barrels", 0xA15160: "fire two barrels",
    0xA151FC: "reload a pistol", 0xA152A0: "fire a pistol", 0xA15324: "a part of a throw", 0xA153E0: "strike",
    0xA1542C: "a part of loading", 0xA170E8: "anything",
    # a grenade and its set without looks: the only cooks of theirs that the game registers make its own classes (0x1F6DB4)
    0xA13FB8: "grenade_core", 0xA14824: "grenade_set_core", 0xA11644: "grenade_core_cook",
    # a trap and its set without looks: as well
    0xA141A4: "booby_trap_core", 0xA141EC: "booby_trap_core's collision_geometry_subscriber",
    0xA14244: "booby_trap_core's usable_object", 0xA14298: "booby_trap_core's serializable",
    0xA142A8: "booby_trap_core's hit_inflictor", 0xA142C8: "booby_trap_core_cook", 0xA14414: "booby_trap_set_core",
    # a battery and a team's container of them without looks: as well (the core's cook is only the start of its own, 0x1ED3F3)
    0xA13DBC: "victory_item_core", 0xA16D2C: "victory_items_container_core", 0xA134DC: "victory_item_core_cook",
    # a player without looks: every one the game makes is the client's, whose constructor (0x1F1AA8) puts its own table there
    0xA10AAC: "base_player",
}
#: and the tables of what a gun does, of which Rust does all but the clips and how one is destroyed (gun_states.rs)
SOUNDING = range(0xA04CF4, 0xA05439, 0x7C)
PARTLY_CALLED = {
    **{table: (4, 8, 0xC, 0x10, 0x14, 0x18, 0x24) for table in SOUNDING},
    **{table: (4, 8, 0xC, 0x10, 0x14, 0x18) for table in (0xA0D300, 0xA14B9C, 0xA15038, 0xA151AC, 0xA1C0B8, 0xA1C1B0)},
    # how a player stands and moves, and the parts of a jump: all but their clips and how one is destroyed (posture.rs)
    **{table: (4, 8, 0xC, 0x10, 0x14, 0x18) for table in (0xA1A03C, 0xA1A068, 0xA1A094, 0xA1A16C, 0xA1A1BC, 0xA1A1E8,
                                                          0xA1A2A0)},
    **{table: (4, 8, 0xC, 0x10, 0x14, 0x18) for table in (0xA1A198, 0xA1CE78, 0xA1CEE4, 0xA1CF8C, 0xA1D094, 0xA1D12C)},
    # what a sensor's own and a player tell a zone, a base's zone and a trap (sensors.rs, zones.rs, trap.rs)
    **{table: (0x2C, 0x30, 0x38, 0x3C, 0x40, 0x44) for table in (0xA0B8A4, 0xA165CC, 0xA0B93C, 0xA1668C, 0xA1478C)},
    0xA0B8F8: (0,), 0xA16620: (0,), 0xA045AC: (0x2C, 0x30, 0x3C), **{table: (0x34, 0x38) for table in (0x9FB3DC, 0xA10B24)},
    # an anomaly and its containers (anomalies.rs), and who counts the players where one comes back (respawn.rs)
    0xA169CC: (0x28, 0x2C, 0x30, 0x3C), 0xA16A18: (0,), 0xA0B31C: (0, 4), 0xA16C64: (0, 4), 0xA12D24: (0x2C, 0x30),
    # what a carrier does with a battery: all but the clips and how one is destroyed; and what only the battery itself asked of
    # it, its body into the world and out of it, and into its container (battery.rs)
    **{table: (4, 8, 0xC, 0x10, 0x14, 0x18, 0x20, 0x28, 0x2C) for table in (0xA1BF84, 0xA1BFE8)},
    0xA1BFB8: (4, 8, 0xC, 0x10, 0x14, 0x18, 0x20, 0x28), 0xA042AC: (0xAC, 0xB0, 0xB8),
    # what a hit and a gun tell a player of themselves (player_events.rs)
    0x9FB35C: (0x40,), 0x9FB3CC: (4,), 0xA10B18: (4,),
    # a target of a scene, which ends with it: it is only asked what it plays (animation_scene.rs)
    0xA24FFC: (0,),
}
CALLED = {
    0x74280: "btSphereShape::getMargin", 0x74190: "btConvexInternalShape::getMargin",
    0x72E90: "btCollisionObject::setCollisionShape, of a sensor that is made (0x357B0B)",
}
#: what engine_026g.tsv names for its convention alone: ours are called as it was, and nothing calls it
CONVENTIONS = {
    0x30DB60: "engine_state_hears", 0x2FC000: "engine_moves_hear", 0x3384E0: "engine_posture_hears",
    0x341780: "engine_jump_hears", 0x3041B0: "engine_grenade_contact",
    0x344830: "engine_battery_state_hears",
}

#: the tables of what our own code makes and gives to the game, which calls their methods: the targets of a scene, and the
#: dumper that finds which leg a player stands on (posture.rs), whose only maker in the game is gone
HANDED = {"scene_target", "leg_dumper_methods"}

#: parts of a tick that has them in Rust, where the game's own gets to them no more: a check still calls each for itself
PROVED_ALONE = {
    0x3A19F0: "animation playback on a tree without a player", 0x3A1BF0: "forget an object in a tree",
    # the playback's check makes each of its trees with these two; the game makes them in the change of target, which is Rust
    0x39EC60: "a tree is made of its nodes", 0x3A1BA0: "a tree's events are put in order",
    0x7F5C0: "where a controller stands", 0x2DC010: "how far a second's steps go", 0x2DBCD0: "what the last hits do",
    0x2FB980: "a tick of how a player stands and moves", 0x2E5040: "a tick of a body", 0x329790: "a tick of a player's stamina",
    0x329B20: "what a player's burden costs them",
    0x2FC680: "an item goes out of its slot", 0x2FC6E0: "what a player carries weighs", 0x2FC810: "a carried battery is let go",
    0x2FC850: "an artefact is put on", 0x2FE8B0: "the first pocket of grenades",
    0x2FCAA0: "the key of a slot", 0x2FCB70: "what a kit has goes to its player", 0x2FD2D0: "and what is left goes back",
    0x2FCA50: "what a dead player carries", 0x2E18E0: "the rounds in a gun go back",
    0x7F310: "a controller of a new life", 0x3295A0: "the stamina of a new life", 0x2E5290: "the body of a new life",
    0x7F7F0: "a controller is saved", 0x7FB10: "and loaded", 0x7F6D0: "and put somewhere",
    0x7F4A0: "it comes into the physics world", 0x7F520: "and out of it",
    0x2E53B0: "a body is saved", 0x2E5340: "whom it tells is forgotten", 0x2E5480: "and it is loaded",
    0x329310: "a player's stamina is saved", 0x329400: "and loaded",
    0x2D7800: "a shot", 0x2DA170: "a death",
    0x2FE360: "what a player carries is saved", 0x2FE550: "and loaded",
    0x3134C0: "an artefact starts to grow",
    0x321B90: "a match's bullets are saved", 0x321C50: "and loaded",
}

#: what puts a machine together whose tick is Rust: the ways between its states that it names are asked by the game's tick
#: alone
MAKERS = ((0x2FAB70, 0x2FB8A0),        # how a player stands and moves
          (0x336E60, 0x337040))        # the parts of a jump


class Image:
    def __init__(self, exe):
        pe = struct.unpack_from("<I", exe, 0x3C)[0]
        count, optional = struct.unpack_from("<H", exe, pe + 6)[0], struct.unpack_from("<H", exe, pe + 20)[0]
        self.exe, self.sections = exe, {}
        for at in range(pe + 24 + optional, pe + 24 + optional + 40 * count, 40):
            name, size, rva, raw_size, raw = struct.unpack_from("<8sIIII", exe, at)
            self.sections[name.rstrip(b"\0").decode("latin1")] = (rva + IMAGE_BASE, raw, min(size, raw_size) or raw_size)
        self.text, self.text_raw, self.text_size = self.sections[".text"]
        self.relocated = self._relocated(*struct.unpack_from("<II", exe, pe + 24 + 96 + 5 * 8))

    def offset(self, va):
        return next((raw + va - at for at, raw, size in self.sections.values() if at <= va < at + size), None)

    def read(self, va, size):
        at = self.offset(va)
        return None if at is None else self.exe[at:at + size]

    def word(self, va):
        found = self.read(va, 4)
        return struct.unpack("<I", found)[0] if found and len(found) == 4 else None

    def in_text(self, va):
        return self.text <= va < self.text + self.text_size

    def _relocated(self, rva, size):
        at, end, out = self.offset(rva + IMAGE_BASE), None, []
        end = at + size
        while at < end:
            page, length = struct.unpack_from("<II", self.exe, at)
            if not length:
                break
            out += [page + IMAGE_BASE + (entry & 0xFFF)
                    for entry, in struct.iter_unpack("<H", self.exe[at + 8:at + length]) if entry >> 12 == 3]
            at += length
        return out


class Reach:
    """Which functions of REGIONS the game can still get to."""

    def __init__(self, exe):
        self.image = Image(exe)
        self.names = known_names()
        self.replaced = replaced(exe)
        text = exe[self.image.text_raw:self.image.text_raw + self.image.text_size]
        self.code = text
        words = [(at, self.image.word(at)) for at in self.image.relocated]
        named = [(at, value) for at, value in words if value is not None and in_regions(value)]
        far = []
        for found in re.finditer(rb"[\xe8\xe9]", text):
            if found.end() + 4 <= len(text) and not in_regions(at := self.image.text + found.start()):
                target = at + 5 + struct.unpack_from("<i", text, found.end())[0]
                if in_regions(target):
                    far.append((at, target))
        #: the regions' instructions: where each begins, and what it is
        self.instructions = [found for low, high in REGIONS for found in self._decoded(low, high)]
        near = [(at, int(to[1], 16)) for at, what in self.instructions
                if (to := re.fullmatch(r"(?:call|j\w+|loop\w*)(?: (?:near|short|dword))* 0x([0-9a-f]+)", what))]
        near = [(at, target) for at, target in near if in_regions(target)]
        asked = {t for _, t in near + far} | {v for _, v in named} | {n for n in self.names if in_regions(n)}
        inside = {va for low, high in self.replaced if high for va in range(low // 16 * 16 + 16, high, 16)}
        self.functions = sorted({low for low, _ in REGIONS} | {
            va for (_, before), (va, what) in zip(self.instructions, self.instructions[1:])
            if va % 16 == 0 and what != "int3" and va not in inside
            and (before == "int3" or va in asked and re.match(r"ret|jmp", before))})
        starts = set(self.functions)
        branches = near + [(at, target) for at, target in far if target in starts and self._real(at)]
        self.references = defaultdict(list)
        for at, target in named + branches:
            self.references[self.owner(target)].append(at)
        #: the addresses outside of the code that code names, and where: the tables' starts
        self.mentions = defaultdict(list)
        for at, value in words:
            if value is not None and self.image.in_text(at) and not self.image.in_text(value):
                self.mentions[value].append(at)
        self.relocated = set(self.image.relocated)
        #: the tables our own code hands on: of functors, and of the targets of a scene
        self.handed = {va for name, va in constants() if name.endswith("functor") or name in HANDED}
        self.live = self._reach()

    def _decoded(self, start, end):
        """[(where, what)] of the instructions from `start` to `end`. The padding between two functions sets a decoder right
        that a table in the code led astray."""
        with tempfile.NamedTemporaryFile() as code:
            code.write(self.image.read(start, end - start))
            code.flush()
            told = subprocess.run(["ndisasm", "-b32", "-o", hex(start), code.name], capture_output=True, text=True,
                                  check=True).stdout
        return [(int(line[:8], 16), line[28:]) for line in told.splitlines() if re.match(r"[0-9A-F]{8}  ", line)]

    def _real(self, at):
        """Whether an instruction begins at `at`, and not only bytes that look like one."""
        start = at & ~15
        while not (self.code[start - self.image.text - 1] == 0xCC != self.code[start - self.image.text]) \
                and at - start < 0x3000:
            start -= 16
        return any(where == at for where, _ in self._decoded(start, at + 16))

    def owner(self, va):
        return self.functions[bisect.bisect_right(self.functions, va) - 1]

    def end(self, function):
        """Where it ends, its padding with it."""
        high = next(high for low, high in REGIONS if low <= function < high)
        following = bisect.bisect_right(self.functions, function)
        return min(high, self.functions[following]) if following < len(self.functions) else high

    def runs(self, va):
        """Whether the code at `va` may run."""
        if any(low <= va < (high or self.end(low)) for low, high in self.replaced):
            return False
        return not in_regions(va) or self.owner(va) in self.live

    def _table(self, slot):
        while slot not in self.mentions and slot - 4 in self.relocated:
            slot -= 4
        return slot

    def _is_reached(self, function):
        for at in self.references[function]:
            if self.image.in_text(at):
                if at in self.relocated and any(low <= at < high for low, high in MAKERS):
                    continue
                if not (in_regions(at) and self.owner(at) == function) and self.runs(at):
                    return True
                continue
            table = self._table(at)
            if table in NOT_CALLED or at - table in PARTLY_CALLED.get(table, ()):
                continue
            # a table nobody names may be reached by a way this cannot see
            if table in self.handed or table not in self.mentions or any(map(self.runs, self.mentions[table])):
                return True
        return False

    def _reach(self):
        # where a hook in the middle of a function goes on
        exits = {high for _, high in self.replaced if high and in_regions(high)}
        self.live, grew = {self.owner(va) for va in {*CALLED, *ours(), *exits}}, True
        while grew:
            found = {f for f in self.functions if f not in self.live and self._is_reached(f)}
            self.live |= found
            grew = bool(found)
        return self.live

    def idle(self):
        """The replaced functions nobody gets to: their hooks can go too."""
        asked = {*CALLED, *PROVED_ALONE, *ours()}
        return [low for low, _ in self.replaced
                if in_regions(low) and self.owner(low) == low and low not in asked and not self._is_reached(low)]

    def gone(self):
        """[(from, to, how many functions, their known names)]: the runs of code nobody gets to."""
        pieces = [(f, self.end(f), f) for f in self.functions if f not in self.live]
        # of a function that lives, what a hook in the middle of it replaces; and whole ones elsewhere
        pieces += [(low, high or self.end(low), None) for low, high in self.replaced
                   if not in_regions(low) or self.owner(low) in self.live]
        out = []
        for low, high, function in sorted(pieces):
            names = [self.names[function]] if function in self.names else []
            if out and out[-1][1] >= low:
                out[-1] = (out[-1][0], max(out[-1][1], high), out[-1][2] + (function is not None), out[-1][3] + names)
            else:
                out.append((low, high, int(function is not None), names))
        return out


def in_regions(va):
    return any(low <= va < high for low, high in REGIONS)


def ours():
    """The game's functions our own code calls or hands on by their address."""
    named = {function["va"] for function in engine.every_function()} | {va for _, va in constants()}
    return {va for va in named if va and in_regions(va) and va not in CONVENTIONS}


def constants():
    """[(name, address)] of what fields_026g.tsv names."""
    with open(HERE / "fields_026g.tsv", newline="") as f:
        rows = csv.DictReader((line for line in f if not line.startswith("#")), delimiter="\t", quoting=csv.QUOTE_NONE)
        return [(row["field"], int(row["offset"], 16)) for row in rows if row["kind"].endswith("::image")]


def known_names():
    names = {}
    for name in ("inferred.tsv", "functions.tsv"):
        with open(HERE.parent.parent / "tools" / "re-kit" / "v026g" / name, newline="") as f:
            names.update((int(row["va"], 16), row["name"].removesuffix(" [descriptive]"))
                         for row in csv.DictReader(f, delimiter="\t", quoting=csv.QUOTE_NONE))
    return names


def replaced(exe):
    """[(from, to)] of what stands under a hook with `replaces = true`; `to` None: a whole function."""
    return hooks.replaced_spans(hooks.original_reader(exe))


def listed():
    """[(from, to)] of gone_026g.tsv."""
    with open(TABLE, newline="") as f:
        return [(int(row["from"], 16), int(row["to"], 16))
                for row in csv.DictReader(f, delimiter="\t", quoting=csv.QUOTE_NONE)]


def rows(gone):
    for low, high, count, names in gone:
        what = "; ".join(names[:3]) + (f"; {len(names) - 3} more named" if len(names) > 3 else "")
        yield f"{low:#x}", f"{high:#x}", str(count), what or "-"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    reach = Reach(args.original.read_bytes())
    gone = reach.gone()
    if args.write:
        with open(TABLE, "w", newline="") as f:
            f.writelines("\t".join(row) + "\n" for row in (FIELDS, *rows(gone)))
    now, before = {(low, high) for low, high, *_ in gone}, set(listed())
    for low, high in sorted(now ^ before):
        print(f"  {low:#x} to {high:#x}: {'gone and not listed' if (low, high) in now else 'listed and not gone'}")
    idle = reach.idle()
    for va in idle:
        print(f"  {va:#x}: nothing gets to this hook any more ({reach.names.get(va, 'no name')})")
    size = sum(high - low for low, high in now)
    print(f"{size} bytes of the game's {reach.image.text_size} bytes of code are gone ({size / reach.image.text_size:.1%})")
    sys.exit(now != before or bool(idle))


if __name__ == "__main__":
    main()
