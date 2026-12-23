"""Builds the Skhid launcher in memory from the original and checks the
result, without running it and without writing into the game folder.

    cd srp-026g/client-patches/launcher
    python selftest_launcher_026g.py <game>/binaries/x86/survarium_launcher.exe

Checks:
 1. every byte that differs from the original is in a place the README
    names: nothing else was touched;
 2. the file is a well-formed PE again: six sections, the new one where the
    image ended, the checksum right, no signature left, nothing after the
    last section;
 3. the jump in registry_key::get_string lands on the new code, and the new
    code comes back to the byte after the replaced instructions; the same
    for the Enter key's jump in the message loop; each language site and
    each site of the Allow torrent box (patch 15) and of the Relay row
    (16), of the file count (17), the perf menu (18) and OFFLINE (19) calls
    or jumps to its entry, and each entry jumps into the new
    code; message 0A's dispatch entry is the relay row's, still relocated;
 4. the two addresses the launcher opens are the site's, where their
    operands point, and the operands are still relocated;
 5. no relocation touches a changed instruction (but the five disabled ones);
 6. no address of the game's old sites is left in the file;
 7. all original native artwork and localized text resources are unchanged,
    but string 0xC3 of the five string tables: OFFLINE's caption.
"""

import hashlib
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import patch_launcher_026g as L  # noqa: E402
P = L.P

SITE = "https://selftest.example/srp"


def ranges_of_the_patch(original, patched, section_size):
    """[(file offset, length, what)]: every place the patch may differ."""
    image = L.Image(bytearray(original))
    headers = P.Headers(original)
    allowed = []
    for va, expected, new, what in L.PATCHES:
        allowed.append((image.offset(va, 1), len(bytes.fromhex(new)), what))
    allowed.append((image.offset(L.NO_VERSION[0], 1), len(bytes.fromhex(L.NO_VERSION[2])), "no version"))
    allowed.append((image.offset(L.GET_STRING[0], 1), len(L.GET_STRING[1]), "get_string hook"))
    allowed.append((image.offset(L.ENTER_KEY[0], 1), len(L.ENTER_KEY[1]), "Enter key hook"))
    for va, expected, _, what in L.ENTRY_HOOKS:
        allowed.append((image.offset(va, 1), len(bytes.fromhex(expected)), what))
    for va, old, new, what in L.STRINGS:
        allowed.append((image.offset(va, 1), len(L.utf16(old)), what))
    for va, old in L.EMPTIED:
        allowed.append((image.offset(va, 1), len(old), "BugTrap string"))
    for va, old in L.EMPTIED_WIDE:
        allowed.append((image.offset(va, 1), len(L.utf16(old)), "removed button's address"))
    allowed.append((image.offset(L.ERROR_TITLE[0], 1), len(L.ERROR_TITLE[1]), "error title"))
    for operand, old_va, old, suffix, what in L.URLS:
        allowed.append((image.offset(operand, 1), 4, what + " operand"))
        allowed.append((image.offset(old_va, 1), len(L.utf16(old)), what + " old text"))
    for va, left, top, new_left, new_top, what in L.RECTS:
        allowed.append((image.offset(va, 1), 8, what))
    for va, _, what in L.MESSAGE_TABLES:
        allowed.append((image.offset(va, 1), 4, what))
    for va, _, _, what in L.RELOCATED_OPERANDS:
        allowed.append((image.offset(va, 1), 4, what))
    allowed.append((headers.table + 40 * L.DATA_SECTION[0] + 8, 4, ".data's VirtualSize"))
    for langid, (at, size, _) in L.string_block(original, L.CAPTION).items():
        allowed.append((at, size, f"OFFLINE's caption: the strings of {langid:#06x} from {L.CAPTION:#x}"))
    # Headers: section count, size of code, size of image, checksum, the
    # security directory, the sixth section table entry.
    allowed += [(headers.count_at, 2, "section count"), (headers.size_of_code_at, 4, "size of code"),
                (headers.size_of_image_at, 4, "size of image"), (headers.checksum_at, 4, "checksum"),
                (headers.security_at, 8, "security directory"),
                (headers.table + 40 * 5, 40, "section table entry")]
    return allowed


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(args) != 1:
        sys.exit(__doc__)
    with open(args[0], "rb") as file:
        original = file.read()
    code = L.code()
    patched, description = L.build(original, code, site=SITE)
    patched = bytes(patched)
    print(description)
    failures = []

    def check(number, ok, text):
        print(f"{'ok  ' if ok else 'FAIL'} {number}. {text}")
        if not ok:
            failures.append(number)

    headers, old_headers = P.Headers(patched), P.Headers(original)
    sections = headers.sections(patched)
    name, rva, vsize, raw, rsize, characteristics = sections[-1]
    old_end = sections[-2][3] + sections[-2][4]          # where .reloc's bytes end

    # 1. Nothing but the named places differs.
    allowed = ranges_of_the_patch(original, patched, vsize)
    reloc_rva, reloc_size = struct.unpack_from("<II", original, old_headers.reloc_at)
    reloc_at = next(reloc_rva - srva + sraw for _, srva, _, sraw, _, _ in old_headers.sections(original)
                    if srva <= reloc_rva < srva + reloc_size + 1)
    stray, disabled = [], []
    for at in range(old_end):
        if original[at] != patched[at]:
            if reloc_at <= at < reloc_at + reloc_size:
                disabled.append(at)
            elif not any(start <= at < start + length for start, length, _ in allowed):
                stray.append(at)
    check(1, not stray and len(patched) == raw + rsize,
          f"{sum(a != b for a, b in zip(original[:old_end], patched))} bytes differ before the new section, "
          f"all in named places" + (f"; NOT named: {[hex(at) for at in stray[:10]]}" if stray else ""))

    # 2. A well-formed PE.
    security = struct.unpack_from("<II", patched, headers.security_at)
    check(2, len(sections) == 6 and name == L.SECTION_NAME and rva == L.SECTION_RVA and raw == old_end
          and rsize % headers.file_alignment == 0 and vsize <= rsize
          and characteristics == L.SECTION_CHARACTERISTICS and security == (0, 0)
          and struct.unpack_from("<I", patched, headers.size_of_image_at)[0]
          == L.SECTION_RVA + (vsize + 0xFFF) // 0x1000 * 0x1000
          and struct.unpack_from("<I", patched, headers.checksum_at)[0] == P.pe_checksum(patched, headers.checksum_at),
          f"six sections, .skhid of {vsize} bytes at {L.SECTION_VA:#x} (file {raw:#x}), checksum right, no signature")

    # 3. The hook and its way back.
    image = L.Image(bytearray(patched))
    at = image.offset(L.GET_STRING[0], 7)
    jump = patched[at:at + 7]
    target = L.GET_STRING[0] + 5 + struct.unpack_from("<i", jump, 1)[0]
    section = patched[raw:raw + vsize]
    back_at = section.index(b"\x5B\x55\x89\xE5\x51\x8D\x04\x36\xE9") + 8
    back = L.SECTION_VA + back_at + 5 + struct.unpack_from("<i", section, back_at + 1)[0]
    check(3, jump[0] == 0xE9 and jump[5:] == b"\x90\x90" and target == L.SECTION_VA
          and back == L.GET_STRING_BACK == L.GET_STRING[0] + len(L.GET_STRING[1]),
          f"get_string jumps to {target:#x}, the new code comes back to {back:#x}")
    at = image.offset(L.ENTER_KEY[0], 7)
    jump = patched[at:at + 7]
    target = L.ENTER_KEY[0] + 5 + struct.unpack_from("<i", jump, 1)[0]
    done, back = L.enter_key_targets(section)
    check("3a", jump[0] == 0xE9 and jump[5:] == b"\x90\x90" and target == L.SECTION_VA + L.ENTER_KEY_AT
          and section[L.ENTER_KEY_AT:L.ENTER_KEY_AT + 7] == bytes.fromhex("817de400010000")
          and back == L.ENTER_KEY_BACK == L.ENTER_KEY[0] + len(L.ENTER_KEY[1])
          and done == L.ENTER_KEY_DONE,
          f"the message loop jumps to {target:#x}, the new code comes back to {back:#x} "
          f"and, after Enter, to {done:#x}")
    landed = []
    entries_end = L.ENTRIES_AT + 8 * len(L.ENTRY_HOOKS)
    for number, (va, expected, kind, what) in enumerate(L.ENTRY_HOOKS):
        at = image.offset(va, len(bytes.fromhex(expected)))
        site = patched[at:at + len(bytes.fromhex(expected))]
        entry = L.ENTRIES_AT + 8 * number
        jump_to = L.SECTION_VA + entry + 5 + struct.unpack_from("<i", section, entry + 1)[0]
        landed.append(site[0] == (0xE8 if kind == "call" else 0xE9)
                      and va + 5 + struct.unpack_from("<i", site, 1)[0] == L.SECTION_VA + entry
                      and set(site[5:]) <= {0x90} and section[entry] == 0xE9
                      and L.SECTION_VA + entries_end <= jump_to < L.SECTION_VA + len(section))
    check("3c", all(landed), f"{sum(landed)} of {len(L.ENTRY_HOOKS)} language, Allow torrent, Relay and file count "
          "sites reach their code through their entries")
    data_size = struct.unpack_from("<I", patched, headers.table + 40 * L.DATA_SECTION[0] + 8)[0]
    tables_end = entries_end + 8 * len(L.MESSAGE_TABLES)
    for number, (va, _, what) in enumerate(L.MESSAGE_TABLES, L.ROUTE_ENTRY):
        entry = L.ENTRIES_AT + 8 * number
        table = struct.unpack_from("<I", patched, image.offset(va, 4))[0]
        goes_to = L.SECTION_VA + entry + 5 + struct.unpack_from("<i", section, entry + 1)[0]
        check("3d", table == L.SECTION_VA + entry and va in L.relocated(patched)
              and section[entry] == 0xE9 and L.SECTION_VA + tables_end <= goes_to < L.SECTION_VA + len(section)
              and data_size == L.DATA_SECTION[3],
              f"{what}: its dispatch entry is {table:#x} (relocated), its code at {goes_to:#x}; "
              f".data's VirtualSize {data_size:#x}")
    slots = {}
    for slot, (start, size) in L.SLOTS.items():
        slots[slot] = section[start:start + size].split(b"\0")[0].decode("ascii")
    check("3b", slots == {"exe_name": L.DEFAULT_GAME_EXE, "arguments": L.DEFAULT_ARGUMENTS,
                          "server": "selftest.example"},
          f"the new code's values: {slots}")
    tail = section[len(code) - L.OFFLINE_TAIL_SIZE:len(code)].split(b"\0")[0].decode("ascii")
    check("3e", tail == " offline " + L.DEFAULT_ARGUMENTS
          and L.offline_tail(L.UPDATER_NAME, "play -x") == b" offline -x",
          f"OFFLINE's command line after the updater: {tail!r}")
    operands = [(struct.unpack_from("<I", patched, image.offset(va, 4))[0], va in L.relocated(patched))
                for va, _, _, _ in L.RELOCATED_OPERANDS]
    check("3f", operands == [(new, True) for _, _, new, _ in L.RELOCATED_OPERANDS],
          f"OFFLINE's pictures are PLAY's PNGs: {len(operands)} type operands, still relocated")

    # 4. The addresses the launcher opens.
    relocations = L.relocated(patched)
    opened = []
    for operand, old_va, old, suffix, what in L.URLS:
        va = struct.unpack_from("<I", patched, image.offset(operand, 4))[0]
        text = section[va - L.SECTION_VA:].decode("utf-16-le", "replace").split("\0")[0]
        opened.append((what, text, operand in relocations, va % 2 == 0))
    check(4, all(text == SITE + suffix and is_relocated and even
                 for (what, text, is_relocated, even), (_, _, _, suffix, _) in zip(opened, L.URLS)),
          "; ".join(f"{what}: {text}" for what, text, _, _ in opened))

    # 5. Relocations and changed code.
    code_ranges = [(va, len(bytes.fromhex(new))) for va, _, new, _ in L.PATCHES] + [(L.GET_STRING[0], 7),
                                                                                      (L.ENTER_KEY[0], 7)]
    code_ranges += [(va, len(bytes.fromhex(expected))) for va, expected, _, _ in L.ENTRY_HOOKS]
    overlapping = [hex(at) for at in relocations for va, length in code_ranges if va <= at + 3 and at < va + length]
    no_version = L.NO_VERSION[0]
    still = [hex(at) for at in relocations if no_version <= at + 3 and at < no_version + 12]
    disabled_count = 2 + len(L.LANGUAGE_RELOCATIONS)
    check(5, not overlapping and not still and len(disabled) == disabled_count
          and len(relocations) == len(L.relocated(original)) - disabled_count,
          f"no relocation in changed code; {len(disabled)} relocation bytes changed "
          f"(the {disabled_count} disabled entries)")

    # 6. No old address left.
    left = []
    for word in ("survarium.com", "vostokgames", "facebook.com", "twitter.com", "vk.com", "youtube.com"):
        for encoded in (word.encode("ascii"), word.encode("utf-16-le")):
            if encoded in patched:
                left.append(word)
    check(6, not left, "no address of the game's old sites in the file" + (f"; LEFT: {sorted(set(left))}" if left else ""))

    # The page skin is separate from the native window's bitmaps and text.
    # Compare the whole resource section, including every language and all
    # normal/hover/pressed/disabled button and progress-bar images.
    resource = next(section for section in old_headers.sections(original)
                    if section[0].rstrip(b"\0") == b".rsrc")
    resource_at, resource_size = resource[3], resource[4]
    # But OFFLINE's caption: the five blocks read as before with that one string another.
    block, new_block = L.string_block(original, L.CAPTION), L.string_block(patched, L.CAPTION)
    rest = bytearray(patched[resource_at:resource_at + resource_size])
    for langid, _, caption in L.CAPTIONS:
        at, size, texts = block[langid]
        rest[at - resource_at:at - resource_at + size] = original[at:at + size]
        texts[L.CAPTION % 16] = caption
        texts[L.SHOP_CAPTION % 16] = ""
    check(7, rest == original[resource_at:resource_at + resource_size] and new_block == block,
          f"all {resource_size} bytes of the native window's artwork and text resources are unchanged, but "
          f"string {L.CAPTION:#x} of the {len(new_block)} string tables (and {L.SHOP_CAPTION:#x}, emptied): "
          + ", ".join(f"{langid:#06x} {new_block[langid][2][L.CAPTION % 16]!r}" for langid in sorted(new_block)))

    print(f"result: {len(patched)} bytes, sha256 {hashlib.sha256(patched).hexdigest()}")
    if failures:
        sys.exit(f"FAILED: checks {failures}")
    print("ALL CHECKS PASSED")


if __name__ == "__main__":
    main()
