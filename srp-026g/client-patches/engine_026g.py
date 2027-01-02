#!/usr/bin/env python3
"""The engine-function library: one plain cdecl function per engine function
our patches call, whatever registers, stack slots and cleanup the game's
compiler (LTO) gave the real one.

Every link writes (patch_026g.py's generate_sources; never committed)
engine_026g.h (the C declarations), engine_026g.inc (their externs for NASM
patches), engine_026g.rs (their declarations for Rust with C's types:
research_arena's), raw_026g.rs (the Rust patches' `raw` layer: the
declarations typed by the kinds' handles, fields_026g.tsv's kinds and fields,
sites_026g.tsv's `holds`) and engine_026g.asm (the thunks and the direct
functions' addresses, the arena's block engine.code).

The library's functions are engine_026g.tsv's rows (in any order: each is a
global symbol of its own, which the link resolves for every caller):

    symbol     the C name (engine_... for a game function, the linked symbol for arena C)
    va         the real function's VA (0.26g never rebases)
    arguments  per C parameter, in order, LOCATION:word: where the real
               function takes it (EAX ECX EDX EBX ESI EDI EBP, or ESP+n, n =
               4, 8, ...: the stack slot above the return address) and a word
               of the re-kit's role for that location; "-" for none
    prototype  the C declaration, `ret name(type param, ...)`
    call       how every caller calls it: "thunk" (the default: a cdecl
               thunk, below), "stdcall", "cdecl" or "thiscall" (directly, in
               that convention, which the re-kit's rows must be: the symbol
               is the real VA, no thunk), "import" (va is the exe's IAT slot
               of an imported function, stdcall: kernel32's, or a
               delay-loaded one's slot, whose first call loads it; the
               symbol is the slot;
               arguments "-", no re-kit row), "virtual" (a virtual
               function, called through its object's vtable: va is
               `<class>+<slot>`, the class whose virtual it is and the slot's
               byte offset; a cdecl thunk, below, that calls `[[this]+slot]`),
               "com" (a method of a COM interface of a system DLL, not of
               the exe: va is `<Interface>+<slot>`, the interface's name and
               its method's byte offset in the interface's vtable; stdcall,
               `this` the first stack argument; arguments "-", no re-kit
               row: the interface's declaration (d3d11.h) is the contract;
               a cdecl thunk that pushes the arguments, `this` last, and
               calls `[[this]+slot]`),
               "dynamic" (a function of a DLL the game does not import, whose
               address a GetProcAddress gives at run time: va and arguments
               "-", stdcall as its prototype says; the `raw` layer's
               `<symbol>(function, ...)` calls it at that address; nothing in
               the arena or the C and NASM files), "method" (a delegate's:
               the same, but thiscall, its first parameter the delegate's
               object), "invoker" (a boost function's: the same, but cdecl,
               and one of its parameters the functor's buffer), "pointer" (a
               function whose address an object of the game's keeps, and calls
               with it: a tick list's node; the same, but thiscall as its
               prototype says), or "arena" (a C function of the
               patch, linked by name with its cdecl prototype; va and arguments "-").

fields_026g.tsv is the game's objects' fields Rust reads and writes (kind,
field, offset, type, about): each kind a handle `raw::<Kind>` (a
`#[repr(transparent)]` pointer, never 0, made only in `raw`), each field
its accessor `handle.<field>()` by its type: a plain value's place, a
`ptr<kind>`'s handle (an Option), a `ptr<u8>`/`ptr<f32>`'s pointer, an
`obj<kind>`'s handle (the object inside, at the offset); a `size` row is
the kind's size (an array's stride, `<Kind>Storage`: room of ours for one).
A prototype's `struct <kind> *` is that kind's handle in `raw`, and a lohook
site's `holds` in sites_026g.tsv (`name=REGISTER:kind`, ESP the site's
own; or `name=REGISTER:u32`, a plain value) its typed register, `raw::site::<site>::<name>` (rust_patches.md). An offset may be
negative (a function's frame local, by its frame pointer) and up to 4 MiB
(an object's far member: the renderer's scene renderer is at +200064h). A kind ending in `::image` is the exe image
itself: its rows are VAs of the game's data, up to the end of .data: a
`u32` a constant `raw::image::<FIELD>` (a vtable vostok compares with), an
`obj<kind>` its handle `raw::image::<field>()` (the game language's string).

Where the real function takes its arguments and what it pops comes from the
re-kit (tools/re-kit/v026g/abi_inputs.tsv and abi.tsv, every row of the VA):
a row's arguments must name exactly the locations those rows have, the stack
slots 4, 8, ... without a gap, and abi.tsv must give the cleanup (one value,
at most the slots' bytes). Each argument's word must be in a re-kit role of
its location, and no two arguments' words may each fit the other's location:
two parameters given each other's locations are refused (a swap the thunk
would follow faithfully, which no entry check can see). A result is read
from abi.tsv's `result` (EAX, AL or AX widened to EAX, EDX:EAX for a 64-bit
return, XMM0 moved to ST0 for a float, ST0 as it is: a float a function called
directly in its own convention returns as C does).
Anything else (an XMM or byte-register argument, varargs, a range) is
refused: add the row to the re-kit, or call that function by hand.

A virtual function's implementations are the re-kit's vtables.tsv rows of its
class and slot (each vtable of a class derived from it, with the function
its slot holds there): every implementation's rows must give the same
locations and cleanup, which must be thiscall (`this` in ECX, the stack
slots popped), and the row's arguments are checked against each as above.
check_engine_026g.py proves each row's vtable slot against the exe.

Each function is a thunk, the global symbol `engine_...`, that keeps EBX,
ESI, EDI and EBP, puts the cdecl arguments where the row says, calls the real
VA, pops what the real function leaves on the stack and returns the result in
EAX (EDX:EAX, ST0). C includes engine_026g.h and calls `engine_...(...)`;
NASM includes engine_026g.inc and does `push ... / call engine_... / add esp,
4n`; the link puts each call's address in. check_engine_026g.py proves each
thunk against the rows and the original exe (the self-test runs it).
"""
import csv
from pathlib import Path
import re
import tempfile

import link_026g as linker

HERE = Path(__file__).resolve().parent
REKIT = HERE / ".." / ".." / "tools" / "re-kit" / "v026g"
SPEC = HERE / "engine_026g.tsv"
FIELDS = HERE / "fields_026g.tsv"
SITES = HERE / "sites_026g.tsv"
HEADER, INCLUDE, ASM, RUST = (HERE / f"engine_026g{suffix}" for suffix in (".h", ".inc", ".asm", ".rs"))
RAW = HERE / "raw_026g.rs"
CALLS = ("thunk", "stdcall", "cdecl", "thiscall", "import", "virtual", "com", "dynamic", "method", "invoker", "pointer",
         "arena")
# those at an address given at run time: their convention, and where the address is from
GIVEN = {"dynamic": ("stdcall", "a GetProcAddress result"), "method": ("thiscall", "a delegate's method"),
         "invoker": ("cdecl", "a boost function's invoker"), "pointer": ("thiscall", "a function an object keeps")}
THUNKED = ("thunk", "virtual", "com")           # the calls made through a cdecl thunk of the library
# a COM method's va: the interface (d3d11.h's name, ID3D11DeviceContext) + its slot
COM = re.compile(r"(I[A-Za-z0-9]+)\+(0x[0-9A-Fa-f]+|[0-9][0-9A-Fa-f]*h)")
VIRTUAL = re.compile(r"((?:[A-Za-z_][A-Za-z0-9_]*::)*[A-Za-z_][A-Za-z0-9_]*)\+(0x[0-9A-Fa-f]+|[0-9][0-9A-Fa-f]*h)")
REGISTERS = ("EAX", "ECX", "EDX", "EBX", "ESI", "EDI", "EBP")
SAVED = ("ebp", "ebx", "esi", "edi")             # pushed in this order; cdecl's callee-saved
# "entry ESP+4", "stack+8", "ESP+0x10", "entry ESP+0Ch low byte", "low byte of entry ESP+8"
SLOT = re.compile(r"(?:low byte of )?(?:entry ESP|ESP|stack)\+(0x[0-9A-Fa-f]+|[0-9][0-9A-Fa-f]*h|[0-9]+)(?:\s.*)?")


class Refused(Exception):
    """A row the library cannot make a thunk of."""


def read_tsv(path):
    with open(path, newline="", encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t", quoting=csv.QUOTE_NONE))


def number(text):
    text = text.strip()
    if text.lower().endswith("h"):
        return int(text[:-1], 16)
    return int(text, 0)


def location(text):
    """A re-kit location as the library names it: a register ("EAX") or a
    stack slot ("ESP+4"); a byte register is its register, a slot's
    qualifier ("low byte", "float32") its slot."""
    text = text.strip()
    if text.upper() in REGISTERS:
        return text.upper()
    if text.upper() in ("AL", "CL", "DL", "BL"):
        return "E" + text[0].upper() + "X"
    match = SLOT.fullmatch(text)
    if match and ".." not in text:
        offset = number(match.group(1))
        if offset >= 4 and offset % 4 == 0:
            return f"ESP+{offset}"
    raise Refused(f"location {text!r}")


def result_of(text):
    match = re.match(r"\s*(EDX:EAX|EAX|AX|AL|XMM0|ST0)\b", text or "")
    return match.group(1) if match else None


def implementations(text, vtables=None):
    """(class, slot, [(vtable, va, class)]) of a virtual row's `va`
    (`<class>+<slot>`): the re-kit's vtables.tsv rows of that slot in the
    tables whose virtuals are the class's (their `base`), or, where none is
    named so, in the class's own. The second would give another base's slot of
    the same number too: a class has a table for each."""
    match = VIRTUAL.fullmatch(text.strip())
    if not match:
        raise Refused(f"a virtual function's va {text!r} is <class>+<slot> (survarium::x+0x20)")
    base, slot = match.group(1), number(match.group(2))
    if slot % 4 or slot >= 0x400:
        raise Refused(f"{text}: a slot is a multiple of 4 under 0x400")
    vtables = read_tsv(REKIT / "vtables.tsv") if vtables is None else vtables
    rows = [row for row in vtables if number(row["slot"]) == slot]
    found = [(number(row["vtable"]), number(row["va"]), row["class"].strip())
             for row in [row for row in rows if row["base"].strip() == base] or [row for row in rows if row["class"].strip() == base]]
    if not found:
        raise Refused(f"{text}: no vtables.tsv row of slot {slot:#x} for {base} or a class derived from it")
    return base, slot, found


def rows_of(va, abi=None, inputs=None):
    """{"locations": set, "cleanups": set, "results": set, "names": set} of
    every re-kit row of `va`."""
    abi = read_tsv(REKIT / "abi.tsv") if abi is None else abi
    inputs = read_tsv(REKIT / "abi_inputs.tsv") if inputs is None else inputs
    out = {"locations": set(), "cleanups": set(), "results": set(), "names": set(), "roles": {}}
    for row in by_va(abi).get(va, ()):
        out["names"].add(row["name"])
        for cleanup in re.split(r"[ ,;/]+", row["ret_cleanup"].strip()):
            if cleanup and not cleanup.isdigit():
                raise Refused(f"{va:#x}: ret_cleanup {row['ret_cleanup']!r} is no number of bytes")
            if cleanup:
                out["cleanups"].add(int(cleanup))
        if result_of(row["result"]):
            out["results"].add(result_of(row["result"]))
    for row in by_va(inputs).get(va, ()):
        out["names"].add(row["name"])
        if " at 0x" in row["location"] or row["location"].startswith("at 0x"):
            continue                     # a register inside the function (a site's), no input
        if row["location"] == "EFLAGS&0x400":
            continue                     # the direction flag, which the ABI has clear at every call
        out["locations"].add(location(row["location"]))
        out["roles"].setdefault(location(row["location"]), []).append(row["role"])
    out["names"].discard("")
    return out


_BY_VA = []                              # [(a table's rows, {VA: its rows in order})], the last few tables


def by_va(rows):
    """{VA: [row]} of a re-kit table's rows (the list itself, read once: a
    build asks for 800 functions' rows of 9,000)."""
    for known, index in _BY_VA:
        if known is rows and sum(map(len, index.values())) == len(rows):
            return index
    index = {}
    for row in rows:
        index.setdefault(int(row["va"], 16), []).append(row)
    _BY_VA.append((rows, index))
    del _BY_VA[:-4]
    return index


def parse_prototype(text):
    """(return type, name, [(type, param)]) of `ret name(type param, ...)`."""
    match = re.fullmatch(r"\s*(.+?)\s*\b([A-Za-z_]\w*)\s*\((.*)\)\s*", text)
    if not match:
        raise Refused(f"prototype {text!r}")
    ret, name, params = match.group(1), match.group(2), match.group(3).strip()
    out = []
    if params and params != "void":
        for param in params.split(","):
            pm = re.fullmatch(r"\s*(.+?)\s*\b([A-Za-z_]\w*)\s*", param)
            if not pm:
                raise Refused(f"parameter {param!r}")
            kind = pm.group(1)
            if "*" not in kind and re.search(r"\b(double|long long|struct|union)\b", kind):
                raise Refused(f"parameter {param.strip()!r}: not four bytes")
            out.append((kind, pm.group(2)))
    return ret, name, out


def return_kind(ret):
    """How the C side takes the result: None (void), "float", "u64", "word"."""
    ret = ret.strip()
    if ret == "void":
        return None
    if "*" not in ret and ret == "float":
        return "float"
    if "*" not in ret and re.search(r"\blong long\b", ret):
        return "u64"
    if "*" not in ret and re.search(r"\b(double|struct|union)\b", ret):
        raise Refused(f"return type {ret!r}")
    return "word"


def parse_vostok(text, name, params):
    """The row's optional `vostok` column, the typed signature a Rust hook of
    this function takes: "arg: Type, .. -> Result" (Result left out for void).
    Returns {"args": [(arg, Type)], "result": Result or None}, or None when the
    column is empty (the function has no Rust typing yet). One arg per C
    parameter, each `arg: Type` with an identifier and a Vostok type name."""
    text = (text or "").strip()
    if not text:
        return None
    body, _, result = text.partition("->")
    args = [a.strip() for a in body.split(",") if a.strip()]
    if len(args) != len(params):
        raise Refused(f"{name}: the vostok signature has {len(args)} arguments, the prototype {len(params)}")
    out = []
    for a in args:
        label, _, vtype = a.partition(":")
        if not re.fullmatch(r"[a-z_][a-z0-9_]*", label.strip()) or not re.fullmatch(r"[A-Za-z][\w<>]*", vtype.strip()):
            raise Refused(f"{name}: a vostok argument is `name: Type` (got {a!r})")
        out.append((label.strip(), vtype.strip()))
    return {"args": out, "result": result.strip() or None}


def function(row, abi=None, inputs=None, vtables=None):
    """A spec row checked against the re-kit: {symbol, va, args: [location],
    params, ret, cleanup, result, name, call, vostok}; a virtual one's va is
    None, its `virtual` (class, slot, [(vtable, va, class)])."""
    ret, name, params = parse_prototype(row["prototype"])
    vostok = parse_vostok(row.get("vostok"), name, params)
    call = (row.get("call") or "thunk").strip()
    if call == "com":
        return com_method(row, name, params, ret, vostok)
    if call == "virtual":
        base, slot, found = implementations(row["va"], vtables)
        out = None
        for _, va, _ in found:
            one = function(dict(row, va=f"{va:#x}", call="thiscall"), abi, inputs)
            if out is not None and (one["args"], one["cleanup"], one["result"]) != \
                    (out["args"], out["cleanup"], out["result"]):
                raise Refused(f"{name}: {base}+{slot:#x}'s implementations {out['va']:#x} and {va:#x} have other "
                              "rows (each must take its arguments where the others do and pop what they pop)")
            out = out or one
        return dict(out, va=None, call="virtual", name=f"{base}+{slot:#x}", virtual=(base, slot, found))
    if call == "arena":
        if row["va"] != "-" or row["arguments"] != "-" or name != row["symbol"]:
            raise Refused(f"{name}: an arena function is linked by its C name and prototype")
        return {"symbol": name, "va": None, "args": [f"ESP+{4 * i + 4}" for i in range(len(params))],
                "params": params, "ret": ret, "cleanup": 0, "result": None if return_kind(ret) is None else "EAX",
                "name": name, "prototype": row["prototype"].strip(), "call": call, "vostok": vostok}
    if call in GIVEN:
        if row["va"].strip() != "-" or row["arguments"].strip() != "-":
            raise Refused(f"{name}: a {call} function's va and arguments are \"-\" ({GIVEN[call][0]}, its prototype's)")
        if not re.fullmatch(r"engine_[a-z0-9_]+", name) or name != row["symbol"]:
            raise Refused(f"{row['symbol']}: the prototype names {name}; a symbol is engine_<what>")
        if call == "method" and (not params or "*" not in params[0][0]):
            raise Refused(f"{name}: a method's first argument must be its object pointer")
        registers = ["ECX"] if GIVEN[call][0] == "thiscall" and params else []
        stack = len(params) - len(registers)
        result = {None: None, "word": "EAX", "float": "ST0", "u64": "EDX:EAX"}[return_kind(ret)]
        return {"symbol": name, "va": None, "args": registers + [f"ESP+{4 * i + 4}" for i in range(stack)],
                "params": params, "ret": ret, "cleanup": 0 if GIVEN[call][0] == "cdecl" else 4 * stack,
                "result": result, "name": GIVEN[call][1],
                "prototype": row["prototype"].strip(), "call": call, "vostok": vostok}
    va = number(row["va"])
    if name != row["symbol"] or not re.fullmatch(r"engine_[a-z0-9_]+", name):
        raise Refused(f"{row['symbol']}: the prototype names {name}; a symbol is engine_<what>")
    if call not in CALLS:
        raise Refused(f"{name}: call {call!r}, one of {', '.join(CALLS)}")
    if call == "import":
        if row["arguments"].strip() != "-":
            raise Refused(f"{name}: an import's arguments are \"-\" (stdcall, its prototype's)")
        return {"symbol": name, "va": va, "args": [f"ESP+{4 * i + 4}" for i in range(len(params))], "params": params,
                "ret": ret, "cleanup": 4 * len(params), "result": None if return_kind(ret) is None else "EAX",
                "name": "an import (the IAT slot)", "prototype": row["prototype"].strip(), "call": call,
                "vostok": vostok}
    tokens = [] if row["arguments"].strip() == "-" else [a.partition(":") for a in row["arguments"].split()]
    if any(not word for _, _, word in tokens):
        raise Refused(f"{name}: each argument is LOCATION:word (a word of the re-kit's role there)")
    args, words = [location(a) for a, _, _ in tokens], [word for _, _, word in tokens]
    if len(args) != len(params) or len(set(args)) != len(args):
        raise Refused(f"{name}: {len(params)} parameters, {len(args)} locations (each once)")
    rows = rows_of(va, abi, inputs)
    if not rows["names"] and not rows["cleanups"]:
        raise Refused(f"{name}: no re-kit row of {va:#x}")
    if set(args) != rows["locations"]:
        raise Refused(f"{name}: the arguments {sorted(args)} are not the re-kit's {sorted(rows['locations'])} "
                      f"for {va:#x}")
    fits = lambda word, at: any(re.search(rf"(?<![\w]){re.escape(word)}(?![\w])", role, re.I)
                                for role in rows["roles"].get(at, ()))
    for i, (param, at, word) in enumerate(zip(params, args, words)):
        if not fits(word, at):
            raise Refused(f"{name}: {param[1]} is in {at}, but no re-kit role of {at} for {va:#x} says {word!r} "
                          f"({' | '.join(rows['roles'].get(at, ()))})")
        for j in range(i + 1, len(args)):
            if fits(word, args[j]) and fits(words[j], at):
                raise Refused(f"{name}: {word!r} and {words[j]!r} fit both {at} and {args[j]}: words that tell "
                              "the two apart")
    slots = sorted(int(a[4:]) for a in args if a.startswith("ESP+"))
    if slots != list(range(4, 4 * len(slots) + 4, 4)):
        raise Refused(f"{name}: the stack slots {slots} have a gap")
    if len(rows["cleanups"]) != 1:
        raise Refused(f"{name}: abi.tsv gives {sorted(rows['cleanups']) or 'no'} cleanup for {va:#x}; one is needed")
    cleanup = rows["cleanups"].pop()
    if cleanup % 4 or cleanup > 4 * len(slots):
        raise Refused(f"{name}: {va:#x} pops {cleanup} bytes; the rows have {4 * len(slots)} bytes of stack")
    kind = return_kind(ret)
    result = None
    if kind is not None:
        if len(rows["results"]) != 1:
            raise Refused(f"{name}: returns {ret}, abi.tsv gives {sorted(rows['results']) or 'no'} result")
        result = rows["results"].pop()
        fits = {"word": ("EAX", "AX", "AL"), "u64": ("EDX:EAX",), "float": ("XMM0", "ST0")}[kind]
        if result not in fits:
            raise Refused(f"{name}: returns {ret}, but {va:#x}'s result is {result}")
        if result == "ST0" and call in THUNKED:
            raise Refused(f"{name}: returns {ret} in ST0; call it directly (cdecl or stdcall), not through a thunk")
    if call != "thunk":
        stack = [f"ESP+{4 * i + 4}" for i in range(len(args) - (call == "thiscall"))]
        if args != (["ECX"] if call == "thiscall" else []) + stack \
                or cleanup != (0 if call == "cdecl" else 4 * len(stack)) \
                or result not in (None, "EAX", "AX", "AL", "ST0"):
            raise Refused(f"{name}: not {call} ({describe_args(params, args)}; pops {cleanup}; {result})")
        if result == "AL" and not re.fullmatch(r"(unsigned )?char", ret.strip()):
            raise Refused(f"{name}: called directly, its result is AL only: the prototype returns unsigned char")
        if result == "AX" and ret.strip() != "unsigned short":
            raise Refused(f"{name}: called directly, its result is AX only: the prototype returns unsigned short")
    return {"symbol": name, "va": va, "args": args, "params": params, "ret": ret, "cleanup": cleanup,
            "result": result, "name": sorted(rows["names"])[0] if rows["names"] else "",
            "prototype": row["prototype"].strip(), "call": call, "vostok": vostok}


def com_method(row, name, params, ret, vostok):
    """A `com` row: a method of a system DLL's COM interface, stdcall with
    `this` the first stack argument, through `[[this]+slot]`."""
    match = COM.fullmatch(row["va"].strip())
    if not match:
        raise Refused(f"{name}: a COM method's va {row['va']!r} is <Interface>+<slot> (ID3D11DeviceContext+0x3c)")
    interface, slot = match.group(1), number(match.group(2))
    if slot % 4 or not 8 <= slot < 0x400:
        raise Refused(f"{name}: {row['va']}: a method's slot is a multiple of 4, Release (8) or past IUnknown's three, "
                      "under 0x400")
    if name != row["symbol"] or not re.fullmatch(r"engine_[a-z0-9_]+", name):
        raise Refused(f"{row['symbol']}: the prototype names {name}; a symbol is engine_<what>")
    if row["arguments"].strip() != "-":
        raise Refused(f"{name}: a COM method's arguments are \"-\" (stdcall, `this` first: its prototype's)")
    if not params or not params[0][0].strip().endswith("*"):
        raise Refused(f"{name}: a COM method's first parameter is the interface pointer (`this`)")
    if return_kind(ret) not in (None, "word"):
        raise Refused(f"{name}: a COM method returns nothing or a word (an HRESULT) in EAX")
    return {"symbol": name, "va": None, "args": [f"ESP+{4 * i + 4}" for i in range(len(params))], "params": params,
            "ret": ret, "cleanup": 4 * len(params), "result": None if return_kind(ret) is None else "EAX",
            "name": f"{interface}+{slot:#x}", "prototype": row["prototype"].strip(), "call": "com",
            "vostok": vostok, "com": (interface, slot)}


def describe_args(params, args):
    return ", ".join(f"{p[1]} {a}" for p, a in zip(params, args)) or "no arguments"


def every_function(spec=None, abi=None, inputs=None, vtables=None):
    """Every row of the spec, checked."""
    spec = read_tsv(SPEC) if spec is None else spec
    abi = read_tsv(REKIT / "abi.tsv") if abi is None else abi
    inputs = read_tsv(REKIT / "abi_inputs.tsv") if inputs is None else inputs
    vtables = read_tsv(REKIT / "vtables.tsv") if vtables is None else vtables
    out = [function(row, abi, inputs, vtables) for row in spec]
    names = [f["symbol"] for f in out]
    if len(set(names)) != len(names):
        raise Refused("a symbol twice")
    return out


def functions(spec=None, abi=None, inputs=None, vtables=None):
    """The rows called through a thunk (what check_engine_026g.py proves)."""
    return [f for f in every_function(spec, abi, inputs, vtables) if f["call"] in THUNKED]


FIELD_TYPES = {"u8": 1, "u16": 2, "u32": 4, "i32": 4, "f32": 4}
# An `::image` row's VA: inside the exe's image (its data sections).
IMAGE_LOW, IMAGE_HIGH = 0x10000, 0xA429000          # through .data (its zero-filled tail too) and the patches' `.srpd` (patch 45's state: the NASM-Rust interface)
KIND = r"[a-z][a-z0-9_]*(?:::[a-z][a-z0-9_]*)+"
# a field's type: a plain value; `ptr<kind>` (a pointer to one, 0 none) or
# `ptr<u8>`, `ptr<u32>` or `ptr<f32>` (to plain data: a C string, a buffer, a mesh's indices, matrices);
# `obj<kind>` (one inside the object at the offset); `size` (the offset is the kind's size: its array's
# stride, our own room for one).
PLAIN = ("u8", "u32", "f32")
TYPED = re.compile(rf"(ptr|obj)<({KIND}|{'|'.join(PLAIN)})>")


def module_of(kind):
    return kind.rpartition("::")[2]


def camel(name):
    return "".join(part[:1].upper() + part[1:] for part in name.split("_"))


def fields(path=None):
    """fields_026g.tsv's rows: [{kind, module, field, offset, type, of, target, about}]: `of` is "value"
    (`type` a plain one), "ptr", "data" (a ptr of PLAIN), "obj" or "size"; `target` the kind a ptr or obj
    names."""
    out, seen, sized = [], set(), set()
    for row in read_tsv(FIELDS if path is None else path):
        kind, field, kind_type = row["kind"].strip(), row["field"].strip(), row["type"].strip()
        module = module_of(kind)
        offset = number(row["offset"])
        image = module == "image"
        low, high = (IMAGE_LOW, IMAGE_HIGH) if image else (-0x4000, 0x1000000)
        typed = TYPED.fullmatch(kind_type)
        of, target = ("value", None) if kind_type in FIELD_TYPES else ("size", None) if kind_type == "size" \
            else (("data" if typed.group(2) in PLAIN else typed.group(1)), typed.group(2)) if typed else (None, None)
        if of == "obj" and target in PLAIN:
            of = None
        align = FIELD_TYPES.get(kind_type, 4) if of != "size" else 1
        if not re.fullmatch(KIND, kind) or not re.fullmatch(r"[a-z][a-z0-9_]*", field) or of is None \
                or not low <= offset < high or offset % align or (module, field) in seen \
                or (image and of not in ("value", "obj")) or (of == "size" and (offset <= 0 or module in sized)):
            raise Refused(f"fields_026g.tsv: {row}: a kind (a::b), a field (snake case, once), an offset "
                          f"from -0x4000 to under 0x1000000 (an image VA for ::image) aligned to its type, a type "
                          f"of {', '.join(FIELD_TYPES)}, ptr<kind>, a ptr of {', '.join(PLAIN)}, obj<kind> or size (a kind's, "
                          "once, not an image's)")
        seen.add((module, field))
        if of == "size":
            sized.add(module)
        out.append({"kind": kind, "module": module, "field": field, "offset": offset, "type": kind_type,
                    "of": of, "target": target, "about": row["about"].strip()})
    return out


def kinds(fields_):
    """{module: {kind, type, size, fields}} of every kind a row names or points to (not the image): one
    Rust handle each, named for the kind's last part, which is the kind's C tag in a prototype too."""
    out = {}
    for name in [x["kind"] for x in fields_] + [x["target"] for x in fields_ if x["of"] in ("ptr", "obj")]:
        module = module_of(name)
        if module == "image":
            continue
        if module in out and out[module]["kind"] != name:
            raise Refused(f"fields_026g.tsv: {out[module]['kind']} and {name}: two kinds of one name")
        out.setdefault(module, {"kind": name, "type": camel(module), "size": None, "fields": []})
    for x in fields_:
        if x["module"] == "image":
            continue
        if x["of"] == "size":
            out[x["module"]]["size"] = x
        else:
            out[x["module"]]["fields"].append(x)
    return out


def site_holds(kinds_, path=None):
    """sites_026g.tsv's `holds`, what each site's registers hold: [(site, va, what, [(name, location,
    module)])], a location a register (EAX..EBP) or ESP (the site's own), each `name=LOCATION:kind`, or
    `name=REGISTER:u32` (module None: the register's value itself)."""
    out = []
    for row in read_tsv(SITES if path is None else path):
        text = (row.get("holds") or "").strip()
        if text in ("", "-"):
            continue
        holds = []
        for token in text.split():
            match = re.fullmatch(rf"([a-z][a-z0-9_]*)=(EAX|ECX|EDX|EBX|ESP|EBP|ESI|EDI):({KIND}|u32)", token)
            value = match is not None and match.group(3) == "u32"
            if not match or (value and match.group(2) == "ESP") \
                    or (not value and (module_of(match.group(3)) not in kinds_
                                       or kinds_[module_of(match.group(3))]["kind"] != match.group(3))) \
                    or match.group(1) in [h[0] for h in holds]:
                raise Refused(f"sites_026g.tsv: {row['site']}: holds {token!r}: name=REGISTER:kind, a kind of "
                              "fields_026g.tsv, or name=REGISTER:u32 (not ESP), each name once")
            holds.append((match.group(1), match.group(2), None if value else module_of(match.group(3))))
        out.append((row["site"].strip(), None if row["va"].strip() == "-" else number(row["va"]),
                    row["what"].strip(), holds))
    return out


def raw_type(kind, tags, prefix=""):
    """The `raw` layer's Rust type of a C type: a pointer to a struct whose tag is a kind of
    fields_026g.tsv is that kind's handle (`Option<Handle>`: C may pass or return 0), a pointer to one
    a pointer to such an Option; anything else as rust_type."""
    tokens = re.findall(r"\*|[A-Za-z_]\w*", kind)
    words = [t for t in tokens if t not in ("*", "const")]
    stars = tokens.count("*")
    if words[:1] == ["struct"] and len(words) == 2 and words[1] in tags and stars in (1, 2):
        handle = f"Option<{prefix}{camel(words[1])}>"
        return handle if stars == 1 else f"*mut {handle}"
    return rust_type(kind)


def describe(f):
    if f["call"] == "arena":
        return "a C function linked in the arena"
    if f["call"] in GIVEN:
        return "a function at the address of {1} ({0})".format(*GIVEN[f["call"]])
    if f["call"] == "import":
        return f"the IAT slot {f['va']:#x} (an import, stdcall)"
    where = describe_args(f["params"], f["args"])
    if f["call"] == "com":
        return (f"COM {f['name']} (stdcall through the interface's vtable): {where}; pops {f['cleanup']}"
                + (f"; {f['result']}" if f["result"] else ""))
    if f["call"] == "virtual":
        base, slot, found = f["virtual"]
        bodies = sorted({va for _, va, _ in found})
        return (f"virtual {base}+{slot:#x} ({len(found)} vtables of vtables.tsv: "
                f"{', '.join(f'{va:#x}' for va in bodies)}): {where}; "
                f"pops {f['cleanup']}" + (f"; {f['result']}" if f["result"] else ""))
    return (f"{f['va']:#x} {f['name'] or '(unnamed)'}: {where}; pops {f['cleanup']}"
            + (f"; {f['result']}" if f["result"] else "")
            + ("" if f["call"] == "thunk" else f"; {f['call']}, called directly"))


GENERATED = "generated by engine_026g.py from engine_026g.tsv and tools/re-kit/v026g/abi*.tsv: do not edit"


def thunk(f):
    """The thunk's NASM lines."""
    lines = [f"{f['symbol']}:", f"    ; {describe(f)}"]
    lines += [f"    push {r}" for r in SAVED]
    frame = 4 * len(SAVED) + 4                         # the first cdecl argument, from esp
    stack = sorted(((int(a[4:]), i) for i, a in enumerate(f["args"]) if a.startswith("ESP+")), reverse=True)
    pushed = 0
    for slot, i in stack:
        lines.append(f"    push dword [esp + {frame + 4 * i + pushed}]   ; {f['params'][i][1]} -> {slot}")
        pushed += 4
    for i, a in enumerate(f["args"]):
        if not a.startswith("ESP+"):
            lines.append(f"    mov {a.lower()}, [esp + {frame + 4 * i + pushed}]   ; {f['params'][i][1]}")
    if f["call"] == "virtual":                       # thiscall: `this` in ECX, its vtable first
        lines += ["    mov eax, [ecx]                   ; this's vtable",
                  f"    call [eax + {f['virtual'][1]:#x}]"]
    elif f["call"] == "com":                         # stdcall: `this` the first stack argument, pushed last
        lines += ["    mov eax, [esp]                   ; this",
                  "    mov eax, [eax]                   ; its vtable",
                  f"    call [eax + {f['com'][1]:#x}]"]
    else:
        lines.append(f"    call {f['va']:#x}")
    left = pushed - f["cleanup"]
    if left:
        lines.append(f"    add esp, {left}                  ; the caller's part of the stack")
    if f["result"] == "AL":
        lines.append("    movzx eax, al")
    elif f["result"] == "AX":
        lines.append("    movzx eax, ax")
    elif f["result"] == "XMM0":
        lines += ["    sub esp, 4", "    movss [esp], xmm0", "    fld dword [esp]", "    add esp, 4"]
    lines += [f"    pop {r}" for r in reversed(SAVED)]
    lines.append("    ret")
    return lines


def asm_text(fs):
    """`fs`: every row; a thunk for each called through one, the address of
    each other (a direct function's VA, an import's IAT slot)."""
    fs = [f for f in fs if f["call"] not in (*GIVEN, "arena")]
    thunks = [f for f in fs if f["call"] in THUNKED]
    lines = [f"; The engine-function library ({GENERATED}).",
             "; A thunk per function, each a global symbol: cdecl in, the engine's",
             "; registers and stack out (engine_026g.py). The arena's block engine.code.",
             "; A function called directly (or an import) is its address alone.",
             "bits 32", "section .text"]
    lines += [f"global {f['symbol']}" for f in fs]
    for f in fs:
        if f["call"] not in THUNKED:
            lines.append(f"{f['symbol']} equ {f['va']:#x}   ; {describe(f)}")
    for i, f in enumerate(thunks):
        lines += [""] + (["    align 16, db 0xCC"] if i else []) + thunk(f)
    return "\n".join(lines) + "\n"


def header_text(fs):
    fs = [f for f in fs if f["call"] not in GIVEN]
    tags = sorted({t for f in fs for t in re.findall(r"\bstruct\s+(\w+)", f["prototype"])})
    lines = [f"/* The engine-function library ({GENERATED}).",
             " *",
             " * Ordinary cdecl functions: each a thunk in `.srpx` (block engine.code, linked",
             " * by link_026g.py: a call names the function, the link gives its address) that",
             " * calls the game's function with its arguments where the game's compiler put",
             " * them (re-kit abi_inputs.tsv) and pops what it pops (abi.tsv). Each",
             " * declaration's comment is the real function's VA, name and shape. */",
             "#ifndef ENGINE_026G_H", "#define ENGINE_026G_H", ""]
    lines += [f"struct {t};" for t in tags] + ([""] if tags else [])
    for f in fs:
        declaration = f["prototype"]
        if f["call"] in ("stdcall", "cdecl", "thiscall"):
            declaration = declaration.replace(f["symbol"] + "(", f"__attribute__(({f['call']})) {f['symbol']}(", 1)
        elif f["call"] == "import":
            ret, _, params = parse_prototype(f["prototype"])
            declaration = (f"extern {ret} (__attribute__((stdcall)) *const {f['symbol']})("
                           + (", ".join(f"{k} {n}" for k, n in params) or "void") + ")")
        lines += [f"/* {describe(f)} */", f"{declaration};", ""]
    lines.append("#endif")
    return "\n".join(lines) + "\n"


def include_text(fs):
    fs = [f for f in fs if f["call"] not in GIVEN]
    lines = [f"; The engine-function library's functions ({GENERATED}).",
             "; cdecl: push the arguments right to left, call, add esp, 4 x their count;",
             "; EBX, ESI, EDI and EBP are kept, EAX, ECX and EDX are not. The link gives",
             "; each its address."]
    for f in fs:
        how = {"thunk": [], "virtual": [], "com": [], "import": ["; `call [symbol]`: stdcall, it pops its arguments"]}.get(
            f["call"], [f"; {f['call']}: push (and ECX for thiscall) as that convention says"])
        lines += [f"; {f['prototype']}", f"; {describe(f)}"] + how + [f"extern {f['symbol']}"]
    return "\n".join(lines) + "\n"


RUST_BASES = {"void": "c_void", "char": "u8", "unsigned char": "u8", "unsigned short": "u16", "unsigned int": "u32", "float": "f32",
              "unsigned long long": "u64"}
# C parameter names that are Rust keywords: written as raw identifiers.
RUST_KEYWORDS = {"as", "async", "await", "box", "break", "const", "continue", "crate", "dyn", "else", "enum",
                 "extern", "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move",
                 "mut", "pub", "ref", "return", "static", "struct", "trait", "true", "type", "unsafe", "use",
                 "where", "while", "yield"}


def rust_type(kind):
    """The Rust type of a C type of the library's prototypes: the base
    (a struct is c_void) with a `*const` or `*mut` for each `*`, by the
    constness of what it points to."""
    tokens = re.findall(r"\*|[A-Za-z_]\w*", kind)
    stars = [i for i, t in enumerate(tokens) if t == "*"]
    base_tokens = tokens[:stars[0]] if stars else tokens
    const = "const" in base_tokens
    words = [t for t in base_tokens if t != "const"]
    base = "c_void" if words[:1] == ["struct"] else RUST_BASES.get(" ".join(words))
    if base is None or (base == "c_void" and not stars):
        raise Refused(f"type {kind!r}: no Rust type for it")
    out = base
    for i in stars:
        out = ("*const " if const else "*mut ") + out
        const = i + 1 < len(tokens) and tokens[i + 1] == "const"
    return out


#: what a function is called that our own Rust stands in place of, where nothing asks whether it does (`direct`)
NATIVE = "_native"


def rust_functions(fs, tags=(), direct=frozenset()):
    """The extern declarations of every function (a thunk's cdecl, or the function's own convention) and
    the imports, a pointer to a struct of `tags` its handle (raw_type). One of `direct` (symbols) is
    declared as `<symbol>_native`: the crate has a function of that symbol's name which calls our own code
    where that stands in the game's place (hooks_026g.py, direct_calls)."""
    lines = []

    def signature(f):
        params = ", ".join(f"{'r#' if name in RUST_KEYWORDS else ''}{name}: {raw_type(kind, tags)}"
                           for kind, name in f["params"])
        ret = "" if return_kind(f["ret"]) is None else f" -> {raw_type(f['ret'], tags)}"
        return params, ret
    for abi in ("C", "stdcall", "cdecl", "thiscall"):
        group = [f for f in fs if {"thunk": "C", "virtual": "C", "com": "C", "arena": "C"}.get(f["call"], f["call"]) == abi]
        if group:
            lines += ["", "#[allow(dead_code)]", f'unsafe extern "{abi}" {{']
            for f in group:
                params, ret = signature(f)
                lines.append(f"    /// {describe(f)}")
                if f["symbol"] in direct:
                    lines += [f'    #[link_name = "{f["symbol"]}"]', f"    pub fn {f['symbol']}{NATIVE}({params}){ret};"]
                else:
                    lines.append(f"    pub fn {f['symbol']}({params}){ret};")
            lines.append("}")
    for f in (f for f in fs if f["call"] in GIVEN):
        params, ret = signature(f)
        types = ", ".join(raw_type(kind, tags) for kind, _ in f["params"])
        names = ", ".join(f"{'r#' if name in RUST_KEYWORDS else ''}{name}" for _, name in f["params"])
        lines += ["", f"/// {describe(f)}: {f['prototype']}", "///", "/// # Safety",
                  f"/// `function` is that function ({GIVEN[f['call']][1]}).",
                  # the arguments are the Windows function's own (CreateFileW has seven), and the function
                  "#[allow(dead_code, clippy::too_many_arguments)]" if len(f["params"]) >= 7 else "#[allow(dead_code)]",
                  "#[inline(always)]",
                  f"pub unsafe fn {f['symbol']}{NATIVE if f['symbol'] in direct else ''}"
                  f"(function: NonNull<c_void>{', ' if params else ''}{params}){ret} {{",
                  f'    let function = unsafe {{ core::mem::transmute::<*mut c_void, unsafe extern "{GIVEN[f["call"]][0]}" fn({types}){ret}>(function.as_ptr()) }};',
                  f"    unsafe {{ function({names}) }}", "}"]
    imports = [f for f in fs if f["call"] == "import"]
    if imports:
        lines += ["", "#[allow(dead_code, non_upper_case_globals)]", 'unsafe extern "C" {']
        for f in imports:
            params, ret = signature(f)
            types = ", ".join(raw_type(kind, tags) for kind, _ in f["params"])
            lines += [f"    /// {describe(f)}: {f['prototype']}",
                      f'    pub static {f["symbol"]}: unsafe extern "stdcall" fn({types}){ret};']
        lines.append("}")
    return lines


def rust_text(fs):
    """The library's Rust declarations (C's types, a struct `c_void`), for a crate that calls the
    functions as C does (research_arena); the Rust patches' crate has its typed `raw` (raw_text)."""
    lines = [f"// The engine-function library's Rust declarations ({GENERATED}).",
             "//",
             "// The game's functions as the link gives them: a thunk (cdecl, block",
             "// engine.code) or the function itself in its own convention; the",
             "// imports (their IAT slots, delay-loaded ones too). C's types: research_arena's.",
             "// The Rust patches (rust/patches) have their typed `raw` layer instead,",
             "// raw_026g.rs (rust_patches.md).",
             "",
             "#[allow(unused_imports)]",
             "use core::ffi::c_void;"]
    return "\n".join(lines + rust_functions([f for f in fs if f["call"] not in GIVEN])) + "\n"


SAFETY_ALIVE = "`self` is alive (its fields are its kind's: the type says so)."


def raw_kind(k, kinds_):
    """A kind's handle: the newtype, its accessors, its size's array and storage."""
    t, name = k["type"], k["kind"]
    # an accessor is named as its field (`from_network`), never as a conversion
    lines = ["", f"/// A {name} (fields_026g.tsv): a pointer to one, never 0. Made only here: by a typed field,",
             "/// a function's typed result or a site's typed register (sites_026g.tsv `holds`).",
             "#[repr(transparent)]", "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
             f"pub struct {t}(NonNull<c_void>);", "", "#[allow(dead_code, clippy::wrong_self_convention)]",
             f"impl {t} {{",
             "    /// Its address as a value (an id, a compare): never read through.",
             "    #[inline(always)]",
             "    pub fn address(self) -> u32 {", "        self.0.as_ptr() as usize as u32", "    }", "",
             "    /// The one at an address in memory we lay out ourselves, None at 0.", "    ///", "    /// # Safety",
             f"    /// There is a {name}, or room for one that is being made.", "    #[inline(always)]",
             "    pub unsafe fn at_address(address: u32) -> Option<Self> {",
             "        NonNull::new(address as usize as *mut c_void).map(Self)", "    }"]
    for x in k["fields"]:
        off = x["offset"]
        at = f"+{off:#x}" if off >= 0 else f"-{-off:#x}"
        place = f"self.0.byte_add({off:#x})" if off >= 0 else f"self.0.byte_sub({-off:#x})"
        doc = ["", f"    /// {at} ({x['type']}): {x['about']}", "    ///", "    /// # Safety",
               f"    /// {SAFETY_ALIVE}", "    #[inline(always)]"]
        if x["of"] == "value":
            lines += doc + [f"    pub unsafe fn {x['field']}(self) -> *mut {x['type']} {{",
                            f"        unsafe {{ {place}.cast::<{x['type']}>().as_ptr() }}", "    }"]
        elif x["of"] == "obj":
            lines += doc + [f"    pub unsafe fn {x['field']}(self) -> {kinds_[module_of(x['target'])]['type']} {{",
                            f"        {kinds_[module_of(x['target'])]['type']}(unsafe {{ {place} }})", "    }"]
        else:
            value = f"*mut {x['target']}" if x["of"] == "data" else f"Option<{kinds_[module_of(x['target'])]['type']}>"
            lines += doc + [f"    pub unsafe fn {x['field']}(self) -> {value} {{",
                            f"        unsafe {{ {place}.cast::<{value}>().read_volatile() }}", "    }"]
            # a kind we have room for (one we fill), or a game object's pointer a patch
            # rebinds (patch 85's install): written as its handle, never a bare number
            lines += doc + [f"    pub unsafe fn set_{x['field']}(self, value: {value}) {{",
                            f"        unsafe {{ {place}.cast::<{value}>().write_volatile(value) }}", "    }"]
    size = k["size"]
    if size:
        n = size["offset"]
        lines += ["",
                  f"    /// {size['offset']:#x} bytes: {size['about']}",
                  f"    pub const SIZE: usize = {n:#x};",
                  "",
                  "    /// The `index`th of an array of them that starts at this one.",
                  "    ///", "    /// # Safety", "    /// The array has more than `index`.",
                  "    #[inline(always)]",
                  "    pub unsafe fn at(self, index: usize) -> Self {",
                  "        Self(unsafe { self.0.byte_add(index * Self::SIZE) })", "    }",
                  "",
                  "    /// Which of an array that starts at `first` this one is (None before `first`, or between two).",
                  "    #[inline(always)]",
                  "    pub fn index_from(self, first: Self) -> Option<usize> {",
                  "        let offset = (self.0.as_ptr() as usize).checked_sub(first.0.as_ptr() as usize)?;",
                  "        offset.is_multiple_of(Self::SIZE).then_some(offset / Self::SIZE)", "    }"]
    lines.append("}")
    if size:
        n = size["offset"]
        lines += ["", f"/// Room of ours for {name}s ({n:#x} bytes, aligned to 4), zeroed: a local the game fills,",
                  "/// or one we fill for it.",
                  "#[repr(C, align(4))]", f"pub struct {t}Storage([u8; {n:#x}]);", "",
                  "#[allow(dead_code)]", f"impl {t}Storage {{",
                  "    pub const fn zeroed() -> Self {", f"        Self([0; {n:#x}])", "    }", "",
                  "    /// The one this room holds (alive while the room is).",
                  "    #[inline(always)]",
                  f"    pub fn handle(&mut self) -> {t} {{", f"        {t}(NonNull::from(self).cast())", "    }", "",
                  "    /// The one in a room nothing was written to yet: a byte of it is read only once it was written.",
                  "    #[inline(always)]",
                  f"    pub fn unwritten(room: &mut core::mem::MaybeUninit<Self>) -> {t} {{",
                  f"        {t}(NonNull::from(room).cast())", "    }", "",
                  "    /// The first of these rooms, an array of them (None when there is none).",
                  "    #[inline(always)]",
                  f"    pub fn first(rooms: &mut [Self]) -> Option<{t}> {{",
                  f"        (!rooms.is_empty()).then(|| {t}(NonNull::from(rooms).cast()))", "    }",
                  "}"]
    return lines


def raw_text(fs, fields_, sites=None, direct=frozenset()):
    """The Rust patches' `raw` layer: a handle per kind (fields_026g.tsv) with its fields, the functions
    typed by those handles, the image's data, and what each lohook site's registers hold. The functions
    of `direct` are the crate's own of the same names (rust_functions)."""
    kinds_ = kinds(fields_)
    holds = site_holds(kinds_, sites)
    lines = [f"// The Rust patches' `raw` layer ({GENERATED}; fields_026g.tsv and",
             "// sites_026g.tsv's `holds`).",
             "//",
             "// The only layer that knows the game's memory: a handle per kind, a",
             "// `#[repr(transparent)]` pointer (never 0) with an accessor per field of",
             "// its own (a value's place, a pointer's kind, an object inside it); the",
             "// game's functions typed by those handles (a thunk, cdecl, block",
             "// engine.code, or the function in its own convention; the imports);",
             "// the image's data; what a lohook site's registers hold. A handle is",
             "// made here alone: from a typed field, a function's result or a site's",
             "// register. Unsafe, no logic: only `vostok` uses it (rust_patches.md).",
             "",
             "#[allow(unused_imports)]",
             "use core::ffi::c_void;",
             "#[allow(unused_imports)]",
             "use core::ptr::NonNull;"]
    lines += rust_functions(fs, set(kinds_), direct)
    if direct:
        lines += ["", "// The game's functions that our own code stands in place of: a call of ours goes to that code, and to the",
                  "// game's address only where it is not there (a method of another class, a function that a list keeps).",
                  "#[allow(unused_imports)]",
                  "pub use crate::vostok::direct::{" + ", ".join(sorted(direct)) + "};"]
    for module in kinds_:
        lines += raw_kind(kinds_[module], kinds_)
    images = [x for x in fields_ if x["module"] == "image"]
    if images:
        lines += ["", "/// The image's data: VAs of the game's (fields_026g.tsv, the kinds ending in ::image).",
                  "#[allow(dead_code)]", "pub mod image {", "    #[allow(unused_imports)]", "    use super::*;"]
        for x in images:
            lines += ["", f"    /// {x['offset']:#x} ({x['type']}, {x['kind']}): {x['about']}"]
            if x["of"] == "value":
                lines.append(f"    pub const {x['field'].upper()}: u32 = {x['offset']:#x};")
            else:
                t = kinds_[module_of(x["target"])]["type"]
                lines += ["    #[inline(always)]", f"    pub fn {x['field']}() -> {t} {{",
                          f"        // SAFETY: an image VA, not 0.",
                          f"        {t}(unsafe {{ NonNull::new_unchecked({x['offset']:#x} as *mut c_void) }})", "    }"]
        lines.append("}")
    lines += ["", "/// A general-purpose register at a hook's site.", "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
              "pub enum Register {", "    Eax,", "    Ecx,", "    Edx,", "    Ebx,", "    Esp,", "    Ebp,", "    Esi,",
              "    Edi,", "}", "",
              "/// The machine at a lohook's site (vostok's `Context`): what a site's typed registers are read from.",
              "pub trait Machine {", "    /// A register as the hook's entry saved it.",
              "    fn register(&self, register: Register) -> u32;",
              "    /// ESP as the site's own code has it (not the entry's).", "    fn site_esp(&self) -> u32;", "}",
              "", "/// What each lohook site's registers hold (sites_026g.tsv's `holds`), as handles.",
              "#[allow(dead_code)]", "pub mod site {", "    #[allow(unused_imports)]", "    use super::*;"]
    for site, va, what, regs in holds:
        lines += ["", f"    /// {site} ({'our entry' if va is None else f'{va:#x}'}): {what}", f"    pub mod {site.replace('.', '_')} {{",
                  "        #[allow(unused_imports)]", "        use super::*;"]
        for name, location, module in regs:
            if module is None:
                lines += ["", f"        /// {location}: a u32 value.",
                          "        ///", "        /// # Safety", "        /// `machine` is at this site.",
                          "        #[inline(always)]",
                          f"        pub unsafe fn {name}(machine: &impl Machine) -> u32 {{",
                          f"            machine.register(Register::{location.title()})", "        }"]
                continue
            t = kinds_[module]["type"]
            value = "machine.site_esp()" if location == "ESP" else f"machine.register(Register::{location.title()})"
            lines += ["", f"        /// {'the site' + chr(39) + 's ESP' if location == 'ESP' else location}: "
                          f"a {kinds_[module]['kind']} (None for 0).",
                      "        ///", "        /// # Safety", "        /// `machine` is at this site.",
                      "        #[inline(always)]",
                      f"        pub unsafe fn {name}(machine: &impl Machine) -> Option<{t}> {{",
                      f"            NonNull::new({value} as usize as *mut c_void).map({t})", "        }"]
        lines.append("    }")
    lines.append("}")
    return "\n".join(lines) + "\n"


def assemble(text, va=0x10000000, tools=None):
    """The library of `text` (an engine_026g.asm) linked alone at `va`:
    (va, its bytes, {symbol: VA})."""
    with tempfile.TemporaryDirectory(prefix="srp-engine-") as temporary:
        source = Path(temporary) / "engine_026g.asm"
        source.write_text(text)
        block = linker.ArenaBlock("engine.code", "code", 0x1000, (str(source),))
        linked = linker.link([block], va, 0x100000, tools)
    return linked.va, linker.block_bytes(linked, "engine.code"), linked.symbols


def outputs(spec=None, abi=None, inputs=None, vtables=None, direct=frozenset()):
    """{path: bytes} of the five files. `direct`: the symbols our own Rust calls without the game's address
    (hooks_026g.py, direct_symbols)."""
    fs = every_function(spec, abi, inputs, vtables)
    return {HEADER: header_text(fs).encode(), INCLUDE: include_text(fs).encode(), ASM: asm_text(fs).encode(),
            RUST: rust_text(fs).encode(), RAW: raw_text(fs, fields(), direct=direct).encode()}


if __name__ == "__main__":
    raise SystemExit(f"{__file__}: its files are written by every build (python link_026g.py --generate)")
