#!/usr/bin/env python3
"""Nothing of the game's is called while a lock of ours is held (rust/patches/src/vostok/sync.rs).

    python check_lock_calls_026g.py [<anything>]

A lock taken again on its own thread panics, and the game comes back into our code from inside its own functions: a
resource query calls its callback in the same call for what the game has at hand. The rule is to copy or take out, let
the lock go, and then call. This reads the patches' sources and follows every call made under a lock (in the closure of
`with`, or of a function that runs its closure under one) to the engine library's functions; imports do not count,
but for those that send window messages. It

1. fails on every way from under a lock to a resource query, with no exception;
2. fails on any other call of the engine's under a lock that KNOWN has not. KNOWN lists what stood on 26 December 2026
   in patches of ordinary matches: calls that have not been seen to come back into ours. It only shrinks.

It goes by names, not types: a call that several functions answer to counts only when each of them reaches the engine,
so it can miss one. A method call with empty brackets is of none of them if each takes something beside `self`: a view's
field (`object.light()`) is not the registry's `light(&self, light, event)`. What it cannot see at all: an engine reference let go (a Drop) under a lock.
"""
import collections
import functools
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
QUERY = re.compile(r"engine_query_(one|resources)$")
WINDOW = re.compile(r"window|send_message|peek_message|dispatch|cursor|capture|activate|focus|foreground")
# a method of the standard library's by its name, whatever of ours is also called so
STD = frozenset("""new len get get_mut iter iter_mut map and_then ok_or take replace set is_some is_none is_ok is_err
unwrap_or unwrap_or_default unwrap_or_else filter find position zip enumerate copied cloned clone from into try_from
try_into min max next last first push pop insert remove clear extend contains any all count sum fold rev skip step_by
chain flat_map flatten collect sqrt abs load store fetch_add swap compare_exchange is_empty as_ref as_mut to_bytes
starts_with split_once strip_prefix parse write write_str default eq cmp with with_current""".split())
CALL = re.compile(r"((?:[A-Za-z_]\w*::)*)(\.?)\b([a-z_]\w*)\s*(?:::<[^>]*>)?\s*\(")
ENGINE = re.compile(r"\b(engine_\w+)\s*\)?\s*\(")
SELF = re.compile(r"\(\s*(&\s*('\w+\s*)?)?(mut\s+)?self\b")
SELF_ALONE = re.compile(SELF.pattern + r"\s*(:[^,()]*)?,?\s*\)")

KNOWN = (
    (1, 'artefact_hunt.rs HUNT: ground_of() -> ground_under>ray_test>engine_ray_test; level_along() -> ray_test>engine_ray_test'),
    (1, 'artefact_hunt.rs with_rule(): .field() -> engine_write_u32'),
    (1, 'artefact_hunt.rs with_rule(): .set_respawns() -> engine_blackboard_set_bool'),
    (2, 'artefact_hunt.rs with_rule(): ground_of() -> ground_under>ray_test>engine_ray_test'),
    (1, 'artefact_sense.rs FAR_SOUND: .play_sound_at() -> engine_world_play_sound'),
    (1, 'artefact_sense.rs step(): .play_sound_at() -> engine_world_play_sound'),
    (1, 'catch_battery.rs CATCH: ground_of() -> ground_under>ray_test>engine_ray_test; in_view() -> level_along>ray_test>engine_ray_test'),
    (1, 'catch_battery.rs with_rule(): tick_of() -> ground_of>ground_under>ray_test>engine_ray_test'),
    (1, 'collision_view.rs STATE: match_shown() -> engine_world'),
    (1, 'hud_options.rs TASKBAR: .mark_fullscreen() -> engine_taskbar_mark_fullscreen_window; Taskbar::make() -> engine_taskbar_hr_init'),
    (1, 'hud_options/render_size.rs OWNER: DepthTarget::make() -> engine_create_render_target'),
    (1, 'hud_options/render_size.rs OWNER: render_size::enter() -> engine_set_viewports'),
    (1, 'hud_options/render_size.rs OWNER: render_size::leave() -> engine_set_viewports'),
    (1, 'lamps.rs RING: .play_sound_at() -> engine_world_play_sound'),
    (2, 'lamps.rs with_physics(): .surface_break_effects() -> on>engine_material_pair'),
    (1, 'model_sort.rs SCRATCH: .sort() -> sorted>keyed>keys>engine_shader_lod_index'),
    (1, 'module_report.rs step(): Windows::look() -> windows_over>engine_get_ancestor'),
    (1, 'music.rs MUSIC: .on() -> listen>engine_subscribe_event_channel'),
    (1, 'ragdoll.rs STATE: step() -> trace_line>open>engine_user_data_directory'),
    (1, 'range_desk/showcase.rs COPY: .draw() -> show>to>place_lying>engine_weapon_locator'),
    (1, 'raw_mouse.rs MOUSE: .hold() -> front>engine_get_foreground_window'),
    (1, 'raw_mouse.rs MOUSE: .keep() -> confine>engine_clip_cursor'),
    (4, 'reticle/draw.rs RETICLES: run() -> emit>engine_set_model_material_parameter'),
    (1, 'texture_pool.rs LOBBY_SLOTS: .pop_free() -> engine_d3d_resource_release'),
    (1, 'vostok/attachments.rs FITTED: .lie() -> engine_weapon_locator; engine_weapon_locator'),
    (2, 'vostok/attachments.rs FITTED: engine_weapon_locator'),
    (1, 'vostok/carry_runtime.rs with_model(): .present() -> engine_add_model; HeldShape::for_model() -> engine_static_model_bounds'),
    (1, 'vostok/drug.rs STOPPING: engine_drug_activity_link; engine_medkit_set_active; medical::course() -> engine_apply_modifier'),
    (1, 'vostok/executable.rs ACTIVE: .executable() -> carry>engine_append_packet_bytes'),
    (1, 'vostok/executable.rs ACTIVE: Blocks::now() -> modules>engine_create_toolhelp32_snapshot; Uploads::start() -> open>engine_get_module_file_name_w'),
    (1, 'vostok/file_check.rs ACTIVE: start() -> engine_create_thread'),
    (1, 'vostok/flamethrower.rs ASSETS: .move_particle() -> engine_update_particle_system; .play_particle() -> engine_play_particle_system; .stop_particle() -> engine_remove_particle_system; engine_scene_add_light; engine_scene_remove_light'),
    (2, 'vostok/gun_cook.rs TABLE: .to() -> place_lying>engine_weapon_locator'),
    (1, 'vostok/gun_cook.rs cook(): ProfileCopy::desk() -> engine_item_record_construct'),
    (1, 'vostok/gun_cook.rs cook(): ProfileCopy::pocket() -> engine_item_record_construct'),
    (1, 'vostok/loop_audio.rs ASSETS: emit_voice() -> engine_emit_point_sound; nested MANAGER; update_voice() -> engine_proxy_set_position'),
    (1, 'vostok/loop_audio.rs MANAGER: emit_voice() -> engine_emit_point_sound; update_voice() -> engine_proxy_set_position'),
    (1, 'vostok/medical.rs HEART: super::sound::play_once() -> engine_emit_hud_sound'),
    (1, 'vostok/modules.rs FILES: windows_over() -> engine_get_ancestor'),
    (1, 'vostok/part_sets.rs SETS: room() -> engine_malloc'),
    (5, 'vostok/project.rs state: .callback() -> drive>engine_ambient_light_insert'),
    (2, 'vostok/project.rs state: .unbind() -> detach>drive>engine_ambient_light_insert'),
    (1, 'vostok/projectiles.rs ASSETS: .play_sound_at() -> engine_world_play_sound'),
    (1, 'weapon_pickup.rs update_placed(): crate::arms_race::running() -> playing>of_match>match_core>engine_world'),
)


def blank(text):
    return re.sub(r"[^\n]", " ", text)


def code_of(source):
    """The source with its comments, texts and test modules blanked: every line stays where it was."""
    token = re.compile(r'//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|' + r"'(?:\\.[^']*|[^'\\])'", re.S)
    code = token.sub(lambda m: blank(m[0]), source)
    while test := re.search(r"#\[cfg\(test\)\]\s*mod \w+\s*\{", code):
        end = closing(code, test.end() - 1)
        code = code[:test.start()] + blank(code[test.start():end + 1]) + code[end + 1:]
    return code


def closing(code, at):
    """Where the bracket that opens at `at` closes."""
    opener, depth = code[at], 0
    closer = {"(": ")", "{": "}", "[": "]"}[opener]
    for found in re.finditer(f"[{re.escape(opener + closer)}]", code[at:]):
        depth += 1 if found[0] == opener else -1
        if not depth:
            return at + found.start()
    raise ValueError(f"no end of the {opener} at {at}")


class Function:
    def __init__(self, file, name, head, body):
        self.file, self.name, self.head, self.body = file, name, head, body
        self.method = bool(SELF.search(head))
        self.self_alone = bool(SELF_ALONE.search(head))


def functions_of(file, code):
    for found in re.finditer(r"\bfn\s+(\w+)", code):
        at = found.end()
        while at < len(code) and code[at] not in "{;":
            at = closing(code, at) + 1 if code[at] in "([" else at + 1
        if at < len(code) and code[at] == "{":
            yield Function(file, found[1], code[found.start():at], code[at:closing(code, at) + 1])


class Sources:
    def __init__(self, texts):
        self.code = {file: code_of(text) for file, text in texts.items()}
        self.functions = [f for file, code in self.code.items() for f in functions_of(file, code)]
        self.named = collections.defaultdict(list)
        for function in self.functions:
            self.named[function.name].append(function)
        self.locks = {name for code in self.code.values()
                      for name in re.findall(r"\b(\w+)\s*:\s*\[?\s*(?:\w+::)*(?:Yielding)?Lock<", code)}
        held = r"\b(?:%s)\b\s*(?:\[[^\]]*\]\s*)?\.\s*with(?:_current)?\s*\(" % "|".join(self.locks or {"$^"})
        self.held = re.compile(held)
        self.takes = re.compile(r"\b(%s)\b\s*(?:\[[^\]]*\]\s*)?\.\s*(?:with_current|with|replace)\b" % "|".join(self.locks or {"$^"}))
        # functions that run a closure they are given under a lock
        self.wrappers = {f.name for f in self.functions
                         if re.search(r"Fn(Once|Mut)?\s*\(", f.head) and self.held.search(f.body)} - {"with", "with_current"}

    def answering(self, file, call):
        """The functions that a call (a CALL match) in `file` can be of."""
        empty = call.string[call.end():].lstrip().startswith(")")
        return self.named_so(file, *call.groups(), empty)

    @functools.lru_cache(maxsize=None)
    def named_so(self, file, qualified, dot, name, empty):
        if name in STD:
            return ()
        found = [f for f in self.named.get(name, ()) if f.method or not dot]
        if not dot:
            found = [f for f in found if qualified or not f.method]
        where = [part for part in qualified.split("::") if part not in ("", "crate", "super", "self", "Self")]
        if where and where[-1][0].isupper():
            found = [f for f in found if re.search(r"impl[^{\n]*\b%s\b" % where[-1], self.code[f.file])]
        elif where:
            found = [f for f in found if re.search(rf"(^|/){where[-1]}(\.rs$|/)", f.file)]
        elif own := [f for f in found if f.file == file]:
            found = own
        elif not dot and len(found) > 1:
            found = []
        if dot and empty and not any(f.self_alone for f in found):
            return ()
        return tuple(found)

    def ways(self, counts):
        """{function: the way from it to an engine function that `counts` takes}."""
        way = {}
        for function in self.functions:
            if direct := sorted(filter(counts, ENGINE.findall(function.body))):
                way[function] = direct[0]
        grew = True
        while grew:
            grew = False
            for function in self.functions:
                if function in way:
                    continue
                for call in CALL.finditer(function.body):
                    answering = self.answering(function.file, call)
                    if answering and all(f in way and f is not function for f in answering):
                        way[function] = f"{call[3]}>{way[answering[0]]}"
                        grew = True
                        break
        return way

    def under_locks(self):
        """(file, line, lock or wrapper, what stands between its brackets) of every run under a lock."""
        wrapped = re.compile(r"(?<!fn )\b(%s)\s*\(" % "|".join(self.wrappers)) if self.wrappers else None
        for file, code in self.code.items():
            runs = [(self.takes.search(found[0])[1], found) for found in self.held.finditer(code)]
            runs += [(f"{found[1]}()", found) for found in (wrapped.finditer(code) if wrapped else ())]
            for lock, found in runs:
                opening = found.end() - 1
                yield file, code.count("\n", 0, found.start()) + 1, lock, code[opening:closing(code, opening) + 1]

    def findings(self, counts, nested):
        """[(line, finding)]: the calls under a lock that reach the engine; with `nested`, a second lock too."""
        way, found = self.ways(counts), []
        for file, line, lock, inside in self.under_locks():
            hits = set(filter(counts, ENGINE.findall(inside)))
            for call in CALL.finditer(inside):
                answering = self.answering(file, call)
                if answering and all(f in way for f in answering):
                    hits.add(f"{''.join(call.groups()[:3])}() -> {way[answering[0]]}")
            if nested:
                hits.update(f"nested {name}" for name in self.takes.findall(inside))
            if hits:
                found.append((line, f"{file} {lock}: " + "; ".join(sorted(hits))))
        return found


PLANTED = """
static HELD: Lock<u32> = Lock::new(0);
fn asks() { unsafe { (raw::engine_query_one)(1) } }
fn looks() { asks() }
fn hook(thread: &Thread) { HELD.with(thread, |held| looks()); looks(); }
impl Owner {
    fn probe(&self, at: u32) { asks() }
    fn light(&self, at: u32) { asks() }
    fn flush(&self) { asks() }
    fn bind(&self, thread: &Thread, object: Object) {
        HELD.with(thread, |held| object.light() + object.probe());
        HELD.with(thread, |held| self.light(1));
        HELD.with(thread, |held| self.flush());
    }
}
"""


def main():
    planted = Sources({"planted.rs": PLANTED}).findings(QUERY.match, False)
    assert planted == [(5, "planted.rs HELD: looks() -> asks>engine_query_one"),
                       (12, "planted.rs HELD: .light() -> asks>engine_query_one"),
                       (13, "planted.rs HELD: .flush() -> asks>engine_query_one")], planted
    root = HERE / "rust/patches/src"
    sources = Sources({path.relative_to(root).as_posix(): path.read_text(encoding="utf-8")
                       for path in sorted(root.rglob("*.rs"))
                       if path.name not in ("tests.rs", "sync.rs") and "tests" not in path.parts})
    rows = (line.split("\t") for line in (HERE / "engine_026g.tsv").read_text(encoding="utf-8").splitlines())
    imports = {cells[0] for cells in rows if len(cells) > 4 and cells[4] == "import"}
    failed = 0
    for line, finding in sources.findings(QUERY.match, False):
        print(f"FAIL: a resource query under a lock, line {line}: {finding}")
        failed += 1
    left = collections.Counter({finding: count for count, finding in KNOWN})
    every = sources.findings(lambda name: name != "engine_write_float3"
                             and (name not in imports or bool(WINDOW.search(name))), True)
    for line, finding in every:
        if left[finding]:
            left[finding] -= 1
        else:
            print(f"FAIL: under a lock the game is called or a second lock taken, line {line}: {finding}")
            failed += 1
    for finding, count in (+left).items():
        print(f"note: no longer there, take it out of KNOWN ({count}): {finding}")
    if "--known" in sys.argv:
        for finding, count in sorted(collections.Counter(finding for _, finding in every).items()):
            print(f"    ({count}, {finding!r}),")
    if failed:
        sys.exit(f"{failed} FAILED")
    print(f"ok: no resource query under a lock, and no call of the engine's there but the {len(every)} known")


if __name__ == "__main__":
    main()
