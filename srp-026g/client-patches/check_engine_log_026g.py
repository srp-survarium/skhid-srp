#!/usr/bin/env python3
"""Patch 600 (the game's log in Rust, crates/engine-host): what is written, how a line looks, the file and the console's way
back into it, by the original exe and by the built one, on this machine's CPU (calls_026g.py):

    python check_engine_log_026g.py <original survarium.exe> [--patched <built exe>] [--cases <n>] [--seed <n>]

A case is a start of the game: a command line with the log's switches, the start of the log, how a line is to look, rules (the
game's, the console's), messages of every shape through the game's sink and through another, and the file read from any line,
written out, copied and closed. Windows answers here, with files in memory which may refuse, or be full. Compared are what each
call answers, whatever bytes come to be in the files, what a debugger, a stream and the other sink are told, the folders made
and the rules as user.cfg would keep them, in their order.

Both are run without a user.cfg, and with the C library's data of a thread as it is at first."""
import struct

import calls_026g as calls
from calls_026g import BYTE, LOG, Check, Program, empty_log, logs

START, NAMED, PASSES, SET = 0xE30E0, 0x111910, 0x111860, 0x111C00
MESSAGE, MESSAGE_AS, SINK, FORMAT = 0x111ED0, 0x111F80, 0xE2BC0, 0x21E73B8
#: the pieces of a line's look, by kind, and one of a text
PIECES = {kind: 0xA91D60 + 12 * (kind - 1) for kind in range(1, 7)}
MESSAGE_PIECE, TEXT_PIECE = 6, 7
FUNCTION_MANAGER, LOG_FILE, USAGE, CONTEXT, SINK_AT = 0x9DAF4C, 0x1F1D608, 0x1B3A1B8, 0x1F1D610, 0x1F1D614
QUIET, THREAD_NAME, COMMAND_LINE, LINE_READY = 0x1F1D922, 0xA81854, 0xA7DDD0, 0x2260203
#: the list of the switches (its first at +24h) and those of the log, each with the next at +228h
SWITCHES, KEYS, NEXT_KEY = 0x1F1D3E4, (0xA80908, 0xA80B38, 0xA80D68, 0xA80F98), 0x228
FILES, FILE_ROOM, LOG_SIZE = 5, 0x20000, 0x1800

#: what stands at EXTRA, each a jump long, and the words a case sets
ENTRIES = "go_to", "next", "last_line", "command", "save", "sum", "flush", "close", "left", "rule"
GO_TO, NEXT, LAST_LINE, COMMAND, SAVE, SUM, FLUSH, CLOSE, LEFT, A_RULE = (calls.EXTRA + 8 * n for n in range(len(ENTRIES)))
WORDS = "debugger", "name", "refused", "most", "window", "nested", "folders"
AT = {word: calls.EXTRA + 0x80 + 4 * n for n, word in enumerate(WORDS)}
OTHER_SINK = calls.EXTRA + 0xC0

SETUP = empty_log(LOG_SIZE) + "\n".join(f"    mov dword [{slot:#x}], {by}" for slot, by in {
    0x870040: "close_handle", 0x870048: "create_file", 0x870064: "read_file", 0x870108: "write_file", 0x870100: "seek_file",
    0x870104: "flush_file", 0x870220: "create_folder", 0x87005C: "last_error", 0x8700CC: "leave", 0x8700D0: "enter",
    0x870114: "try_enter", 0x8700F4: "new_section", 0x87009C: "one_more", 0x8700A0: "one_less", 0x8700E0: "thread_text",
    0x870184: "local_time", 0x870194: "has_debugger", 0x870198: "tell_debugger", 0x87004C: "heap_alloc",
    0x870050: "process_heap", 0x870054: "heap_free", 0x87003C: "nothing_there", 0x87010C: "current_folder", 0x87021C: "delete_file", 0xA8001C: "allocator"}.items())
#: what of the game's is done by a stand-in in both exes: the first allocations, a type's name, what the C library keeps of a
#: thread, user.cfg, the log's name, a console window and the streams, and a command's complaint
INSTEAD = {0x106EF0: "game_alloc", 0x420789: "no_name", 0x42B286: "thread_data", 0xEBF60: "no_config", 0xE29C0: "name_log",
           0xE3220: "open_window", 0xE2AF0: "print", 0xEC530: "complain"}

EXTRA = f"""
%macro entry 1
    jmp near %1
    align 8, db 0CCh
%endmacro
extra:
{chr(10).join("    entry " + name + "_entry" for name in ENTRIES)}
    times 0x80 - ($ - extra) db 0
{chr(10).join(f"{word}: dd 0" for word in WORDS)}
    times 0xC0 - ($ - extra) db 0
other_sink: dd 0, hears                 ; a functor's table: its manager, which a plain one never asks, and its call
{chr(10).join(f"    times 0x{0x100 + 8 * n:X} - ($ - extra) db 0{chr(10)}    jmp near {by}" for n, by in enumerate(INSTEAD.values()))}
{logs(LOG_SIZE)}
hash:                                   ; (a text): its letters and how many
    push ecx
    push edx
    push esi
    mov esi, [esp + 16]
    mov eax, 2166136261
    test esi, esi
    jz .end
.one:
    movzx edx, byte [esi]
    test edx, edx
    jz .end
    xor eax, edx
    imul eax, eax, 16777619
    inc esi
    jmp .one
.end:
    pop esi
    pop edx
    pop ecx
    ret 4
%macro said 1
    push dword %1
    call hash
    log eax
%endmacro

go_to_entry:                            ; (a line): the last one at most, as the console asks
    push edi
    mov eax, [esp + 8]
    mov edi, [{LOG_FILE:#x}]
    mov ecx, [edi + 0x4438]
    cmp eax, ecx
    jbe .there
    mov eax, ecx
.there:
    sub ecx, eax
    mov [to_read], ecx
    push eax
    call 0x112740
    pop edi
    ret
next_entry:                             ; (where the lines go): the answer, and where the next one would go; there is one
    dec dword [to_read]
    js .none
    push edi
    mov eax, [{LOG_FILE:#x}]
    mov edi, [esp + 8]
    call 0x1129A0
    movzx eax, al
    log 30h, eax, [edi]
    pop edi
.none:
    ret
last_line_entry:
    mov eax, [{LOG_FILE:#x}]
    mov eax, [eax + 0x4438]
    ret
command_entry:                          ; (the rest of the line)
    mov ecx, [0x1F1D620]
    jmp 0xFDE20
save_entry:                             ; (the lines): what they are then
    push ebx
    mov ebx, [esp + 8]
    mov ecx, [0x1F1D620]
    push 0xA8001C
    push ebx
    call 0xFDF50
    mov edx, [ebx]
.line:
    cmp edx, [ebx + 4]
    je .all
    said [edx]
    add edx, 4
    jmp .line
.all:
    pop ebx
    ret
sum_entry:                              ; (a file): how long it is, and its bytes
    push esi
    mov eax, [esp + 8]
    mov ecx, [lengths + eax * 4]
    imul esi, eax, {FILE_ROOM}
    add esi, {calls.BEYOND}
    mov eax, 2166136261
    add eax, ecx
.byte:
    test ecx, ecx
    jz .end
    movzx edx, byte [esi]
    xor eax, edx
    imul eax, eax, 16777619
    inc esi
    dec ecx
    jmp .byte
.end:
    pop esi
    ret
flush_entry:                            ; (a name)
    mov ecx, [esp + 4]
    jmp 0x1124A0
close_entry: jmp 0x112890
rule_entry:                             ; (a channel, how much of it)
    mov eax, [0x1F1D60C]
    jmp 0x111700
left_entry:                             ; what is held at the end, and by how many a line is being written
    mov eax, [held]
    shl eax, 16
    add eax, [0x1F1D8D0]
    ret

hears:                                  ; (functor, context, file, line, caller, channel, level, text, length, place)
    mov edx, esp
    log 31h, [edx + 8], [edx + 16], [edx + 28], [edx + 36], [edx + 40]
    said [edx + 12]
    said [edx + 20]
    said [edx + 24]
    said [edx + 32]
    ret

create_file:                            ; (name, access, share, security, how, flags, template)
    mov edx, esp
    log 10h
    said [edx + 4]
    log [edx + 8], [edx + 12], [edx + 20], [edx + 24]
    mov dword [names], 0
    mov eax, [opened]
    inc dword [opened]
    bt [refused], eax
    jc .no
    mov dword [lengths + eax * 4], 0
    mov dword [places + eax * 4], 0
    add eax, 0x100
    ret 28
.no: or eax, -1
    ret 28
close_handle:
    log 11h, [esp + 4]
    mov eax, 1
    ret 4
write_file:                             ; (file, bytes, size, how many were, overlapped)
    push ebx
    push esi
    push edi
    mov ebx, [esp + 16]
    log 12h, ebx, [esp + 24]
    sub ebx, 0x100
    mov ecx, [esp + 24]
    mov eax, [most]
    sub eax, [places + ebx * 4]
    jns .room
    xor eax, eax
.room:
    cmp ecx, eax
    jbe .fits
    mov ecx, eax
.fits:
    mov eax, [esp + 28]
    mov [eax], ecx
    imul edi, ebx, {FILE_ROOM}
    add edi, {calls.BEYOND}
    add edi, [places + ebx * 4]
    add [places + ebx * 4], ecx
    mov eax, [places + ebx * 4]
    cmp eax, [lengths + ebx * 4]
    jbe .inside
    mov [lengths + ebx * 4], eax
.inside:
    mov esi, [esp + 20]
    rep movsb
    mov eax, 1
    pop edi
    pop esi
    pop ebx
    ret 20
read_file:                              ; (file, room, size, how many were, overlapped)
    push ebx
    push esi
    push edi
    mov ebx, [esp + 16]
    sub ebx, 0x100
    mov ecx, [lengths + ebx * 4]
    sub ecx, [places + ebx * 4]
    jns .some
    xor ecx, ecx
.some:
    cmp ecx, [esp + 24]
    jbe .fits
    mov ecx, [esp + 24]
.fits:
    mov eax, [esp + 28]
    mov [eax], ecx
    imul esi, ebx, {FILE_ROOM}
    add esi, {calls.BEYOND}
    add esi, [places + ebx * 4]
    add [places + ebx * 4], ecx
    mov edi, [esp + 20]
    rep movsb
    mov eax, 1
    pop edi
    pop esi
    pop ebx
    ret 20
seek_file:                              ; (file, how far in two words, where it is then, from where)
    mov eax, [esp + 4]
    mov ecx, [esp + 8]
    cmp dword [esp + 20], 1
    jb .there
    ja .end
    add ecx, [places + eax * 4 - 0x400]
    jmp .there
.end: add ecx, [lengths + eax * 4 - 0x400]
.there:
    mov [places + eax * 4 - 0x400], ecx
    mov eax, [esp + 16]
    test eax, eax
    jz .done
    mov [eax], ecx
    mov dword [eax + 4], 0
.done:
    mov eax, 1
    ret 20
flush_file:
    log 13h, [esp + 4]
    mov eax, 1
    ret 4
create_folder:                          ; (name, security): told once for a file, the original goes through them twice
    push dword [esp + 4]
    call new_name
    jc .known
    log 14h, eax
.known:
    mov eax, [folders]
    ret 8
delete_file:                            ; (name): there is none
    push dword [esp + 4]
    call new_name
    jc .known
    log 15h, eax
.known:
    xor eax, eax
    ret 4
new_name:                               ; (a name): its hash, and the carry when it was named before by this caller
    push dword [esp + 4]
    call hash
    xor eax, [esp]
    mov ecx, [names]
.name:
    dec ecx
    js .new
    cmp [names + 4 + ecx * 4], eax
    jne .name
    stc
    ret 4
.new:
    mov ecx, [names]
    mov [names + 4 + ecx * 4], eax
    inc dword [names]
    clc
    ret 4
last_error:
    mov eax, 183
    ret
enter:
    inc dword [held]
    ret 4
try_enter:
    inc dword [held]
    mov eax, 1
    ret 4
leave:
    dec dword [held]
    ret 4
new_section:
    mov eax, 1
    ret 8
one_more:
    mov ecx, [esp + 4]
    inc dword [ecx]
    mov eax, [ecx]
    ret 4
one_less:
    mov ecx, [esp + 4]
    dec dword [ecx]
    mov eax, [ecx]
    ret 4
thread_text:                            ; (an index)
    xor eax, eax
    cmp dword [esp + 4], 7
    jne .none
    mov eax, .name
.none: ret 4
.name: db "engine", 0
local_time:                             ; (where it goes): another time whenever somebody asks
    push edi
    mov edi, [esp + 8]
    inc dword [asked]
    mov eax, [asked]
    imul eax, eax, 37
    and eax, 15
    mov [edi + 8], ax
    mov eax, [asked]
    imul eax, eax, 23
    and eax, 31
    mov [edi + 10], ax
    add eax, 11
    mov [edi + 12], ax
    mov eax, [asked]
    imul eax, eax, 377
    and eax, 511
    mov [edi + 14], ax
    pop edi
    ret 4
has_debugger:
    mov eax, [debugger]
    ret
tell_debugger:                          ; (a text)
    log 20h
    said [esp + 4]
    ret 4
nothing_there:
    xor eax, eax
    ret 4
current_folder:                         ; (its size, a buffer)
    mov eax, [esp + 8]
    mov dword [eax], "D:\\g"
    mov dword [eax + 4], "ame"
    mov eax, 7
    ret 8
process_heap:
    mov eax, 1
    ret
heap_alloc:                             ; (heap, flags, bytes)
    push dword [esp + 12]
    call take
    add esp, 4
    ret 12
heap_free:                              ; (heap, flags, memory)
    push dword [esp + 12]
    call give
    add esp, 4
    mov eax, 1
    ret 12
align 4
allocator: dd stray, stray, stray, stray, game_malloc, game_realloc, game_free, stray, stray
stray: ud2
game_alloc:                             ; eax: how many bytes
    push ecx
    push edx
    push eax
    call take
    add esp, 4
    pop edx
    pop ecx
    ret
game_malloc:                            ; (bytes, what, by whom, file, line)
    push dword [esp + 4]
    call take
    add esp, 4
    ret 20
game_realloc:                           ; (0, bytes, what, by whom, file, line)
    push dword [esp + 8]
    call take
    add esp, 4
    ret 24
game_free:                              ; (memory, by whom, file, line)
    push dword [esp + 4]
    call give
    add esp, 4
    ret 16
no_name:
    mov eax, .none
    ret
.none: db 0
thread_data:                            ; the C library's of a thread: its locale and its code page, the first ones
    mov eax, of_a_thread
    ret
align 4
of_a_thread: times 0x68 / 4 dd 0
    dd 0xA5F5F0, 0xA5FB20, 1
    times (0x214 - 0x74) / 4 dd 0
no_config: ret
name_log:                               ; edi: a string
    push esi
    push edi
    mov esi, [name]
    mov edi, [edi]
.letter:
    lodsb
    stosb
    test al, al
    jnz .letter
    lea eax, [edi - 1]
    pop edi
    pop esi
    mov [edi + 4], eax
    ret
open_window:                            ; it may have something to say itself
    push ebx
    log 22h
    mov ebx, [nested]
    test ebx, ebx
    jz .quiet
    mov ecx, 9
.word:
    push dword [ebx + ecx * 4]
    dec ecx
    jns .word
    call {MESSAGE:#x}
    add esp, 40
.quiet:
    mov eax, [window]
    pop ebx
    ret
print:                                  ; esi: which stream; (format, a text)
    mov edx, esp
    log 21h, esi
    said [edx + 4]
    said [edx + 8]
    ret
complain:                               ; (what the command was given)
    log 23h
    said [esp + 4]
    ret 4
align 4
opened: dd 0
to_read: dd 0
names: times 1 + 32 dd 0
lengths: times {FILES} dd 0
places: times {FILES} dd 0
held: dd 0
asked: dd 0
"""


def text(program, what):
    return program.put(what.encode("latin-1") + b"\0")


CHANNELS = ("core", "render", "render:models", "render:models:skins", "ren", "game", "game_core", "a", "a:b", "a:b:", "a::b",
            "sound", "resources", "network/core", ":", ":a", "", "render:", "a_channel_of_more_than_thirty_one_letters:part")
VERBOSITIES = "silent", "error", "warning", "info", "debug", "trace"
PIECE_TEXTS = "[", "]\t", " <", "> ", " ", "", "{", "}:", "\t", "a longer text between two others, "


def look(rng, program):
    """How a line begins, a tree of pieces that ends in the message."""
    # one time: the original asks for a line's last one first. Six with the message: its seventh would be nobody's.
    kinds = rng.sample((1, 2, rng.choice((3, 4)), 5), rng.randrange(5))
    if rng.random() < 0.3:
        kinds.append(rng.choice((1, 2, 5)))
    pieces = []
    for kind in kinds:
        if rng.random() < 0.8:
            pieces.append(TEXT_PIECE)
        pieces.append(kind)
    pieces = [program.put(struct.pack("<3I", 0, 0, 7) + rng.choice(PIECE_TEXTS).encode() + b"\0", 0x8C) if kind == TEXT_PIECE
              else PIECES[kind] for kind in pieces]

    def tree(some):
        if len(some) == 1:
            return some[0]
        half = rng.randrange(1, len(some))
        return program.put(struct.pack("<2I", tree(some[:half]), tree(some[half:])), 12)
    return tree(pieces + [PIECES[MESSAGE_PIECE]])


def words_of(rng):
    return "".join(rng.choice(("a", "text", " of", " words", "\t", ", 100%", "\n", "\n\n", "")) for _ in range(rng.randrange(12)))


class Run:
    """A start of the game."""

    def __init__(self, rng, what):
        self.rng, self.p = rng, Program(what)

    def set(self, word, value):
        self.p.write(AT[word], value)

    def start(self, usage=1, switches="", whole=True):
        rng, p = self.rng, self.p
        line = switches.encode() + b"\0"
        for at in range(0, len(line), 4):
            p.write(0xA7DDDC + at, *struct.unpack("<I", line[at:at + 4].ljust(4, b"\0")))
        p.write(COMMAND_LINE + 4, 0xA7DDDC + len(line) - 1)
        p.write(LINE_READY & ~3, 1 << 8 * (LINE_READY & 3))
        p.write(SWITCHES, p.put(struct.pack("<9I", *(0,) * 9) + struct.pack("<I", KEYS[0])))
        for key, after in zip(KEYS, KEYS[1:]):
            p.write(key + NEXT_KEY, after)
        p.write(SINK_AT, SINK)
        self.set("name", text(p, rng.choice(("D:\\logs\\of\\the game\\Run_x.txt", "D:\\Run.txt", "d:\\a\\run"))))
        # the original reads on for ever behind the end of a file that did not get all of its lines
        self.set("most", 0x7FFFFFFF if whole or rng.random() < 0.8 else rng.randrange(3000))
        self.set("folders", rng.randrange(2))
        self.set("refused", 0 if whole else rng.choice((0,) * 8 + (1, 2, 3)))
        self.set("debugger", int(rng.random() < 0.1))
        #: a verbosity there is not has no name, and the original jumps through nothing when it looks for one
        self.saves = "Trace" not in switches
        p.write(QUIET & ~3, rng.choice((0, 0, 1 << 16)))
        p.write(USAGE, usage)
        if rng.random() < 0.7:
            p.write(THREAD_NAME, 7)
        p.call(START)
        p.call(SET, look(rng, p), esi=FORMAT)

    def functor(self):
        """What a line goes through: the game's sink as its callers have it, or another."""
        made = (OTHER_SINK | 1, 0, 0) if self.rng.random() < 0.25 else (FUNCTION_MANAGER | 1, 0, SINK)
        return self.p.put(struct.pack("<3I", *made), 0x20)

    def message(self, said=None, function=None, level=None):
        rng, p = self.rng, self.p
        kind = rng.randrange(4) if said is None else 3
        form, args = {0: ("a line without arguments", ()), 1: ("%d of %u", (rng.getrandbits(32), rng.randrange(1000))),
                      2: ("%s:%08X", (text(p, words_of(rng)), rng.getrandbits(32))), 3: ("%s", None)}[kind]
        if args is None:
            args = text(p, words_of(rng) if said is None else said),
        way = rng.choice((MESSAGE, MESSAGE, MESSAGE_AS))
        begins = look(rng, p) if way == MESSAGE_AS else rng.choice((FORMAT,) * 5 + (0,))
        p.call(way, function or self.functor(), rng.choice((0, 0, 0, 1, 2, 3)), begins, text(p, "a_file.cpp"), rng.randrange(5000),
               text(p, "void a_function()"), text(p, rng.choice(CHANNELS)), level or rng.randrange(1, 7), text(p, form), *args)

    def rule(self):
        rng, p = self.rng, self.p
        kind = rng.randrange(3)
        if kind == 0:
            p.call(A_RULE, text(p, rng.choice(CHANNELS)), rng.randrange(1, 7))
        else:
            name = rng.choice(VERBOSITIES + ("Error", "TRACE", "infos", "", "x"))
            said = rng.choice((name, f"{rng.choice(CHANNELS)} {name}", f"{rng.choice(CHANNELS)} {name} {name}"))
            p.call(COMMAND, text(p, said))

    def asks(self, times):
        rng, p = self.rng, self.p
        for _ in range(times):
            p.gives(p.call(PASSES, text(p, rng.choice(CHANNELS)), rng.randrange(1, 7)), "has_passed_filters", BYTE)

    def ends(self):
        p = self.p
        if self.saves:
            p.call(SAVE, p.put(struct.pack("<5I", 0, 0, 0xA8001C, 0, 0xA8001C)))
        for n in range(FILES):
            p.gives(p.call(SUM, n), "the sum of a file")
        p.gives(p.call(LEFT), "what is held")
        p.keep("the beginning of the log", "the beginning of the log", calls.BEYOND, 0x400)
        p.keep("what it told", "what it told", LOG, LOG_SIZE)
        return p


def a_run(rng):
    run = Run(rng, "a start of the game")
    switches = rng.choice(("", "", "-log_verbosity=error", "-log_to_stdout", "-log_verbosity=Trace -log_to_stdout", "-other -a=b",
                           "-log_verbosity=silent", "-use_console", "-log_to_console"))
    if rng.random() < 0.3:
        p = run.p
        run.set("nested", p.put(struct.pack("<10I", p.put(struct.pack("<3I", FUNCTION_MANAGER | 1, 0, SINK), 0x20), 0, FORMAT,
                                            text(p, "."), 1, text(p, "window"), text(p, "core"), 3, text(p, "%s"),
                                            text(p, "no window\nhere"))))
    run.set("window", rng.randrange(2))
    there = rng.random() < 0.9
    run.start(int(there), switches, whole=False)
    copies = FILES - 1
    for _ in range(rng.randrange(2, 14)):
        what = rng.choices(("message", "rule", "ask", "flush", "look", "name"), (8, 2, 2, 1, 0.5, 0.5))[0]
        p = run.p
        if what == "message":
            run.message()
        elif what == "rule":
            run.rule()
        elif what == "ask":
            run.asks(3)
        elif what == "look":
            p.call(SET, look(rng, p), esi=FORMAT)
        elif what == "name":
            p.gives(p.call(NAMED, edi=text(p, rng.choice(VERBOSITIES + ("Info", "infoo", "", "TRACE", "erro")))), "a verbosity")
        elif there and copies:
            copies -= 1
            p.call(FLUSH, rng.choice((0, text(p, "D:\\crash\\a copy.txt"), text(p, "d:\\RUN.TXT"))))
    return run.ends()


def rules(rng):
    run = Run(rng, "rules")
    run.start(0)
    for _ in range(rng.randrange(1, 9)):
        run.rule()
    run.asks(30)
    return run.ends()


def console(rng):
    """The console goes through the file as it grows."""
    run = Run(rng, "the console reading")
    run.start(1, rng.choice(("", "-log_verbosity=trace")))
    p = run.p
    sink = p.put(struct.pack("<3I", FUNCTION_MANAGER | 1, 0, SINK), 0x20)
    room = calls.BEYOND + FILES * FILE_ROOM
    place = p.put(struct.pack("<I", room))
    for most in rng.choice(((0x4100,), (9000, 0x4100), (5000, 5000, 5000), (300, 5000))):
        run.message("".join(rng.choice(("line\n", "\n", "a longer line of words\n", "x" * rng.randrange(1200) + "\n"))
                            * rng.choice((1, 1, 1, 2, 90)) for _ in range(rng.randrange(1, 14)))[:most], sink, 2)
        p.gives(p.call(LAST_LINE), "how many lines there are")
        for _ in range(rng.randrange(1, 4)):
            p.call(GO_TO, rng.choice((0, 1, 255, 256, 257, 300, 511, 512, 700, rng.randrange(60))))
            for _ in range(rng.randrange(1, 9)):
                p.call(NEXT, place)
    if rng.random() < 0.3:
        p.call(CLOSE)
        run.message(function=sink)
    p.keep("what the console read", "what the console read", room, 0x1000)
    return run.ends()


PORTED = ((0x111680, 0x111980), (0x1119D0, 0x112130), (0x112190, 0x1122C0), (0x1124A0, 0x112740), (0x112740, 0x1128D0),
          (0x1129A0, 0x112E00), (0x112F60, 0x113080), (0xE2BC0, 0xE2D84), (0xE30E0, 0xE3214), (0xFDE20, 0xFDEF6), (0xFDF50, 0xFE174))
CHECK = Check(
    kinds=((a_run, 6), (rules, 2), (console, 3)),
    own={"what it told": ()}, ported=PORTED, entry=MESSAGE, told=0.75,
    setup=SETUP, extra=EXTRA, room=FILES * FILE_ROOM + 0x8000, fresh=True,
    both=tuple((at, b"\xE9" + struct.pack("<i", calls.EXTRA + 0x100 + 8 * n - at - 5)) for n, at in enumerate(INSTEAD)))

if __name__ == "__main__":
    calls.main(CHECK, __doc__, 600, "the log is the original's", cases=4_000)
