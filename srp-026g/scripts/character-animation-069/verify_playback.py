#!/usr/bin/env python3
"""Compare a mounted locomotion pack with retail using the two executable samplers.

Arguments: retail.exe, patched 0.26g exe, vostok-port, extracted retail tree,
extracted mounted game tree. Paths in each tree start at gameplay/ or animations/.
Both trees include animations/skeletons/scavengers_01.skeleton.
Requires Python with NumPy and Unicorn. The game need not be running.
"""

import argparse
from collections import Counter
from functools import cache
from hashlib import sha256
import math
from pathlib import Path
import struct
import subprocess
import sys

import numpy as np

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_MODE_64
from unicorn import x86_const as reg

import make_pack as pack

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "battery-hit"))
import clips  # noqa: E402

DATA, STACK, STOP = 0x40000000, 0x41000000, 0x42000000
TRACK, HEADER, CURVES, OUT, CURRENT = (DATA + n for n in (0x60000, 0x70000, 0x70100, 0x90000, 0x90100))
RETAIL_SHA = "1e1ae04dc981fc4f5734c56559fb0f2e0e74c787bcc53ebbfdc233f440d65448"


class Image:
    """Run the supplied PE at its preferred address with bounded scratch and stack."""

    def __init__(self, path, wide):
        raw = path.read_bytes()
        self.wide = wide
        self.hash = sha256(raw).hexdigest()
        (pe,) = struct.unpack_from("<I", raw, 0x3C)
        opt = pe + 24
        assert raw[pe : pe + 4] == b"PE\0\0"
        assert struct.unpack_from("<H", raw, opt)[0] == (0x20B if wide else 0x10B)
        base = (
            struct.unpack_from("<Q", raw, opt + 24)[0] if wide else struct.unpack_from("<I", raw, opt + 28)[0]
        )
        self.vm = Uc(UC_ARCH_X86, UC_MODE_64 if wide else UC_MODE_32)
        (n,) = struct.unpack_from("<H", raw, pe + 6)
        (size,) = struct.unpack_from("<H", raw, pe + 20)
        for i in range(n):
            virtual, rva, length, offset = struct.unpack_from("<4I", raw, opt + size + i * 40 + 8)
            self.vm.mem_map(base + rva, (max(virtual, length) + 4095) & ~4095)
            if length:
                self.vm.mem_write(base + rva, raw[offset : offset + length])
        for address in (DATA, STACK, STOP):
            self.vm.mem_map(address, 0x100000)
        self.vm.reg_write(reg.UC_X86_REG_MXCSR, 0x1F80)
        self.sp = STACK + (0x80008 if wide else 0x80000)
        self.sp_reg = reg.UC_X86_REG_RSP if wide else reg.UC_X86_REG_ESP
        self.ip_reg = reg.UC_X86_REG_RIP if wide else reg.UC_X86_REG_EIP

    def put(self, addr, fmt, *vals):
        self.vm.mem_write(addr, struct.pack("<" + fmt, *vals))

    def get(self, addr, fmt):
        return struct.unpack("<" + fmt, self.vm.mem_read(addr, struct.calcsize("<" + fmt)))

    def call(self, address, registers, stack=(), end=STOP):
        self.put(self.sp, "Q" if self.wide else "I", STOP)
        if stack:
            self.put(self.sp + (0x28 if self.wide else 4), "I" * len(stack), *stack)
        self.vm.reg_write(self.sp_reg, self.sp)
        for r, v in registers:
            self.vm.reg_write(r, v)
        self.vm.emu_start(address, end, count=2_000_000)
        assert self.vm.reg_read(self.ip_reg) == end, (hex(address), hex(self.vm.reg_read(self.ip_reg)))


def bits(x):
    return struct.unpack("<I", struct.pack("<f", x))[0]


def check_curves(retail, game):
    @cache
    def track(raw):
        (n,) = struct.unpack_from("<I", raw)
        keys = [k for k, _ in struct.iter_unpack("<ff", raw[4:])]
        spans = [j for j in range(3, n - 1) if keys[j + 1] - keys[j] >= 1e-7]
        for image in (retail, game):
            image.vm.mem_write(TRACK, raw)
        game.call(0x3B3250, [(reg.UC_X86_REG_EAX, TRACK), (reg.UC_X86_REG_ESI, HEADER)], [CURVES])
        length, offset = game.get(HEADER, "II")
        assert length == len(spans) + 1 and HEADER + offset == CURVES
        knots = [keys[j] for j in spans] + [keys[-1]]
        assert game.get(CURVES + 16 * length, "f" * length) == tuple(knots)
        retail.put(HEADER, "II", length, offset)
        retail.put(CURVES + 16 * length, "f" * length, *knots)
        different = 0
        bound = 0.0
        for i, j in enumerate(spans):
            dest = CURVES + 16 * i
            retail.call(
                0x20056C5F0, [(reg.UC_X86_REG_RCX, TRACK), (reg.UC_X86_REG_EDX, j), (reg.UC_X86_REG_R8, dest)]
            )
            a, b = game.get(dest, "4f"), retail.get(dest, "4f")
            assert all(math.isfinite(c) for c in (*a, *b))
            if a != b:
                different += 1
                # Uniform absolute error bound for the whole cubic, including
                # intermediate values between animation frames.
                width = knots[i + 1] - knots[i]
                bound = max(bound, sum(abs(x - y) * width**k for k, (x, y) in enumerate(zip(a, b))))
        assert bound < 2e-5, (keys, bound)
        # Exercise the actual domain search and Horner evaluators, including
        # a backwards seek after the last frame, on every distinct track.
        for image in (game, retail):
            image.put(CURRENT, "I", 0)
        for time in (keys[0], (keys[0] + keys[-1]) / 2, keys[-1], keys[0]):
            game.call(
                0x3B3180, [(reg.UC_X86_REG_EAX, OUT), (reg.UC_X86_REG_ECX, HEADER)], [bits(time), CURRENT, 1]
            )
            retail.call(
                0x20056C420,
                [
                    (reg.UC_X86_REG_XMM0, bits(time)),
                    (reg.UC_X86_REG_RDX, HEADER),
                    (reg.UC_X86_REG_R8, OUT),
                    (reg.UC_X86_REG_R9, CURRENT),
                ],
                [1],
            )
            a, b = game.get(OUT, "f")[0], retail.get(OUT, "f")[0]
            assert abs(a - b) < 2e-5 and game.get(CURRENT, "I") == retail.get(CURRENT, "I"), (time, a, b)
        # Evaluate each native polynomial at every authored integer frame. Keep
        # the independent domain sampler calls above as a check of the layout.
        frames = np.arange(keys[0], keys[-1] + 1, dtype=np.float32)
        index = np.clip(np.searchsorted(knots, frames, side="right") - 1, 0, len(spans) - 1)
        t = frames - np.asarray(knots, dtype=np.float32)[index]
        values = []
        for image in (retail, game):
            coefficients = np.frombuffer(image.vm.mem_read(CURVES, 16 * len(spans)), dtype="<f4").reshape(
                -1, 4
            )
            c0, c1, c2, c3 = coefficients[index].T
            values.append(((c3 * t + c2) * t + c1) * t + c0)
        assert np.max(np.abs(values[0] - values[1])) < 2e-5
        return len(spans), different, bound, np.stack(values)

    return track


def compare_model_poses(tracks, names, parents, order):
    """Compose both games' baked channels on the mounted hierarchy at each source frame."""
    # Each clip's channels share the same start and end frame. Axes are build,
    # frame, bone, channel. Include the scale tracks in the local-channel check;
    # the engine propagates the rotation and translation to children before scale.
    samples = np.stack(tracks, axis=-1).reshape(2, -1, len(names), 9)
    local = {}
    for index, name in enumerate(names):
        values = samples[:, :, index]
        rotation = np.array([[clips.rotation(angles) for angles in build] for build in values[:, :, 3:6]])
        local[name] = rotation, values[:, :, None, :3]
    world = clips.world_pose(local, parents, order)
    worst = Counter()
    for name, (rotation, position) in world.items():
        delta = position[0, :, 0] - position[1, :, 0]
        distance = np.linalg.norm(delta, axis=-1)
        worst["all_joints_m"] = max(worst["all_joints_m"], float(distance.max()))
        worst["orientation_matrix"] = max(
            worst["orientation_matrix"], float(np.max(np.abs(rotation[0] - rotation[1])))
        )
        if name in ("LeftFoot", "RightFoot", "LeftToe", "RightToe"):
            worst["feet_m"] = max(worst["feet_m"], float(distance.max()))
            if len(delta) > 1:
                step_error = np.linalg.norm(np.diff(delta, axis=0), axis=-1).max()
                worst["foot_displacement_per_frame_m"] = max(
                    worst["foot_displacement_per_frame_m"], float(step_error)
                )
    assert max(worst.values()) < 2e-5, worst
    end = samples.shape[1] - 1
    return end + 1, worst, samples[:, [end // 4, 3 * end // 4], :, 3:6]


def read_rig(porter, source, mounted):
    rig = "animations/skeletons/scavengers_01.skeleton"

    def leaves(path):
        return subprocess.check_output(
            [porter, "dump-config", "--file", path, "--leaves"], text=True
        ).splitlines()

    assert sorted(leaves(source / rig)) == sorted(leaves(mounted / rig))
    return clips.skeleton_parents((mounted / rig).read_bytes())


def check_clip(retail, game, source, target, bake, names, parents):
    donor, mounted = source.read_bytes(), target.read_bytes()
    bones, count, _ = struct.unpack_from("<HBB", donor)
    assert bones == 70 and mounted[:4] == donor[:4]
    converted, duration = pack.widen_clip(donor, bones)
    assert converted == mounted, target
    headers = 4 + bones * 72
    assert mounted[headers + 16 * count :] == donor[headers + 12 * count :], target
    for image, raw, addr, r in [
        (retail, donor, 0x200595730, reg.UC_X86_REG_RCX),
        (game, mounted, 0x3B4EA0, reg.UC_X86_REG_EAX),
    ]:
        image.vm.mem_write(DATA, raw)
        image.call(addr, [(r, DATA)])
    totals = Counter()
    worst = 0.0
    tracks = []
    for i in range(bones * 9):
        (ptr,) = retail.get(DATA + 4 + i * 8, "Q")
        (ptr2,) = game.get(DATA + 4 + i * 8, "I")
        assert ptr2 - ptr == count * 4
        (n,) = retail.get(ptr, "I")
        raw = bytes(retail.vm.mem_read(ptr, 4 + 8 * n))
        assert game.vm.mem_read(ptr2, len(raw)) == raw
        domains, different, bound, values = bake(raw)
        tracks.append(values)
        totals.update(tracks=1, domains=domains, different_domains=different)
        worst = max(worst, bound)
    for i in range(count):
        a = retail.get(DATA + headers + i * 12, "QHBB")
        (ptr2,) = game.get(DATA + headers + i * 16, "I")
        assert ptr2 - a[0] == 4 * count
        assert game.get(DATA + headers + i * 16 + 8, "HBB") == a[1:]
    totals.update(events=count)
    order = sorted(names, key=lambda n: depths(n, parents))
    frames, pose, keyframes = compare_model_poses(tracks, names, parents, order)
    totals.update(frames=frames, joint_poses=bones * frames)
    return totals, worst, pose, keyframes, duration


def depths(name, parents):
    depth = 0
    while (name := parents.get(name)) is not None:
        depth += 1
    return depth


def donor_name(mounted):
    return mounted.removeprefix(pack.DEST).removeprefix("landing_v1/").removeprefix("landing_generic/")


def check_dispatch(retail, game, selectors):
    """Resolve clip names through retail code and the linked Rust thunks for both views."""
    jump, state, selector, bank, resource, entry, name, player = (DATA + i * 0x4000 for i in range(8))
    # Retail reads the real direction bits. Only player::can_sprint is replaced
    # with a one-byte answer so both equipment permission outcomes are covered.
    retail.put(jump + 0x30, "Q", player)
    for addr, value in (
        (state + 0x18, jump),
        (jump + 0x18, selector),
        (jump + 0x1C, player),
        (selector + 0x40, bank),
        (bank + 0x52C, resource),
        (resource + 0xB0, entry),
        (entry + 8, name),
    ):
        game.put(addr, "I", value)
    marker = selectors[0][1]["jump_hud"][43]
    game.vm.mem_write(name, marker.encode() + b"\0")
    generic_resource, generic_entry, generic_name = DATA + 0x28000, DATA + 0x29000, DATA + 0x2A000
    game.put(bank + 0x51C, "I", generic_resource)
    game.put(generic_resource + 0xB0, "I", generic_entry)
    game.put(generic_entry + 8, "I", generic_name)
    game.vm.mem_write(generic_name, selectors[0][1]["jump_hud"][39].encode() + b"\0")

    def target_index(kind, foot, phase):
        game.call(0x337660, [(reg.UC_X86_REG_EAX, phase), (reg.UC_X86_REG_ECX, foot)], [kind])
        return game.vm.reg_read(reg.UC_X86_REG_EAX)

    def reference(kind, foot, phase):
        retail.call(
            0x200406390,
            [
                (reg.UC_X86_REG_RCX, jump),
                (reg.UC_X86_REG_EDX, kind),
                (reg.UC_X86_REG_R8, foot),
                (reg.UC_X86_REG_R9, phase),
            ],
        )
        return retail.vm.reg_read(reg.UC_X86_REG_EAX)

    def actual(site, index):
        game.call(
            site,
            [
                (reg.UC_X86_REG_EAX, index),
                (reg.UC_X86_REG_EBX, state),
                (reg.UC_X86_REG_ESI, jump),
                (reg.UC_X86_REG_EDI, jump),
            ],
            end=site + 6,
        )
        return game.vm.reg_read(reg.UC_X86_REG_EAX)

    def same(src_index, dst_index):
        for src, dst in selectors:
            for view in ("jump", "jump_hud"):
                donor = src[view][src_index].removeprefix(pack.SOURCE)
                mounted = donor_name(dst[view][dst_index])
                assert donor == mounted, (view, src_index, dst_index, donor, mounted)

    for kind in range(1, 13):
        for foot in (0, 1):
            for part in range(4):
                if part < 2 or kind not in (2, 3, 4):
                    same(reference(kind, foot, part), target_index(kind, foot, part))
    comparisons = 0
    gate = DATA + 0x2B000
    retail.vm.mem_write(0x20030BEA0, b"\xa1" + struct.pack("<Q", gate) + b"\xc3")
    game.vm.mem_write(0x2DBF40, b"\xa1" + struct.pack("<I", gate) + b"\xc2\x04\x00")
    seen = set()
    for allowed in (0, 1):
        for im in (retail, game):
            im.put(gate, "I", allowed)
        for low in range(16):
            for extra in (0, 0x20, 0x100, 0x120, 0x200, 0x220, 0x300, 0x320):
                mask = low | extra
                retail.put(player + 0x720, "Q", mask)
                game.put(player + 0x330, "I", mask)
                game.call(0x34417A, [(reg.UC_X86_REG_EDI, state), (reg.UC_X86_REG_EBX, 0)], end=0x344180)
                game.put(player + 0x330, "I", mask ^ 0x201)
                for kind in (2, 3, 4):
                    for foot in (0, 1):
                        for part, site in ((2, 0x3439EB), (3, 0x343FEE), (2, 0x3442A9)):
                            a = reference(kind, foot, part)
                            b = actual(site, target_index(kind, foot, part))
                            same(a, b)
                            seen.add(a)
                            comparisons += 1
    # The donor's input classifier returns 1..12 for legal input. Force its
    # documented default branch only after testing the intact classifier.
    assert seen == set(range(60, 78)), seen
    retail.vm.mem_write(0x200405BA0, bytes.fromhex("b8 0d 00 00 00 c3"))
    retail.vm.ctl_remove_cache(0x200405BA0, 0x200405E10)
    game.put(state + 0x24, "B", 0xFF)
    for kind in (2, 3, 4):
        for foot in (0, 1):
            for phase, site in ((2, 0x3439EB), (3, 0x343FEE), (2, 0x3442A9)):
                same(reference(kind, foot, phase), actual(site, target_index(kind, foot, phase)))
    print(
        f"{comparisons} sprint landing lookups including restore agree in all three families and both views"
    )


def check_blends(retail, game, selectors, keyframes):
    """Compare the actual mixers on registered pose pairs at three transition weights."""
    vector, entries = DATA + 0x1200, DATA + 0x1400
    retail.vm.reg_write(reg.UC_X86_REG_GS_BASE, DATA + 0xF0000)
    retail.put(DATA + 0xF0010, "Q", STACK)  # Win64 stack limit for the mixer's local vector.
    for im in (retail, game):
        im.put(vector, "QQQ" if im.wide else "III", entries, entries + 32, entries + 32)
    pairs = set()
    for _, bank in selectors:
        for view in ("", "_hud"):
            for state in pack.MOVEMENT:
                bases = bank[state + view][::6]
                for d in range(1, 9):
                    for dest in (
                        bases[0],
                        bases[1 + (d % 8)],
                        bases[1 + ((d + 3) % 8)],
                        bank["aimed_stand" + view][6 * d],
                        bank["crouch" + view][6 * d],
                    ):
                        pairs.add((bases[d], dest))
            jump, sprint = bank["jump" + view], bank["sprint" + view]
            for j, start in enumerate((36, 44, 52)):
                pairs.add((bank["stand" + view][(6, 12, 48)[j]], sprint[2 * j]))
                for foot in (0, 4):
                    pairs.add((sprint[2 * j], jump[start + foot]))
                    for landing in (2, 3, 6, 7):
                        pairs.add((jump[start + foot], jump[start + landing]))
                for landing, gait in (
                    (2, bank["stand" + view][0]),
                    (6, bank["stand" + view][6]),
                    (7, sprint[2 * j]),
                ):
                    pairs.add((jump[start + landing], gait))
    worst = 0.0
    for a, b in sorted(pairs):
        # Sample the outgoing clip late and the incoming clip early. Angles
        # for each side come from that executable's own cubic coefficients.
        for weight in (0.25, 0.5, 0.75):
            for joint in range(70):
                results = []
                for side, im in enumerate((retail, game)):
                    first, second = keyframes[a][side, 1, joint], keyframes[b][side, 0, joint]
                    im.put(entries, "8f", *first, 1 - weight, *second, weight)
                    if im.wide:
                        im.call(
                            0x20055CAB0,
                            [(reg.UC_X86_REG_RCX, OUT), (reg.UC_X86_REG_RDX, vector), (reg.UC_X86_REG_R8, 1)],
                        )
                    else:
                        im.call(0x3B1C10, [(reg.UC_X86_REG_EAX, vector)], [OUT, 1])
                    results.append(im.get(OUT, "4f"))
                # q and -q produce the same orientation.
                err = min(max(abs(x - sign * y) for x, y in zip(*results)) for sign in (1, -1))
                assert err < 2e-5, (a, b, joint, weight, results, err)
                worst = max(worst, err)
    print(
        f"{len(pairs)} distinct clip transitions, {len(pairs) * 210} native joint blends; maximum quaternion component difference {worst:.8g}"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("retail_exe", "game_exe", "porter", "source", "mounted"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    retail, game = Image(args.retail_exe, True), Image(args.game_exe, False)
    assert retail.hash == RETAIL_SHA
    bake = check_curves(retail, game)
    parents = read_rig(args.porter, args.source, args.mounted)
    seen_rigs = {}
    pose_error = Counter()
    keyframes = {}
    durations = {}
    used = set()
    selectors = []
    total = Counter()
    worst = 0.0
    for selector in pack.SELECTORS:
        src = pack.string_arrays(args.porter, args.source / selector)
        dst = pack.string_arrays(args.porter, args.mounted / selector)
        selectors.append((src, dst))
        for state in (*pack.MOVEMENT, "sprint", "jump"):
            for view in (state, state + "_hud"):
                converted = pack.adapted(view, src[view], dst[view])
                for i, name in enumerate(dst[view]):
                    if not pack.movement_slot(view, i):
                        continue
                    assert name.startswith(pack.DEST)
                    src_name = pack.SOURCE + donor_name(name)
                    assert src_name == converted[i]
                    if state in pack.MOVEMENT:
                        direction, role = divmod(i, 6)
                        assert src_name == src[view][direction * 9 + role]
                    elif state == "sprint":
                        assert src_name == src[view][i]
                    total.update(slots=1)
                    used.add((src_name, name))
    for src, dst in selectors:
        for view in ("jump", "jump_hud"):
            assert {n.removeprefix(pack.SOURCE) for n in src[view]} == {donor_name(n) for n in dst[view]}
    check_dispatch(retail, game, selectors)
    for i, (src, dst) in enumerate(sorted(used), 1):

        def asset(root, path):
            return (root / path.removeprefix("resources/")).with_suffix(".b-spline")

        source, target = asset(args.source, src), asset(args.mounted, dst)
        rigs = [p.with_suffix(".bones_names") for p in (source, target)]
        identity = tuple(sha256(p.read_bytes()).digest() for p in rigs)
        if identity not in seen_rigs:
            names, mounted_names = [pack.string_arrays(args.porter, p)["bones_names"] for p in rigs]
            assert names == mounted_names and len(set(names)) == 70 and set(names) == parents.keys()
            seen_rigs[identity] = names
        stats, err, pose, keyframes[dst], durations[dst] = check_clip(
            retail, game, source, target, bake, seen_rigs[identity], parents
        )
        pose_error |= pose
        total.update(stats)
        worst = max(worst, err)
        if i % 50 == 0:
            print(f"{i}/{len(used)} clips verified", flush=True)
    for _, bank in selectors:
        for state in (*pack.MOVEMENT, "sprint", "jump"):
            for i, (world, hud) in enumerate(zip(bank[state], bank[state + "_hud"], strict=True)):
                if pack.movement_slot(state, i):
                    assert durations[world] == durations[hud], (world, hud)
    check_blends(retail, game, selectors, keyframes)
    print("maximum model-space discrepancies:", dict(pose_error))
    print(
        f"target {game.hash}: {len(used)} clips, {dict(total)}, {bake.cache_info().currsize} distinct tracks; maximum absolute cubic difference bound {worst:.8g}"
    )


if __name__ == "__main__":
    main()
