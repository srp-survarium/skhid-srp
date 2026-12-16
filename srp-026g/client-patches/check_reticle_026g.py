#!/usr/bin/env python3
"""Run patch `reticle`'s drawing (rust/patches/src/reticle/draw.rs over vostok/reticle.rs, its hooks
of reticle.toml; ../docs/notes/reticle-choice.md, "The drawing") in the default build on made-up game
objects, the original beside it.

    python check_reticle_026g.py <original survarium.exe>

Requires Python `unicorn`. check_attachments_026g.py's harness: the modules table is the
weapon-modules crate's sample (the AK-74M with the sample's EOTech, a collimator, its eye in the
gun's eye plane), the weapon cooked and called back as there. The reticle table is fed by the
server's A9 at the lobby's dispatcher (0x274A39, as check_reticle_table_026g.py sends it). Stubbed
besides the attachments harness's: the scene renderer's register_material_parameter (0x24D30),
set_model_material_parameter_impl (0x24E60) and append_model_material (0x24FE0), get_all_surfaces
(0x159700: the pattern model's one surface instance) and query_resources (0xE5B60), each recorded.

- weapon::draw's end (0x245017, after patch 161's draw) of the fitted weapon, its optic's aimed
  model in the scene: the first draw wants the pattern and draws nothing; the patch's handler of
  game::tick's frame site (0x1EC8EC, through its shim) asks for its model alone (class 15); the patch's callback takes it (a reference); the
  next draw registers `solid_color_specular` (a float4) once, appends the model's own surface's
  material effects to it (index 0), sets the appended emission (the colour times the brightness's
  multiplier, 20 at 6, and 1) and adds the model to the scene, drawn first-person and movable; the
  draws after move it (an update) and set nothing again;
- its frame: the size's scale times the optic's `aim` place times the aimed model's frame (+660h):
  two draws at two frames give one place in the optic's frame, scaled, in the eye's axes (the
  table's eye of that fit, by the optic's anchor); for an optic whose eye is its own locator (the
  sample's PSO-1, given lists here), at that locator's origin (the eye is the locator after a half
  turn about y on the optic's frame, Placement::child);
- a new choice (A9 again: another colour, size and brightness): the emission set again, the scale
  the new one, nothing appended again;
- the optic's aimed model out of the scene: the reticle removed, once; back in: added again;
  weapon::on_hide (0x244017): removed;
- another weapon without an aimed optic drawn meanwhile: the reticle stays;
- a scope the table has no lists for: nothing drawn, nothing asked;
- the original: no call of the three, no query.
"""
import math
import os
import struct
import sys

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])

from unicorn import UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_ESP, UC_X86_REG_EIP

import patch_026g as base
import check_attachments_026g as A
import check_sight_view_026g as S

REGISTER, SET_PARAMETER, APPEND, SURFACES, QUERY = 0x24D30, 0x24E60, 0x24FE0, 0x159700, 0xE5B60
DISPATCH, DISPATCH_DONE, DISPATCH_JUMP = 0x274A39, 0x274A30, 0x274A3F
OPTICS, AIM_MODEL = 0x1808, 0x10C
ASSETS_WORD = 3
AK, EOTECH, PSO1 = 3, 1771, 1755
SIZES = (1.0, 0.8, 0.6, 0.4)
RED, GREEN = ("red", (1.0, 0.0, 0.0)), ("green", (0.0, 1.0, 0.0))
SCOPE_ITEM = 90
KEY, KEY_END, SEND = 0x23FE37, 0x23FE3C, 0x270950


def intensity(level):
    return round(2.5 * 2 ** ((level - 6) / 4), 4)


def text(value):
    return bytes([len(value)]) + value.encode()


def message(choices, scopes=(1771,), seconds=()):
    """A9's body: `scopes` (the sample's EOTech) with lists, the account's EOTech items' choices."""
    out = bytes([len(scopes)])
    for scope in scopes:
        out += struct.pack("<HB", scope, 2)
        for name in ("dot", "eotech_ring"):
            out += text(name) + text("weapons/reticles_069/" + name)
        out += bytes([len(SIZES)]) + b"".join(struct.pack("<f", s) for s in SIZES)
        out += bytes([2]) + b"".join(text(name) + struct.pack("<3f", *rgb) for name, rgb in (RED, GREEN))
    out += struct.pack("<H", len(choices))
    for item, numbers in choices:
        out += struct.pack("<IH", item, scopes[0]) + bytes(numbers)
    return out + struct.pack("<H", len(seconds)) + b"".join(struct.pack("<II", *pair) for pair in seconds)


def profile(run, player, weapon, gun, scope, value, slot=7):
    """The match profile for this slot, with one packed kit and its own item id."""
    inventory, body = run.block(0x200), run.block(0x4634)
    run.u32(player + 0x10C, inventory)
    run.u32(player + 0x6B8, body)
    run.emu.mem_write(player + 0x115, bytes([0]))
    run.emu.mem_write(body + 0x57, bytes([1]))
    equip(run, player, weapon, gun, scope, value, slot, 0)
    return body


def equip(run, player, weapon, gun, scope, value, slot, index):
    """The inventory item's dictionary entry is independent of the model's srp_gun."""
    inventory, body = run.u32(player + 0x10C), run.u32(player + 0x6B8)
    entry = run.block(0x120)
    run.u32(weapon + 0x26C, entry)
    run.u32(entry, gun)
    run.u32(inventory + 0x10C + slot * 4, weapon + 0x10)
    run.emu.mem_write(body + 0x1564, bytes([index + 1]))
    run.u32(body + 0x98 + slot * 4, index)
    item = body + 0x1568 + 0xB4 * index
    run.emu.mem_write(item, struct.pack("<IH", 53 + index, gun))
    record = item + 0x6C
    run.emu.mem_write(item + 0x60, struct.pack("<III", record, record + 24, record + 72))
    run.emu.mem_write(record, struct.pack("<IIQB", SCOPE_ITEM, scope, value, 3))


def inverse(m):
    """A rigid (rotation and translation, row vectors) matrix's inverse."""
    r = [[m[4 * i + j] for j in range(3)] for i in range(3)]
    t = m[12:15]
    rt = [[r[j][i] for j in range(3)] for i in range(3)]
    it = [-sum(t[k] * rt[k][j] for k in range(3)) for j in range(3)]
    return [rt[0][0], rt[0][1], rt[0][2], 0, rt[1][0], rt[1][1], rt[1][2], 0, rt[2][0], rt[2][1], rt[2][2], 0,
            it[0], it[1], it[2], 1]


class Run(S.Run):
    def __init__(self, data):
        super().__init__(data, (A.SAMPLE / "sample-v4.srpm").read_bytes())
        self.calls, self.queries = [], []
        for at in (REGISTER, SET_PARAMETER, APPEND, SURFACES, QUERY):
            self.emu.hook_add(UC_HOOK_CODE, self.render_stub, begin=at, end=at)
        for at in (DISPATCH_DONE, DISPATCH_JUMP, KEY_END, SEND):
            self.emu.hook_add(UC_HOOK_CODE, self.stop, begin=at, end=at)
        self.surface_instance = 0

    def appended_colours(self, name, colour, start=0x1AB534, slot=1):
        """Bind an actual PS table, draw a coloured surface, then bind that
        same table for the next surface. Stub only effect selection and
        the draw. Starting at 0x1AB53E bypasses the hook for the control."""
        backend, effect = self.block(0x2B00), self.block(0x5630)
        frame, stage, surface, ps, host = [self.block(0x80) for _ in range(5)]
        material, entry, param = self.block(0x300), self.block(0x910), self.block(0x48)
        table, binding, buffers = self.block(0x320), self.block(0x18), self.block(8)
        buffer, shadow, default = self.block(0x68), self.block(0x90), self.block(16)
        self.u32(0x2260490, backend)
        self.u32(backend + 0x2A34, 1)
        self.u32(frame + 8, stage)
        self.emu.mem_write(material + 0x114, name + b"\0")
        self.u32(entry + 0x90C, material)
        self.u32(entry, param)
        self.u32(entry + 4, param if colour is None else param + 0x48)
        if colour is not None:
            self.emu.mem_write(param, struct.pack("<4f", *colour))
        self.u32(param + 0x40, 16)
        self.u32(param + 0x44, host)
        self.u32(ps + 8, table)
        self.u32(table + 4, binding)
        self.u32(table + 8, binding + 0x18)
        self.u32(table + 0x310, buffers)
        self.u32(table + 0x314, buffers + 8)
        self.u32(buffers + 4, buffer)
        self.u32(buffer + 0x58, shadow)
        self.u32(buffer + 0x5C, 64)
        self.u32(host, default)
        self.emu.mem_write(default, struct.pack("<4f", *GLASS))
        self.emu.mem_write(binding, struct.pack("<4H3I", 16, 1, slot, 32, default, 16, host))
        draws = []

        def pixel_pass(uc, *_):
            # Tail-call res_xs<ps_data>::apply with the selected program.
            sp = uc.reg_read(UC_X86_REG_ESP)
            assert uc.reg_read(UC_X86_REG_EAX) == effect and self.u32(effect + 0x5620) == 0
            self.u32(sp - 4, self.u32(sp))
            self.u32(sp, ps)
            uc.reg_write(UC_X86_REG_ESP, sp - 4)
            uc.reg_write(UC_X86_REG_EIP, 0x3DAF80)

        def value():
            return struct.unpack("<4f", self.emu.mem_read(shadow + 32, 16))

        def draw(uc, *_):
            sp = uc.reg_read(UC_X86_REG_ESP)
            assert uc.reg_read(UC_X86_REG_EAX) == surface and self.u32(sp + 4) == stage
            draws.append(value())
            self.u32(buffer + 0x64, 0)  # consumed by this draw
            uc.reg_write(UC_X86_REG_EIP, self.u32(sp))
            uc.reg_write(UC_X86_REG_ESP, sp + 8)

        hooks = [self.emu.hook_add(UC_HOOK_CODE, callback, begin=at, end=at)
                 for at, callback in [(0x3D7230, pixel_pass), (0x1AB0F0, draw), (0x1AB555, self.stop)]]
        sp = A.STACK - 0x5000
        assert self.run(start, (0x1AB555,), sp, ebp=frame, ebx=surface, edi=entry, eax=effect) == 0x1AB555
        assert self.emu.reg_read(UC_X86_REG_ESP) == sp
        for hook in hooks:
            self.emu.hook_del(hook)
        self.u32(sp, A.STOP)
        self.u32(sp + 4, ps)
        assert self.run(0x3DAF80, (A.STOP,), sp) == A.STOP
        return draws, value(), self.u32(buffer + 0x64)

    def post_draws(self, instance):
        """One synthetic foreground list entry and the end of bloom. The
        material alone is insufficient: this must be the current instance.
        Stub the nested call here. check_first_person_occlusion runs it.
        """
        frame, stage, post, owner, stages = [self.block(0x200) for _ in range(5)]
        surface, render, material = [self.block(0x300) for _ in range(3)]
        self.u32(frame + 4, 0x1AB88F)
        self.u32(frame + 8, stage)
        self.u32(frame + 0x10, 1)
        self.u32(surface + 0x38, render)
        self.u32(surface + 0x3C, instance)
        self.u32(render + 0x1C, material)
        self.emu.mem_write(material + 0x114, b"weapons/reticles_069/reticle\0")
        self.u32(post + 8, owner)
        self.u32(owner + 0x150, stages)
        self.u32(stages + 0x3C, stage)
        self.emu.mem_write(0x1AB750, bytes([0xC3]))
        calls = []
        hooks = [self.emu.hook_add(UC_HOOK_CODE, self.stop, begin=at, end=at) for at in (0x1AB570, 0x1B29DA)]
        hooks.append(self.emu.hook_add(UC_HOOK_CODE, lambda uc, *_: calls.append(uc.reg_read(UC_X86_REG_ECX)),
                                      begin=0x1AB750, end=0x1AB750))
        assert self.run(0x1AB433, (0x1AB570,), A.STACK - 0x5000, ebp=frame, ebx=surface) == 0x1AB570
        assert self.run(0x1B29D3, (0x1B29DA,), A.STACK - 0x5000, ebp=post) == 0x1B29DA
        for hook in hooks:
            self.emu.hook_del(hook)
        return calls == [stage]

    def render_stub(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        arg = lambda n: self.u32(sp + 4 * n)
        if address == REGISTER:
            handle = arg(2)
            self.calls.append(("register", arg(1), handle, self.text(self.u32(handle + 4)).decode(), self.u32(handle + 8)))
            pops = 8
        elif address == APPEND:
            self.calls.append(("append", arg(1), arg(2), self.u32(arg(3)), arg(4)))
            pops = 0x10
        elif address == SET_PARAMETER:
            self.calls.append(("set", arg(1), arg(2), self.u32(arg(3)), arg(4), arg(5),
                               tuple(round(v, 4) for v in self.floats(arg(6), arg(7) // 4))))
            pops = 0x1C
        elif address == SURFACES:          # (instance, &buffer_vector): the model's one surface
            vector = arg(2)
            begin = self.u32(vector)
            self.u32(begin, self.surface_instance)
            self.u32(vector + 4, begin + 4)
            self.calls.append(("surfaces", arg(1)))
            pops = 8
        else:                              # query_resources: EAX the requests, ECX their count; the caller pops
            requests, count = emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_ECX)
            self.queries.append([(self.text(self.u32(requests + 8 * i)).decode(), self.u32(requests + 8 * i + 4))
                                 for i in range(count)])
            pops = 0
        emu.reg_write(UC_X86_REG_EIP, self.u32(sp))
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)

    def dispatch(self, body):
        """lobby_client::on_message_received past its messaging ids with A9 and a reader of `body`:
        where it went."""
        reader, data, frame, client = self.block(0x10), self.block(len(body) + 4), self.block(0x40), self.block(0x40)
        self.emu.mem_write(data, body)
        self.emu.mem_write(reader, struct.pack("<III", data, data, len(body)))
        self.u32(frame + 0xC, reader)
        sp = A.STACK - 0x8000
        return self.run(DISPATCH, (DISPATCH_DONE, DISPATCH_JUMP), sp, edx=0xA9, ebx=client, ebp=frame)

    def shim(self, handler, *args):
        """One generated reticle hook, with this site's stack arguments."""
        frame = (self.block(0x1100) + 0xF) & ~0xF
        regs, stack = frame + 0x10, frame + 0x300
        self.u32(frame, regs)
        self.u32(frame + 4, frame + 0x80)
        self.u32(regs + 12, stack - 8)  # pushad's ESP
        for i, arg in enumerate(args, 1):
            self.u32(stack + 4 * i, arg)
        sp = A.STACK - 0x9000
        self.emu.mem_write(sp, struct.pack("<2I", A.STOP, frame))
        return self.run(base.arena().symbols["hook_reticle_" + handler], (A.STOP,), sp)

    def query(self):
        return self.shim("on_tick")

    def answer(self, callback="reticle_on_loaded"):
        """The patch's query callback with the pattern's model: its holder, and its one surface's
        material effects."""
        holder, instance = self.part()
        surface, effects = self.block(0x100), self.block(0x100)
        self.surface_instance = self.block(0x80)
        self.u32(self.surface_instance + 0x38, surface)
        self.u32(surface + 0x1C, effects)
        results = self.block(0x12C + 0x2E0)
        self.u32(results + 0x38, 1)
        self.u32(results + 0x12C, holder)
        sp = A.STACK - 0xA000
        self.emu.mem_write(sp, struct.pack("<3I", A.STOP, results, ASSETS_WORD))
        self.run(base.arena().symbols[callback], (A.STOP,), sp)
        return holder, instance, effects

    def connect(self, weapon):
        client = self.block(0x1F2000)
        self.u32(self.game + 0x53AC, client)
        self.u32(client, 0x9FFB14)
        self.u32(client + 4, self.player)
        self.emu.mem_write(self.player + 0x33F, bytes([1]))
        self.u32(self.handler + 0x334, self.u32(weapon + 0x180C))
        # No lobby messaging link. Live edits must remain local.
        return client

    def key(self, dik, kind=1, action=0x49):
        """The keyboard handler just past the game's binding lookup, up to send_apply_decal."""
        frame = self.block(0x20)
        self.u32(frame + 0x0C, dik)
        self.u32(frame + 0x10, kind)
        end = self.run(KEY, (KEY_END, SEND), A.STACK - 0x8000, eax=action, ebx=self.handler, ebp=frame)
        if end == KEY_END:
            return None
        assert end == SEND, hex(end)
        sp = self.emu.reg_read(UC_X86_REG_ESP)
        return struct.unpack("<4I4BI", self.emu.mem_read(sp + 4, 24))

    def hidden(self, weapon):
        return self.run(A.HIDDEN, (A.HIDDEN_END,), A.STACK - 0x5000, esi=weapon)


GLASS = (0.25, 0.5, 0.75, 1.0)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    late_join = open(base.late_join_bin(), "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None, late_join)
    built = bytes(built)
    table = (A.SAMPLE / "sample-v4.srpm").read_bytes()
    cases = A.loadouts()
    failed = 0

    def report(ok, what):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}")

    def named(gun, scope, muzzle, grip):
        return {"srp_gun": gun, "srp_scope": scope, "srp_muzzle": muzzle, "srp_grip": grip}

    pattern = b"weapons/reticles_069/reticle"
    red, green = (2.5, 0., 0., 1.), (0., 4., 0., 1.)
    draw = Run(built).appended_colours
    report(draw(pattern, red, start=0x1AB53E) == ([red], red, 0),
           "control: the original appended pass leaves its red on the next surface sharing the table")
    for colour in (red, green):
        report(draw(pattern, colour) == ([colour], GLASS, 1),
               f"only the reticle sees {colour}, the next surface uploads its own float4")
    report(draw(b"other/material", red) == ([red], red, 0), "other appended materials still use the native path")
    report(draw(pattern, None) == ([GLASS], GLASS, 0), "the first draw before the colour arrives keeps the default")
    zero = (0.,) * 4
    report(draw(pattern, red, slot=0xFFFF) == ([zero], zero, 0), "no colour write for an unbound host")

    natives = 5      # the native requests of check_attachments_026g's config (NATIVE)

    def fitted(data, key, run=None):
        """A weapon cooked with `key` fitted and called back, its optic's aimed model in the scene:
        the run, the weapon, the aimed model's instance."""
        if run is None:
            run = Run(data)
            run.dictionary_configs(6, table)
        case = cases[key]
        weapon, _ = run.weapon(4, [(1, A.translate(0.0, 0.042, -0.636)), (1, A.translate(0.0, 0.07, 0.02)),
                                   (0, A.translate(0.0, 0.08, 0.1))])
        player = run.player
        run.u32(weapon + 8, player)
        run.emu.mem_write(player + 0x116, b"\1")
        resource, _ = run.config(named(*key))
        if run.cook(resource, weapon) is None:
            return None
        parts = [run.part() for _ in case["parts"]] if isinstance(case, dict) else []
        scope = [run.block(0x120)] if key[1] in A.SCOPE_ITEMS else []
        results = scope + [run.block(0x120) for _ in range(natives)] + [h for h, _ in parts]
        if run.callback(weapon, resource, results) != A.LOADED_END:
            return None
        optics, (aimed, aimed_instance) = run.block(0x120), run.part()
        run.u32(weapon + OPTICS, optics)
        run.u32(optics + AIM_MODEL, aimed)
        run.emu.mem_write(aimed_instance + 0x10D, b"\1")
        return run, weapon, aimed_instance

    W1 = A.multiply(A.rotation_y(0.3), A.translate(1.0, 1.5, -2.0))
    W2 = A.multiply(A.rotation_y(-0.6), A.translate(-3.0, 0.5, 4.0))
    BONES = [A.IDENTITY] * 4

    def draw(run, weapon, frame):
        run.put_floats(weapon + A.FRAME, frame)
        run.calls = []
        stopped = run.draw(weapon, A.IDENTITY, BONES)
        return stopped, [c for c in run.calls if c[0] != "surfaces"], [r for r in run.rendered]

    print("the drawing (weapon::draw's end 0x245017, the frame site 0x1EC8EC, the query's callback)")
    made = fitted(built, (AK, EOTECH, 0, 0))
    if made is None:
        report(False, "the EOTech on the AK-74M: the cook or its callback did not reach its sites")
        sys.exit(1)
    run, weapon, aimed_instance = made
    report(run.dispatch(message([])) == DISPATCH_DONE, "A9 taken at the dispatcher (no choice: the lists' default)")
    stopped, calls, rendered = draw(run, weapon, W1)
    report(stopped == A.DRAW_END and calls == [] and run.queries == [],
           "the first draw: the pattern wanted, nothing drawn, nothing asked yet")
    run.query()
    report(run.queries == [[("weapons/reticles_069/dot", 15)]], f"the frame site asks for the dot's model alone, class 15 ({run.queries})")
    run.query()
    report(len(run.queries) == 1, "one query at a time: the next frame asks nothing more")
    holder, instance, effects = run.answer()
    report(run.u32(holder + 0xD0) == 2, "the callback keeps the model (a reference of its own)")

    stopped, calls, rendered = draw(run, weapon, W1)
    report(run.post_draws(instance) and not run.post_draws(aimed_instance),
           "only the submitted instance requests the custom mark pass")
    ref, renderer = holder + 0x108, run.u32(A.RENDERER + 0x200064)
    register = [c for c in calls if c[0] == "register"]
    handle = register[0][2] if register else None
    want = [("register", renderer, handle, "solid_color_specular", 1),
            ("append", renderer, ref, effects, 0),
            ("set", renderer, ref, effects, 0, handle, (intensity(6), 0.0, 0.0, 1.0))]
    report(calls == want, "the next draw registers solid_color_specular (a float4), appends the surface's material "
                          f"effects (index 0) and sets their emission, red at 2.5 ({calls})")
    ours = [(op, at) for op, inst, at in rendered if inst == instance]
    report(len(ours) == 1 and ours[0][0] == "add" and run.byte(instance + 0x114) == 1 and run.byte(instance + 0x115) == 1,
           "the model added to the scene, first-person and movable")
    first = ours[0][1] if ours else None

    stopped, calls, rendered = draw(run, weapon, W2)
    ours = [(op, at) for op, inst, at in rendered if inst == instance]
    report(calls == [] and len(ours) == 1 and ours[0][0] == "update", "the next draw: moved (an update), nothing set again")
    second = ours[0][1] if ours else None
    if first and second:
        a1, a2 = A.multiply(first, inverse(W1)), A.multiply(second, inverse(W2))
        scale = math.sqrt(sum(v * v for v in a1[0:3]))
        report(A.close(a1, a2, 1e-4) and abs(scale - 1.0) < 1e-4,
               f"one place in the optic's frame at both frames, scale {scale:.4f} (size 0, 1.0)")
        _, eye = cases[(AK, EOTECH, 0, 0)]["eye"]["optic"]
        report(A.close(A.multiply(a1, cases[(AK, EOTECH, 0, 0)]["optic"][1])[0:11], eye[0:11], 1e-4),
               "its axes the eye's (the EOTech's eye in the gun's plane)")

    profile(run, run.u32(weapon + 8), weapon, AK, EOTECH, 0xA703000000000000, slot=10)
    report(run.dispatch(message([(80, (1, 0, 0, 6)), (SCOPE_ITEM, (0, 2, 1, 9))])) == DISPATCH_DONE, "A9 again: green, size 2, brightness 9")
    stopped, calls, rendered = draw(run, weapon, W1)
    ours = [(op, at) for op, inst, at in rendered if inst == instance]
    report(calls == [("set", renderer, ref, effects, 0, handle, (0.0, intensity(9), 0.0, 1.0))],
           f"the emission set again, green at 4.20, nothing appended ({calls})")
    if ours and ours[0][1]:
        scale = math.sqrt(sum(v * v for v in A.multiply(ours[0][1], inverse(W1))[0:3]))
        report(abs(scale - SIZES[2]) < 1e-4, f"the scale the new size's ({scale:.4f})")

    other = run.weapon(4, [(1, A.translate(0, 0, 0))] * 3)[0]
    run.calls = []
    run.rendered = []
    run.draw(other, A.IDENTITY, BONES)
    report(not [r for r in run.rendered if r[1] == instance], "another weapon drawn without an aimed optic: the reticle stays")

    run.emu.mem_write(aimed_instance + 0x10D, b"\0")
    stopped, calls, rendered = draw(run, weapon, W1)
    report([(op, inst) for op, inst, _ in rendered if inst == instance] == [("remove", instance)],
           "the optic's aimed model out of the scene: the reticle removed")
    report(not run.post_draws(instance), "a lingering entry for the hidden pattern cannot draw it again")
    stopped, calls, rendered = draw(run, weapon, W1)
    report(not [r for r in rendered if r[1] == instance], "and not again")
    run.emu.mem_write(aimed_instance + 0x10D, b"\1")
    stopped, calls, rendered = draw(run, weapon, W1)
    report([(op, inst) for op, inst, _ in rendered if inst == instance] == [("add", instance)] and calls == [],
           "back in: added again, nothing set again")
    run.rendered = []
    report(run.hidden(weapon) == A.HIDDEN_END and [(op, inst) for op, inst, _ in run.rendered if inst == instance]
           == [("remove", instance)], "weapon::on_hide: removed")

    # The character can reuse a player whose profile belongs to a different
    # copy. Read its shown profile just as the upgrade window does.
    player, menu, character = run.u32(weapon + 8), run.block(0x800), run.block(0xD600)
    run.u32(menu + 0x694, character)
    run.u32(character + 0xD2BC, menu)
    run.u32(character + 0xD2B8, player)
    run.u32(player + 0x128, weapon)
    body = run.u32(player + 0x6B8)
    run.emu.mem_write(character + 0x18, bytes(run.emu.mem_read(body, 0x4634)))
    run.emu.mem_write(character + 0x18 + 0x98 + 7 * 4, bytes([255, 255]))
    run.emu.mem_write(aimed_instance + 0x10D, bytes([0]))
    normal, normal_instance = run.part()
    run.u32(run.u32(weapon + OPTICS) + 0x108, normal)
    run.emu.mem_write(normal_instance + 0x10D, bytes([1]))
    _, calls, rendered = draw(run, weapon, W1)
    report(any(op == "add" and inst == instance for op, inst, _ in rendered)
           and run.post_draws(instance) and run.byte(instance + 0x114) == 1,
           "the main mark follows the normal model at the hip in the foreground pass")
    hip = next(at for op, inst, at in rendered if inst == instance and op == "add")
    # The local player can already rotate the camera before a live design
    # update. Keep the fitted copy and use the depth-tested world pass.
    gun = run.u32(run.u32(weapon + 0x1810) + 0x108)
    run.emu.mem_write(gun + 0x114, bytes([0]))
    _, _, rendered = draw(run, weapon, W1)
    report(any(op == "remove" and inst == instance for op, inst, _ in rendered)
           and not run.post_draws(instance), "entering third person retires the foreground mark")
    run.query()
    _, orbit, _ = run.answer("reticle_on_other")
    _, calls, rendered = draw(run, weapon, W1)
    report(any(op == "add" and inst == orbit and A.close(at, hip, 1e-4) for op, inst, at in rendered)
           and any(c[0] == "set" and c[-1] == (0.0, intensity(9), 0.0, 1.0) for c in calls)
           and run.byte(orbit + 0x114) == 0 and not run.post_draws(orbit),
           "the countdown shows the same green mark at the same size and position in the world")
    _, _, rendered = draw(run, weapon, W2)
    report(any(op == "update" and inst == orbit
               and A.close(A.multiply(at, inverse(W2)), A.multiply(hip, inverse(W1)), 1e-4)
               for op, inst, at in rendered), "the mark stays on the sight while rotating")
    run.emu.mem_write(gun + 0x114, bytes([1]))
    _, _, rendered = draw(run, weapon, W1)
    report([(op, inst) for op, inst, _ in rendered if inst in (orbit, instance)]
           == [("remove", orbit), ("add", instance)] and run.post_draws(instance),
           "entering first person replaces the world mark without a hide event")
    run.hidden(weapon)
    # The character draws this weapon in the world, even as the lobby
    # clears the player. A foreground weapon here would be a hip view.
    run.emu.mem_write(gun + 0x114, bytes([0]))
    # An own paint selects a different body from the inventory item.
    # The displayed copy and the drawn item still identify the same gun.
    run.u32(run.u32(weapon + 0x26C), 101)
    run.emu.mem_write(character + 0x18 + 0x1568 + 4, struct.pack("<H", 101))
    run.shim("on_character", character)
    _, calls, rendered = draw(run, weapon, W1)
    report(not any(inst in (instance, orbit) for _, inst, _ in rendered),
           "the lobby never submits the match's cached model")
    run.query()
    _, lobby_mark, _ = run.answer("reticle_on_other")
    _, calls, rendered = draw(run, weapon, W1)
    report(any(op == "add" and inst == lobby_mark for op, inst, _ in rendered)
           and run.byte(lobby_mark + 0x114) == 0,
           "the character's painted model shows the mark in the lobby world pass")
    # Keep the lobby scene alive across two trips to a match. Both want
    # the very same shape. Only the match model can leave on disconnect.
    for visit in range(2):
        run.u32(character + 0xD2B8, 0)
        run.shim("on_character", character)
        _, held, _ = fitted(built, (AK, EOTECH, 0, 0), run)
        _, _, rendered = draw(run, held, W2)
        report([(op, inst) for op, inst, _ in rendered if inst in (instance, lobby_mark)] == [("add", instance)]
               and run.byte(lobby_mark + 0x10D) == 1, f"match {visit + 1} adds its own mark alongside the lobby")
        run.u32(character + 0xD2B8, player)
        run.shim("on_character", character)
        _, _, rendered = draw(run, weapon, W1)
        report([(op, inst) for op, inst, _ in rendered if inst in (instance, lobby_mark)] == [("update", lobby_mark)],
               "returning to the lobby moves its existing mark without adding another")
        run.rendered = []
        run.hidden(held)
        report([(op, inst) for op, inst, _ in run.rendered if inst in (instance, lobby_mark)] == [("remove", instance)]
               and run.byte(lobby_mark + 0x10D) == 1, "disconnect removes just the match mark")
    run.u32(character + 0xD2B8, 0)
    run.shim("on_character", character)
    _, _, rendered = draw(run, weapon, W1)
    report(any(op == "remove" and inst == lobby_mark for op, inst, _ in rendered),
           "the held mark leaves with its character")

    made = fitted(built, (AK, PSO1, 0, 0))
    if made is None:
        report(False, "the PSO-1 on the AK-74M: the cook or its callback did not reach its sites")
    else:
        # an optic whose eye is its own locator (no plane): the reticle at that locator, in its axes
        run, weapon, _ = made
        run.dispatch(message([], scopes=(PSO1,)))
        draw(run, weapon, W1)
        run.query()
        holder, instance, _ = run.answer()
        stopped, calls, rendered = draw(run, weapon, W1)
        ours = [at for _, inst, at in rendered if inst == instance]
        case = cases[(AK, PSO1, 0, 0)]
        optic, (_, eye) = case["optic"][1], case["eye"]["optic"]
        # the eye on its bone is the table's locator L after a half turn about y on the optic's
        # frame (Placement::child): L = eye x optic^-1 x H; the reticle stands at L's origin
        local = A.multiply(eye, inverse(optic))
        half = [-1, 0, 0, 0, 0, 1, 0, 0, 0, 0, -1, 0, 0, 0, 0, 1]
        origin = A.multiply(local, half)[12:15]
        if ours:
            got = A.multiply(ours[0], inverse(W1))
            report(A.close(got[0:11], local[0:11], 1e-4) and A.close(got[12:15], origin, 1e-4),
                   "the PSO-1 (its own eye): the reticle at its locator's origin, in the eye's axes")
        else:
            report(False, "the PSO-1 (its own eye): no reticle drawn")

        made = fitted(built, (AK, EOTECH, 0, 0))
        run, weapon, _ = made
        run.dispatch(message([], scopes=(PSO1,)))
        stopped, calls, rendered = draw(run, weapon, W1)
        run.query()
        report(calls == [] and run.queries == [], "a scope the table has no lists for: nothing drawn, nothing asked")

    print("one owned collimator on two painted weapons")
    # Use two sample table rows as the painted bodies. Their render keys
    # differ from the inventory IDs while the scope item stays the same.
    run, first, _ = fitted(built, (AK, EOTECH, 0, 0))
    _, other, _ = fitted(built, (820, EOTECH, 0, 1438), run)
    world = run.u32(first + 0x180C)
    run.u32(other + 0x180C, world)
    run.game = run.u32(world + 0x9C)
    run.connect(first)
    body = profile(run, run.player, first, 101, EOTECH, 0xA703000000000000 | AK)
    equip(run, run.player, other, 102, EOTECH, 0xA703000000000000 | 820, 10, 1)
    run.dispatch(message([(80, (1, 0, 0, 6)), (SCOPE_ITEM, (0, 1, 1, 9))]))
    run.u32(run.player + 0x128, first)
    draw(run, first, W1)
    run.query()
    _, mark, _ = run.answer()
    _, calls, _ = draw(run, first, W1)
    report(any(c[0] == "set" and c[-1] == (0., intensity(9), 0., 1.) for c in calls),
           "the painted primary shows the fitted copy's green dot instead of the default red")
    run.hidden(first)
    run.u32(run.player + 0x128, other)
    _, _, rendered = draw(run, other, W2)
    report(any(op == "add" and inst == mark for op, inst, _ in rendered), "the second slot shows the shared dot")
    run.key(0x3F, action=0x5F)
    _, calls, _ = draw(run, other, W2)
    report(any(c[0] == "set" and c[-1] == (0., intensity(10), 0., 1.) for c in calls),
           "the shared copy remains editable on the other painted weapon")
    run.hidden(other)
    run.u32(run.player + 0x128, first)
    run.emu.mem_write(body + 0x57, bytes([2]))
    run.u32(body + 0x98 + 0x704 + 7 * 4, 0)
    run.emu.mem_write(run.player + 0x115, bytes([1]))
    _, calls, rendered = draw(run, first, W1)
    report(not calls and any(op == "add" and inst == mark for op, inst, _ in rendered),
           "the same copy in the next kit retains the edit through the switch")
    run.key(0x3F, action=0x5E)
    _, calls, _ = draw(run, first, W1)
    report(any(c[0] == "set" and c[-1] == (intensity(10), 0., 0., 1.) for c in calls),
           "the next kit accepts a colour change and keeps the edited brightness")
    run.u32(body + 0x98 + 0x704 + 7 * 4, 1)
    _, calls, _ = draw(run, first, W1)
    run.key(0x3F, action=0x5E)
    _, more, _ = draw(run, first, W1)
    report(any(c[0] == "set" and c[-1] == (intensity(6), 0., 0., 1.) for c in calls) and not more,
           "a different weapon in the profile slot still cannot select or edit a copy")

    print("second sight, temporary input and match exit")
    run = Run(built)
    key = (S.HK416, 0, 0, 0, S.DPPRO, 1)
    run.dictionary([(S.DPPRO, (0.8, 0.5))], [(S.HK416, (1.0, 0.5))])
    weapon, gun, _, _, _ = run.fitted(cases[key], key)
    run.time(S.T - 20, 50_000)
    run.emu.mem_write(run.player + 0x116, bytes([1]))
    client = run.connect(weapon)
    profile(run, run.player, weapon, S.HK416, EOTECH, 0xA883000000000000 | (S.DPPRO << 36))
    run.dispatch(message([(80, (1, 0, 0, 6)), (SCOPE_ITEM, (0, 1, 1, 6))],
                         scopes=(S.DPPRO, EOTECH), seconds=[(53, SCOPE_ITEM)]))
    run.draw(weapon, S.WORLD, S.BONES)
    run.press(S.T)
    run.tick(weapon, S.T + 500)
    run.time(S.T + 500, 50_500)
    run.draw(weapon, S.WORLD, S.BONES)
    run.query()
    report(run.queries == [[("weapons/reticles_069/dot", 15)]], "the second sight requests its mark at the hip")
    _, instance, _ = run.answer("reticle_on_second")
    run.draw(weapon, S.WORLD, S.BONES)
    report(any(op == "add" and inst == instance for op, inst, _ in run.rendered)
           and run.post_draws(instance), "the second sight's dot is visible at the hip")
    run.calls = []
    run.key(0xC7, action=0x5E)
    run.draw(weapon, S.WORLD, S.BONES)
    report(any(c[0] == "set" and c[-1] == (intensity(6), 0.0, 0.0, 1.0) for c in run.calls),
           "the selected sight changes to red at the hip")
    run.key(0xC7, action=0x5E)
    run.draw(weapon, S.WORLD, S.BONES)
    run.calls = []
    run.put_floats(weapon + 0x5FC, [1.0])
    run.draw(weapon, S.WORLD, S.BONES)
    run.query()
    report(len(run.queries) == 1 and not any(c[0] == "set" for c in run.calls)
           and any(inst == instance and op == "update" for op, inst, _ in run.rendered),
           "aiming uses the same dot and keeps the hip colour")
    report(all(run.key(0xC7, kind=k, action=0x5E) is None for k in (2, 3))
           and run.key(0xC7, action=2) is None and run.key(0xC7) is None,
           "up, hold, unbound and unrelated actions leave the choice alone")
    run.u32(client, 0x9FF344)
    report(run.key(0xC7, action=0x5E) is None, "no edits in a replay")
    run.u32(client, 0x9FFB14)
    run.u32(run.player + 0x128, 0)
    report(run.key(0xC7, action=0x5E) is None, "no edits after switching away")
    run.u32(run.player + 0x128, weapon)
    report(run.key(0xD1) is None, "unbound Page Down leaves the reticle alone")
    for action in (0x61, 0x5D, 0x5E, 0x5C):
        report(run.key(0x3F, action=action) is None, f"action {action:#x} on F5 sends no lobby edit")
        run.draw(weapon, S.WORLD, S.BONES)
    report(any(c[0] == "set" and c[-1] == (intensity(6), 0.0, 0.0, 1.0) for c in run.calls),
           "the local changes cycle to the red dot")
    for action, levels in [(0x5F, range(7, 11)), (0x60, range(9, -1, -1))]:
        for level in levels:
            run.calls = []
            assert run.key(0x3F, action=action) is None
            run.draw(weapon, S.WORLD, S.BONES)
            report(any(c[0] == "set" and c[-1] == (intensity(level), 0.0, 0.0, 1.0) for c in run.calls),
                   f"rebound brightness action {action:#x} sets level {level} locally")
        run.calls = []
        assert run.key(0x3F, action=action) is None
        run.draw(weapon, S.WORLD, S.BONES)
        report(not any(c[0] == "set" for c in run.calls), f"brightness stops at {levels[-1]}")
    run.hidden(weapon)
    run.u32(run.player + 0x128, 0)
    run.dispatch(message([(80, (1, 0, 0, 6)), (SCOPE_ITEM, (0, 1, 1, 6))],
                         scopes=(S.DPPRO, EOTECH), seconds=[(53, SCOPE_ITEM)]))
    run.u32(run.player + 0x128, weapon)
    run.calls = []
    run.draw(weapon, S.WORLD, S.BONES)
    report(any(op == "add" and inst == instance for op, inst, _ in run.rendered)
           and not any(c[0] == "set" for c in run.calls), "shown again after a refresh: the match edit remains")
    for handler in ("on_match_close", "on_return"):
        run.shim(handler)
        run.calls = []
        run.draw(weapon, S.WORLD, S.BONES)
        report(any(c[0] == "set" and c[-1] == (0.0, intensity(6), 0.0, 1.0) for c in run.calls),
               f"{handler} restores the lobby green at 6")
        assert run.key(0x3F, action=0x5F) is None
        run.draw(weapon, S.WORLD, S.BONES)
    run.emu.mem_write(gun + 0x114, bytes([0]))
    run.draw(weapon, S.WORLD, S.BONES)
    report(run.key(0xC7, action=0x5E) is None and any(op == "remove" and inst == instance for op, inst, _ in run.rendered),
           "out of first person: the foreground mark and its input leave")
    run.query()
    run.emu.mem_write(gun + 0x114, bytes([1]))
    run.draw(weapon, S.WORLD, S.BONES)
    _, side_world, _ = run.answer("reticle_on_other")
    run.draw(weapon, S.WORLD, S.BONES)
    report(run.post_draws(instance) and not any(inst == side_world for _, inst, _ in run.rendered),
           "a late third-person load leaves the foreground second sight alone")
    run.emu.mem_write(gun + 0x114, bytes([0]))
    run.draw(weapon, S.WORLD, S.BONES)
    report(any(op == "add" and inst == side_world for op, inst, _ in run.rendered)
           and not run.post_draws(side_world), "the second sight also has a world mark")
    run.rendered = []
    run.hidden(weapon)
    report(any(op == "remove" and inst == side_world for op, inst, _ in run.rendered),
           "hiding the weapon in third person removes its mark")

    made = fitted(original, (AK, EOTECH, 0, 0))
    if made is None:
        report(False, "the original: the cook or its callback did not run")
    else:
        run, weapon, _ = made
        stopped, calls, rendered = draw(run, weapon, W1)
        draw(run, weapon, W1)
        report(stopped == A.DRAW_END and run.calls == [] and run.queries == [], "the original: no call of the three, no query")

    print("FAILED" if failed else "all ok")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
