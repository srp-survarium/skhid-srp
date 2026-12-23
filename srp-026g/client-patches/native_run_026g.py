"""Runs one function of a 0.26g exe on many inputs on this machine's CPU: native_run_026g.c, built here. For the
checks that a Rust port of a native function gives the original's results: the exe's code runs as in the game (real
flushing of denormals, real x87), tens of thousands of calls a second in each exe, and its speed can be measured.
Needs an x86 Linux that runs 32-bit programs, and gcc."""
import struct
import subprocess
import tempfile
from dataclasses import dataclass
from pathlib import Path

LEFT = struct.Struct("<9I")
#: the x87's and the SSE's modes of every engine thread (setup_floating_point_control, 0xFE5E0): 24-bit precision;
#: denormals are zero and flushed to zero
FPCW, MXCSR = 0x007F, 0x9FC0
#: what a call must leave: EBX, ESI, EDI and EBP as they were, an empty x87 in its mode, the MXCSR's modes
KEPT = (0xB0B0B0B0, 0x51515151, 0xD1D1D1D1, 0xEBEBEBEB)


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

    def bytes(self, repeats):
        size = len(self.frames[0])
        assert all(len(f) == size for f in self.frames) and len(self.args) <= 8
        args = tuple(self.args) + (0,) * (8 - len(self.args))
        # the header's order is struct job's
        head = struct.pack("<2I8I3I2I2I2I", self.entry, self.ecx, *args, len(self.args), MXCSR, FPCW, self.data,
                           len(self.memory), self.frame, size, len(self.frames), repeats)
        return head + self.memory + b"".join(self.frames)


class Runner:
    def __init__(self, seconds=600):
        self.seconds = seconds
        self._folder = tempfile.TemporaryDirectory(prefix="native-run-")
        self.folder = Path(self._folder.name)
        self.program = self.folder / "native_run"
        subprocess.run(["gcc", "-m32", "-O2", "-Wall", "-ffreestanding", "-fno-stack-protector", "-fno-pie", "-no-pie",
                        "-mno-sse", "-mno-mmx", "-mno-80387", "-nostdlib", "-static", "-Wl,-Ttext-segment=0x60000000",
                        "-Wl,-z,noexecstack", "-o", self.program, Path(__file__).with_suffix(".c")], check=True)

    def _run(self, exe, job, repeats):
        image, request, answers = (self.folder / name for name in ("exe", "job", "answers"))
        image.write_bytes(exe)
        request.write_bytes(job.bytes(repeats))
        done = subprocess.run([self.program, image, request, answers], capture_output=True, text=True,
                              timeout=self.seconds)
        words = done.stderr.split()
        if done.returncode and len(words) > 11 and all(len(w) == 8 for w in words):
            signal, case, eip, address, *kept = (int(w, 16) for w in words)
            names = ("edi", "esi", "ebp", "esp", "ebx", "edx", "ecx", "eax")
            raise RuntimeError(f"case {case} stopped by signal {signal} at {eip:X}, address {address:X}, "
                               f"{' '.join(f'{n} {v:X}' for n, v in zip(names, kept))}, "
                               f"called from {' '.join(f'{v:X}' for v in kept[8:])}")
        if done.returncode:
            raise RuntimeError(f"native_run ended with {done.returncode}: {done.stderr}")
        return answers.read_bytes()

    def run(self, exe, job):
        """Each case's frame and registers (LEFT) after the call."""
        answers = self._run(exe, job, 0)
        size = len(job.frames[0])
        step = size + LEFT.size
        return [(answers[at:at + size], LEFT.unpack_from(answers, at + size)) for at in range(0, len(answers), step)]

    def cycles(self, exe, job, passes=5):
        """The cycles of one call, on average over the cases, in the fastest of `passes` passes."""
        return struct.unpack("<Q", self._run(exe, job, passes))[0] / len(job.frames)


def keeps(left, popped):
    """Whether a call left the caller's registers, stack and floating-point modes as a function that pops `popped`
    bytes of arguments must."""
    _, ebx, esi, edi, ebp, esp, x87, tags, mxcsr = left
    return (ebx, esi, edi, ebp) == KEPT and esp == popped and x87 == FPCW << 16 and tags == 0xFFFF and mxcsr == MXCSR
