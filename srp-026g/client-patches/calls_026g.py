"""Rows of calls into the original exe and into a built one, on this machine's CPU, and all they leave compared, bit for
bit: what a check of a ported part is made of. The check says what a row of calls is (Program, from random numbers), which
words of what it leaves are an exe's own (Check), and hands both to `main`; then

- every row gives the same in both exes: what the calls answer, and the memory they leave, dumped wherever the row asks;
- the check itself is checked: each sum, product and branch of the original's code that was ported (`ported`) is made
  another one, one at a time, and the share of them that the rows tell from the original must not fall.

A word the original left as it was is not compared: nobody can have read it."""
import argparse
import random
import re
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor
from dataclasses import dataclass, field, replace
from pathlib import Path

import native_run_026g as native
import patch_026g as patch

#: the program that makes the calls, what a check adds to it, a row of calls, and the memory their exe takes
DATA, EXTRA, FRAME, ROOM, ROOM_SIZE = 0x50000000, 0x50001000, 0x50003000, 0x50050000, 0x80000
#: the things of a row come last: what is far behind one of them (a controller has its last numbers 2C788h behind its first) is
#: nothing, and before the memory their exe takes
OPS, OP_SIZE, LEFT_SIZE, THINGS_SIZE = 320, 0x60, 0x9000, 0xC000
LEFT = OPS * OP_SIZE
THINGS = LEFT + LEFT_SIZE
FRAME_SIZE = THINGS + THINGS_SIZE
BEYOND = ROOM + ROOM_SIZE
ARGS, RESULT, RESULT_FLOAT = 11, 0x50, 0x54
#: the import slots of GetCurrentThreadId, CreateFileA, GetEnvironmentVariableA, GetCurrentProcessId, QueryPerformanceCounter and
#: QueryPerformanceFrequency: a patch's line for the log finds no file to go to, no switch is set, and the clock stands still
THREAD_ID, CREATE_FILE, ENVIRONMENT, PROCESS_ID, COUNTER, FREQUENCY = 0x870118, 0x870048, 0x8701B4, 0x8701B8, 0x870158, 0x870150
#: what an op does: calls; calls what answers with a float on the x87's stack; copies words; copies them from where a
#: pointer leads, or a pointer in what it leads to; takes memory; writes a word
CALL, ASK, COPY, COPY_AT, COPY_AT_AT, TAKE, WRITE = 1, 2, 3, 4, 5, 6, 7
#: what a word is left at that nobody wrote
UNTOUCHED = 0xABABABAB
#: what an answer is: a word, or a byte
WORD, BYTE = "a word", "a byte"


def f32(*values):
    return struct.pack(f"<{len(values)}f", *values)


class Thing(bytearray):
    """An object of the game: its size, and what stands where in it."""

    def __init__(self, size, **at):
        super().__init__(size)
        self.has(**at)

    def has(self, **at):
        for where, value in at.items():
            what = value if isinstance(value, (bytes, bytearray)) else f32(value) if isinstance(value, float) else struct.pack("<I", value)
            where = int(where[1:], 16)
            self[where:where + len(what)] = what


def as_float(word):
    return struct.unpack("<f", struct.pack("<I", word))[0]


def code(setup, extra):
    return f"""
bits 32
org {DATA}
frame equ {FRAME}
    push ebp
    push ebx
    push esi
    push edi
    mov dword [top], {ROOM}
    mov dword [{THREAD_ID:#x}], thread
    mov dword [{CREATE_FILE:#x}], no_file
    mov dword [{ENVIRONMENT:#x}], not_set
    mov dword [{PROCESS_ID:#x}], thread
    mov dword [{COUNTER:#x}], stands_still
    mov dword [{FREQUENCY:#x}], stands_still
{setup}
    mov ebp, frame
.op:
    mov eax, [ebp]
    jmp [.does + eax * 4]
align 4
.does: dd .done, .call, .ask, .copy, .copy_at, .copy_at_at, .room, .write
.room:
    mov ecx, [ebp + 12]
    call bump
    mov [ebp + {RESULT}], eax
    jmp .next
.write:
    mov eax, [ebp + 8]
    mov ecx, [ebp + 12]
    mov [eax], ecx
    jmp .next
.call:
    call called
    mov [ebp + {RESULT}], eax
    movss [ebp + {RESULT_FLOAT}], xmm0
    jmp .next
.ask:
    call called
    fstp dword [ebp + {RESULT}]
    jmp .next
.copy_at_at:                            ; from [[eax] + edx]
    mov esi, [ebp + 8]
    mov esi, [esi]
    add esi, [ebp + 16]
    mov esi, [esi]
    jmp .copies
.copy_at:                               ; from [eax]
    mov esi, [ebp + 8]
    mov esi, [esi]
    jmp .copies
.copy:                                  ; ecx words from esi to edi
    mov esi, [ebp + 20]
.copies:
    mov ecx, [ebp + 12]
    mov edi, [ebp + 24]
    rep movsd
.next:
    add ebp, {OP_SIZE}
    jmp .op
.done:
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret
called:
    mov [stack], esp
    mov ecx, [ebp + 32]
.push:
    dec ecx
    js .go
    push dword [ebp + 36 + ecx * 4]
    jmp .push
.go:
    movss xmm2, [ebp + 28]
    mov eax, [ebp + 8]
    mov ecx, [ebp + 12]
    mov edx, [ebp + 16]
    mov esi, [ebp + 20]
    mov edi, [ebp + 24]
    call [ebp + 4]
    mov esp, [stack]
    ret
take:                                   ; (bytes, alignment)
    mov ecx, [esp + 4]
bump:
    mov eax, [top]
    add ecx, 15
    and ecx, -16
    add ecx, eax
    cmp ecx, {ROOM + ROOM_SIZE}
    ja full
    mov [top], ecx
    push edi                            ; nobody wrote in it yet
    mov edi, eax
    push eax
    sub ecx, eax
    shr ecx, 2
    mov eax, {UNTOUCHED:#x}
    rep stosd
    pop eax
    pop edi
nothing:
    ret
full: ud2
thread:                                 ; which thread this is, our locks ask, and which process
    mov eax, 1
    ret
no_file:
    or eax, -1
    ret 28
not_set:
    xor eax, eax
    ret 12
stands_still:                           ; (where the time goes, in two words)
    mov eax, [esp + 4]
    mov dword [eax], 1
    mov dword [eax + 4], 0
    mov eax, 1
    ret 4
give:                                   ; what is freed is written over: nobody reads it any more
    mov eax, [esp + 4]
    test eax, eax
    jz nothing
    mov dword [eax], 0xDDDDDDDD
    mov dword [eax + 4], 0xDDDDDDDD
    ret
align 4
top: dd 0
stack: dd 0
times {EXTRA - DATA} - ($ - $$) db 0
{extra}
"""


class Program:
    """The calls of one case, and the things they are about. `most`: how much room these have, if not as in all others."""

    def __init__(self, what, most=None):
        self.what, self.ops, self.things, self.left, self.compared = what, [], b"", 0, []
        self.most = most or THINGS_SIZE
        assert FRAME + THINGS + self.most <= ROOM, self.most

    def put(self, made, size=0):
        """Room for a thing, with what it holds at first."""
        at = FRAME + THINGS + len(self.things)
        self.things += made + struct.pack("<I", UNTOUCHED) * (max(size - len(made), 0) // 4)
        self.things += b"\xAB" * (-len(self.things) % 16)
        assert len(self.things) <= self.most, len(self.things)
        return at

    def fill(self, at, made):
        """Writes in a thing that is there already: what leads to a later one."""
        at -= FRAME + THINGS
        assert 0 <= at and at + len(made) <= len(self.things)
        self.things = self.things[:at] + made + self.things[at + len(made):]

    def op(self, kind, fn=0, args=(), eax=0, ecx=0, edx=0, esi=0, edi=0, xmm2=0.0):
        assert len(self.ops) < OPS - 1 and len(args) <= ARGS, (len(self.ops), args)
        self.ops.append(struct.pack("<7IfI", kind, fn, eax, ecx, edx, esi, edi, xmm2, len(args))
                        + b"".join(struct.pack("<f" if isinstance(arg, float) else "<I", arg) for arg in args).ljust(4 * ARGS, b"\0")
                        + struct.pack("<I", UNTOUCHED) * ((OP_SIZE - RESULT) // 4))
        return FRAME + (len(self.ops) - 1) * OP_SIZE + RESULT

    def call(self, fn, *args, **held):
        return self.op(CALL, fn, args, **held)

    def write(self, at, word):
        self.op(WRITE, eax=at, ecx=word)

    def gives(self, result, what, of=WORD):
        """The call must answer this very thing."""
        self.compared.append((result - FRAME, 4, of, f"{what}'s answer"))

    def gives_float(self, result, what):
        """The same, of one that answers in XMM0."""
        self.gives(result + RESULT_FLOAT - RESULT, what)

    def ask(self, fn, what, **held):
        self.gives(self.op(ASK, fn, **held), what)

    def dump(self, of, what, size, kind=COPY, **source):
        """Keeps what a thing is now."""
        self.op(kind, ecx=size // 4, edi=FRAME + LEFT + self.left, **source)
        self.compared.append((LEFT + self.left, size, of, what))
        self.left += size
        assert self.left <= LEFT_SIZE

    def keep(self, of, what, at, size):
        """Compares a thing as the calls leave it. For one that was put no room is taken."""
        if FRAME + THINGS <= at and at + size <= FRAME + THINGS + self.most:
            self.compared.append((at - FRAME, size, of, what))
        else:
            self.dump(of, what, size, esi=at)

    def frame(self):
        made = b"".join(self.ops).ljust(LEFT, b"\0") + struct.pack("<I", UNTOUCHED) * (LEFT_SIZE // 4)
        return made + self.things.ljust(self.most, b"\0")


@dataclass
class Check:
    #: what a row of calls can be, (random.Random) -> Program, and how often
    kinds: tuple
    #: by what a dump is of, the words of it that are an exe's own
    own: dict
    #: the original's code that the built exe does without: each function's start and end
    ported: tuple
    #: a function of them, which the built exe must start with a jump to ours
    entry: int
    #: how many of the changes of `ported` are told, at least
    told: float
    #: those that change nothing, and why no row could tell them
    untold: frozenset = frozenset()
    #: how many more groups of rows than others a check needs to tell them, for what seldom comes together
    more_turned: int = 0
    #: whether branches and the x87's sums are changed too, or only the SSE's
    whole: bool = True
    #: bytes among words, by (what the dump is of, where in it)
    bytes: tuple = ()
    #: floats among them of which less than NOTHING is nothing: what the last bits of a sine leave of 1 less it
    faint: tuple = ()
    #: what the program does first, and what stands at EXTRA
    setup: str = ""
    extra: str = ""
    #: by what a dump is of, how far from the original's its floats may be, where the port is not to have its bits
    near: dict = field(default_factory=dict)
    #: the size of a dump's parts, if it is of several things (their words are named alike)
    parts: dict = field(default_factory=dict)
    #: what we ship of the original's code that was ported, where that is not the original's: (where, its bytes, ours)
    patched: tuple = ()
    #: bytes past the room for what the check lays out itself, at BEYOND on: their addresses are the same in both exes
    room: int = 0
    #: what both exes have otherwise: (address, bytes), as a call or an import that is answered at EXTRA
    both: tuple = ()
    #: the original does not come back from every row (native.Runner.each): those are counted and not compared, and the
    #: built exe must come back from each of them
    endless: bool = False

    def words(self, program, frame, other=None):
        """{(what, where in it): the word} of what is compared; `other`: only of what is not the same there."""
        out = {}
        for n, (at, size, of, what) in enumerate(program.compared):
            if other and frame[at:at + size] == other[at:at + size]:
                continue
            step, own = self.parts.get(of, size), self.own.get(of, ())
            for k in range(0, size, 4):
                if k % step not in own:
                    byte = of == BYTE or (of, k) in self.bytes
                    out[n, what, k], = struct.unpack_from("<B" if byte else "<I", frame, at + k)
                    if (of, k) in self.faint and abs(struct.unpack_from("<f", frame, at + k)[0]) < NOTHING:
                        out[n, what, k] = 0
        return out

    def difference(self, program, one, other):
        """The first word that differs: (what, where, the original's, the built one's)."""
        if all(one[at:at + size] == other[at:at + size] for at, size, _, _ in program.compared):
            return None
        ours = self.words(program, other, one)
        for (n, what, at), value in self.words(program, one, other).items():
            near = self.near.get(program.compared[n][2])
            # what is no number is not near anything
            if near and abs(as_float(value) - as_float(ours[n, what, at])) <= near:
                continue
            # an address in the memory each exe hands out is another in each
            if value not in (UNTOUCHED, ours[n, what, at]) \
                    and not all(ROOM <= v < ROOM + ROOM_SIZE for v in (value, ours[n, what, at])):
                return what, at, value, ours[n, what, at]
        return None

    def make(self, seed, group):
        rng = random.Random(f"{seed} {group}")
        made = assembled(code(self.setup, self.extra))
        assert len(made) <= FRAME - DATA, "the program is larger than its room"
        makers, shares = zip(*self.kinds)
        programs = [rng.choices(makers, shares)[0](rng) for _ in range(GROUP)]
        memory = made.ljust(ROOM + ROOM_SIZE + self.room - DATA, b"\0")
        return programs, native.Job(DATA, (), DATA, memory, FRAME, [p.frame() for p in programs])

    def given(self, exe, programs, job):
        """The job as an exe is to find it: a check whose things are of an exe's own making puts them in here."""
        return job

    def group(self, seed, group, original, built):
        """What a group of rows was of, and those that differ."""
        programs, job = self.make(seed, group)
        runner, lines, seen = native.Runner(), [], {}
        run = runner.each if self.endless else runner.run
        both = (run(exe, self.given(exe, programs, job)) for exe in (original, built))
        for n, (program, one, other) in enumerate(zip(programs, *both)):
            seen[program.what] = seen.get(program.what, 0) + 1
            if isinstance(other, native.Stopped):
                lines.append(f"  FAIL case {group}/{n}, {program.what}: the built exe: {other}")
                continue
            if isinstance(one, native.Stopped):
                seen[NO_RETURN] = seen.get(NO_RETURN, 0) + 1
                if not native.keeps(other[1], 0):
                    lines.append(f"  FAIL case {group}/{n}, {program.what}: the registers, where the original does not come back")
                continue
            (a, left_a), (b, left_b) = one, other
            found = self.difference(program, a, b)
            if not native.keeps(left_a, 0) or not native.keeps(left_b, 0):
                found = "the registers", 0, 0, 0
            if found:
                what, at, was, now = found
                lines.append(f"  FAIL case {group}/{n}, {program.what}: {what} +{at:X}h is {now:#x} ({as_float(now):.8g}), "
                             f"the original's {was:#x} ({as_float(was):.8g})")
        return seen, lines

    def exes(self, original, built):
        """Both, as the rows are to find them."""
        original, built = bytearray(original), bytearray(built)
        for va, was, now in self.patched:
            at = patch.file_offset(va)
            assert original[at:at + len(was)] == was and len(now) == len(was), f"{va:#x} is not what it was"
            original[at:at + len(now)] = now
        for va, code in self.both:
            at = next(raw + va - patch.IMAGE_BASE - rva for _, rva, _, raw, size, _ in patch.Headers(original).sections(original)
                      if rva <= va - patch.IMAGE_BASE < rva + size)
            assert original[at:at + len(code)] == built[at:at + len(code)], f"the built exe has {va:#x} otherwise"
            original[at:at + len(code)] = built[at:at + len(code)] = code
        return bytes(original), bytes(built)

    def turns(self, original):
        """(where, what stands there, what instead) of every sum, product and branch of `ported`."""
        out = []
        for start, end in self.ported:
            code = original[patch.file_offset(start):patch.file_offset(end)]
            if self.whole:
                places = instructions(code)
            else:
                places = [at for at in range(len(code) - 4) if code[at] == 0xF3 and code[at + 1] == 0x0F and code[at + 2] in SSE]
            quiet = {at for one in LETS_GO.finditer(code) for at in map(one.start, (1, 2, 3))}
            for at in places:
                was, now = turned(code[at:at + 4])
                if now and at not in quiet and start + at not in self.untold:
                    out.append((start + at, was, now))
        return out

    def tells(self, seed, original, some):
        """Which of `some` turns are told: those that one group of rows does not tell go on to the next."""
        out = []
        for group in (*TURN_GROUPS, *(f"turns again {n}" for n in range(self.more_turned))):
            some = [one for one in some if one[0] not in out]
            if some:
                out += self.told_by(self.make(seed, group), original, some)
        return out

    def told_by(self, made, original, some):
        programs, job = made
        job = self.given(original, programs, job)
        if self.endless:
            # only the rows the original comes back from; a turn that keeps it from one of them is told. In a quarter of the
            # time, so that no row is over the limit only because the machine is busy.
            back = [n for n, one in enumerate(native.Runner().each(original, job, NO_RETURN_LIMIT // 4))
                    if not isinstance(one, native.Stopped)]
            programs = [programs[n] for n in back]
            job = replace(job, frames=[job.frames[n] for n in back], limit=NO_RETURN_LIMIT)
        expected, out = native.Runner().run(original, job), []
        runner = native.Runner(TURN_SECONDS)
        for va, was, now in some:
            other, at = bytearray(original), patch.file_offset(va)
            assert other[at:at + len(was)] == was
            other[at:at + len(was)] = now
            try:
                got = runner.run(bytes(other), job)
            except RuntimeError:                                           # it ends in a fault, or never
                out.append(va)
                continue
            if any(self.difference(program, a, b) or not native.keeps(left, 0)
                   for program, (a, _), (b, left) in zip(programs, expected, got)):
                out.append(va)
        return out


GROUP, TURN_SECONDS, NOTHING = 500, 20, 1e-12
#: what the rows the original does not come back from are counted as, and how long a row may take, in microseconds
NO_RETURN, NO_RETURN_LIMIT = "rows the original never comes back from", 20_000
#: the groups of rows that turns are asked of, as many as it takes: some are told by one made-up row in two thousand
TURN_GROUPS = ("turns", "more turns", "still more turns", "the last turns", *(f"turns, once more {n}" for n in range(36)))
#: how the original lets a functor go: is there one, is it plain bytes, has it a manager. All that a case has are plain bytes, and
#: letting those go does nothing, so its three branches tell nothing whichever way they turn
LETS_GO = re.compile(rb"(?:\x85\xC0|\x3B[\xC0-\xC7])(\x74.|\x0F\x84....)\xA8\x01(\x75.|\x0F\x85....)\x83\xE0\xFE\x8B\x00"
                     rb"(?:\x85\xC0|\x3B[\xC0-\xC7])(\x74.)", re.S)
#: addss and subss, mulss and minss, divss and mulss
SSE = {0x58: 0x5C, 0x5C: 0x58, 0x59: 0x5D, 0x5E: 0x59}
#: the same of the x87: which of add, mul, com, comp, sub, subr, div, divr instead
X87 = {0: 4, 4: 0, 5: 4, 1: 0, 6: 1, 7: 1}


def turned(code):
    """An instruction's first bytes and what they are changed to, None for what is not changed."""
    if code[0] == 0xF3 and code[1] == 0x0F and code[2] in SSE:
        return code[:3], bytes((0xF3, 0x0F, SSE[code[2]]))
    if code[0] in (0xD8, 0xDC, 0xDE) and (code[1] >> 3 & 7) in X87 and not (code[0] == 0xDE and code[1] < 0xC0):
        return code[:2], bytes((code[0], code[1] & 0xC7 | X87[code[1] >> 3 & 7] << 3))
    if code[0] & 0xF0 == 0x70:
        return code[:1], bytes((code[0] ^ 1,))
    if code[0] == 0x0F and code[1] & 0xF0 == 0x80:
        return code[:2], bytes((0x0F, code[1] ^ 1))
    return code[:1], None


def instructions(code):
    """Where in `code` each instruction starts."""
    with tempfile.TemporaryDirectory(prefix="calls-") as folder:
        path = Path(folder, "code")
        path.write_bytes(code)
        lines = subprocess.run(["ndisasm", "-u", path], capture_output=True, text=True, check=True).stdout.splitlines()
    return [int(line[:8], 16) for line in lines if line[0] != " "]


def assembled(text):
    with tempfile.TemporaryDirectory(prefix="calls-") as folder:
        source, out = Path(folder, "code.asm"), Path(folder, "code.bin")
        source.write_text(text)
        subprocess.run(["nasm", "-w-all", "-f", "bin", "-o", out, source], check=True)
        return out.read_bytes()


def main(check, doc, seed, says, cases=20_000):
    """The check as a program: `says` is what is the original's when every row agrees."""
    parser = argparse.ArgumentParser(description=doc, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--cases", type=int, default=cases)
    parser.add_argument("--seed", type=int, default=seed)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section, late_join = (Path(p).read_bytes() for p in (patch.default_bin("section"), patch.late_join_bin()))
        built = bytes(patch.build(original, "section", section, None, late_join)[0])
    assert built[patch.file_offset(check.entry)] == 0xE9, f"the built exe has {check.entry:#x} as the original"
    original, built = check.exes(original, built)
    groups = range((args.cases + GROUP - 1) // GROUP)
    every = check.turns(original)
    with ProcessPoolExecutor(4) as pool:
        done = list(pool.map(check.group, *zip(*((args.seed, group, original, built) for group in groups))))
        parts = [every[n::8] for n in range(8)]
        found = {va for part in pool.map(check.tells, [args.seed] * 8, [original] * 8, parts) for va in part}
    seen, lines = {}, []
    for counts, failed in done:
        lines += failed
        for what, count in counts.items():
            seen[what] = seen.get(what, 0) + count
    print(", ".join(f"{count} of {what}" for what, count in sorted(seen.items())))
    print("\n".join(lines[:40]))
    share = len(found) / len(every)
    missed = [f"{va:X}" for va, _, _ in every if va not in found]
    print(f"{'' if share >= check.told else 'FAIL: only '}{len(found)} of {len(every)} {'sums, products and branches' if check.whole else 'sums and products'}"
          f" of the original's, turned one at a time, are told; not {', '.join(missed) or 'told: none'}")
    if lines or share < check.told:
        sys.exit(f"{len(lines)} cases differ" if lines else 1)
    print(f"ok: {says}, bit for bit" + "".join(f"; {of} within {bound:g}" for of, bound in check.near.items()))
