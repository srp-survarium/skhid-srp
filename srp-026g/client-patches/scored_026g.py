"""Points in a check's made-up match: every event of the statistics (patch 505) weighs something else, so what the hud
hears of a place's points tells which event was counted, and how often."""
import struct

#: who hears of points: eax the listener; the place, its points; ret 8
TELL = 0x4D370
#: in the statistics handler: every place's points (u16), the listener (its function), the match's options
SCORES, HUD, OPTIONS = 0x31F0, 0x3218, 0x323C
#: in the options: what each event is worth (f32)
WEIGHTS = 0x577BC
EVENTS = 28
#: the events counted in hundredths
HUNDREDTHS = (6, 17, 18)


def points(event, amount=1):
    return int((event + 1) * amount * (0.01 if event in HUNDREDTHS else 1) + 0.5)


def score(handler, place):
    """Where a place's points are."""
    return handler + SCORES + 2 * place


def weigh(run, handler, at, heard=True):
    """Gives the handler options whose events weigh, in the EVENTS * 4 bytes at `at`, and somebody who hears of points."""
    run.emu.mem_write(at, struct.pack(f"<{EVENTS}f", *range(1, EVENTS + 1)))
    run.word(handler + OPTIONS, at - WEIGHTS)
    run.word(handler + HUD, 0x12345 if heard else 0)
