"""What a check of the exe answers for Windows. The game's code runs in Unicorn, where there is no Windows, and
each patch at a place that a check runs over may ask it for something: the thread, the time, a switch of the
environment. A call that nobody answers would run into the name of the function and stop there with a read of
memory that is not there, which says nothing.

    windows_026g.answer(emu)

Called once the image is in place and before the check's own answers, which take the place of these. A call that
has no answer stops the check with the function's name.
"""
import struct
from pathlib import Path

from unicorn import UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import UC_X86_REG_ESP

AT, SIZE, STUB = 0x3E000000, 0x2000, 0x20
ONE_TO_THE_POINTER = "8b442404c70001000000c7400400000000b801000000c20400"
# By their names in engine_026g.tsv. One thread that has set nothing of its own, a clock that
# stands, no switch set, no module by its name, and a log that cannot be opened.
ANSWERS = {
    "engine_get_current_thread_id": "b801000000c3",
    "engine_get_current_process_id": "b82a000000c3",
    "engine_get_tick_count": "b8e8030000c3",
    "engine_query_performance_counter": ONE_TO_THE_POINTER,
    "engine_query_performance_frequency": ONE_TO_THE_POINTER,
    "engine_get_environment_variable_a": "31c0c20c00",
    "engine_tls_get_value": "31c0c20400",
    "engine_get_module_handle_a": "31c0c20400",
    "engine_create_file_a": "b8ffffffffc21c00",
}


def imports():
    """The functions of Windows that the patches call, by their slots in the image."""
    rows = (line.split("\t") for line in Path(__file__).with_name("engine_026g.tsv").read_text(encoding="utf-8").splitlines())
    return {int(cells[1], 16): cells[0] for cells in rows if len(cells) > 4 and cells[4].strip() == "import"}


def answer(emu):
    emu.mem_map(AT, SIZE, UC_PROT_ALL)
    unanswered = {}

    def refuse(emu, address, *_):
        caller, = struct.unpack("<I", emu.mem_read(emu.reg_read(UC_X86_REG_ESP), 4))
        raise AssertionError(f"no answer for {unanswered[address]}, called from {caller:#x}")

    slots = sorted(imports().items(), key=lambda slot: slot[1] in ANSWERS)
    assert len(slots) * STUB <= SIZE
    for at, (slot, name) in zip(range(AT, AT + SIZE, STUB), slots):
        emu.mem_write(slot, struct.pack("<I", at))
        if name in ANSWERS:
            emu.mem_write(at, bytes.fromhex(ANSWERS[name]))
        else:
            unanswered[at] = name
    emu.hook_add(UC_HOOK_CODE, refuse, begin=min(unanswered), end=max(unanswered))
