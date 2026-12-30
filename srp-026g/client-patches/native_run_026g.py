"""Runs one function of a 0.26g exe on many inputs on this machine's CPU: native_run_026g.c, built here. For the
checks that a Rust port of a native function gives the original's results: the exe's code runs as in the game (real
flushing of denormals, real x87), tens of thousands of calls a second in each exe, and its speed can be measured.
Needs an x86 Linux that runs 32-bit programs, and gcc."""
import resource
import shutil
import signal
import struct
import subprocess
import tempfile
import time
from dataclasses import dataclass, replace
from pathlib import Path

import gone_026g as gone

LEFT = struct.Struct("<9I")
#: the x87's and the SSE's modes of every engine thread (setup_floating_point_control, 0xFE5E0): 24-bit precision;
#: denormals are zero and flushed to zero
FPCW, MXCSR = 0x007F, 0x9FC0
#: what a call must leave: EBX, ESI, EDI and EBP as they were, an empty x87 in its mode, the MXCSR's modes
KEPT = (0xB0B0B0B0, 0x51515151, 0xD1D1D1D1, 0xEBEBEBEB)
#: how far from its place a function of the original's is there for a check, in every exe (Runner)
OWN = 0x54000000


def own_code(original):
    """The original's code, OWN away from its place: its address and its bytes. It calls itself, and has the data and the
    method tables of the exe that runs."""
    image = gone.Image(original)
    code = bytearray(original[image.text_raw:image.text_raw + image.text_size])
    for at in image.relocated:
        if image.in_text(at) and image.in_text(value := image.word(at)):
            struct.pack_into("<I", code, at - image.text, value + OWN)
    return struct.pack("<I", image.text + OWN) + code


@dataclass
class Job:
    """One function, its arguments and the memory it is called with."""
    entry: int
    args: tuple
    #: bytes mapped at `data`; each case's frame is written at `frame`, inside them
    data: int
    memory: bytes
    frame: int
    frames: list
    ecx: int = 0
    #: microseconds of the processor's one case may take, 0 for as long as it takes (Runner.each)
    limit: int = 0

    def bytes(self, repeats):
        size = len(self.frames[0])
        assert all(len(f) == size for f in self.frames) and len(self.args) <= 8
        args = tuple(self.args) + (0,) * (8 - len(self.args))
        # the header's order is struct job's
        head = struct.pack("<2I8I3I2I2I2II", self.entry, self.ecx, *args, len(self.args), MXCSR, FPCW, self.data,
                           len(self.memory), self.frame, size, len(self.frames), repeats, self.limit)
        return head + self.memory + b"".join(self.frames)


class Endless(RuntimeError):
    """A run that did not come back."""


class Stopped(RuntimeError):
    """A case that ended in a fault, or took longer than the job's limit (signal 26)."""

    def __init__(self, case, signal, eip, text):
        super().__init__(case, signal, eip, text)
        self.case, self.signal, self.eip = case, signal, eip

    def __str__(self):
        return self.args[-1]


def _spent():
    """Seconds of the processor's all the runs so far took."""
    used = resource.getrusage(resource.RUSAGE_CHILDREN)
    return used.ru_utime + used.ru_stime


#: a run that is killed leaves its folder in memory; nothing on this machine runs longer than this many seconds
STALE = 4 * 3600


def _sweep(parent):
    """Folders of runs that were killed before they could take theirs away: 12 GB of them filled the memory disk in an
    afternoon of checks, and every later run failed for want of room."""
    now = time.time()
    for folder in parent.glob("native-run-*"):
        try:
            if now - max(entry.stat().st_mtime for entry in (folder, *folder.iterdir())) > STALE:
                shutil.rmtree(folder, ignore_errors=True)
        except OSError:
            pass                                                           # another run's, taken away meanwhile


class Runner:
    """`original`: the exe whose code a check calls itself, at OWN from its place, for what a built exe no longer has: what
    the game calls stays at its place, where a function that is gone stops it. `stack`: where the exe's code has its stack,
    when the usual place is taken (a run under Valgrind)."""

    def __init__(self, seconds=600, original=None, stack=None):
        # of the processor's time: how busy the machine is says nothing of an exe
        self.seconds = seconds
        # in memory where there is such a place: every run writes an exe and all it leaves
        memory = Path("/dev/shm")
        _sweep(memory)
        self._folder = tempfile.TemporaryDirectory(prefix="native-run-", dir=memory if memory.is_dir() else None)
        self.folder = Path(self._folder.name)
        self.program, self.own = self.folder / "native_run", self.folder / "own"
        self.own.write_bytes(own_code(original) if original else bytes(4))
        subprocess.run(["gcc", "-m32", "-O2", "-Wall", "-ffreestanding", "-fno-stack-protector", "-fno-pie", "-no-pie",
                        "-mno-sse", "-mno-mmx", "-mno-80387", "-nostdlib", "-static", "-Wl,-Ttext-segment=0x60000000",
                        "-Wl,-z,noexecstack", *([f"-DSTACK_AT={stack:#x}"] if stack else []), "-o", self.program,
                        Path(__file__).with_suffix(".c")], check=True)

    def _run(self, exe, job, repeats):
        image, request, answers = (self.folder / name for name in ("exe", "job", "answers"))
        image.write_bytes(exe)
        request.write_bytes(job.bytes(repeats))
        before = _spent()
        done = subprocess.run([self.program, image, request, self.own, answers], capture_output=True, text=True,
                              preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_CPU, (self.seconds, self.seconds)))
        if done.returncode == -signal.SIGKILL:
            # the limit counts in ticks, and comes a little early
            if _spent() - before < self.seconds - 1:
                raise MemoryError("a run was killed from outside, which says nothing of the exe")
            raise Endless(f"a run took {self.seconds} s of the processor's")
        told, _, says = done.stderr.partition("\n")
        words = told.split()
        if done.returncode and len(words) > 11 and all(len(w) == 8 for w in words):
            stopped, case, eip, address, *kept = (int(w, 16) for w in words)
            names = ("edi", "esi", "ebp", "esp", "ebx", "edx", "ecx", "eax")
            raise Stopped(case, stopped, eip, f"case {case} stopped by signal {stopped} at {eip:X}, address {address:X}, "
                                              f"{' '.join(f'{n} {v:X}' for n, v in zip(names, kept))}, "
                                              f"called from {' '.join(f'{v:X}' for v in kept[8:])}{says and '; ' + says}")
        if done.returncode:
            raise RuntimeError(f"native_run ended with {done.returncode}: {done.stderr}")
        return answers.read_bytes()

    def run(self, exe, job):
        """Each case's frame and registers (LEFT) after the call."""
        answers = self._run(exe, job, 0)
        size = len(job.frames[0])
        step = size + LEFT.size
        return [(answers[at:at + size], LEFT.unpack_from(answers, at + size)) for at in range(0, len(answers), step)]

    def each(self, exe, job, limit=20_000):
        """As `run`, of an exe that does not come back from every case: a case that ends in a fault, or takes more than
        `limit` microseconds of the processor's, is a `Stopped` in its place, and the cases after it are run on."""
        size = len(job.frames[0])
        step, out = size + LEFT.size, []
        while len(out) < len(job.frames):
            rest = replace(job, frames=job.frames[len(out):], limit=limit)
            try:
                out += self.run(exe, rest)
            except Stopped as stopped:
                # the answers of the cases before it are written
                answers = (self.folder / "answers").read_bytes()[:stopped.case * step]
                out += [(answers[at:at + size], LEFT.unpack_from(answers, at + size)) for at in range(0, len(answers), step)]
                out.append(stopped)
        return out

    def cycles(self, exe, job, passes=5):
        """The cycles of one call, on average over the cases, in the fastest of `passes` passes."""
        return struct.unpack("<Q", self._run(exe, job, passes))[0] / len(job.frames)


def keeps(left, popped):
    """Whether a call left the caller's registers, stack and floating-point modes as a function that pops `popped`
    bytes of arguments must."""
    _, ebx, esi, edi, ebp, esp, x87, tags, mxcsr = left
    return (ebx, esi, edi, ebp) == KEPT and esp == popped and x87 == FPCW << 16 and tags == 0xFFFF and mxcsr == MXCSR
