; Patch 418 (build 2777): the shooting range's sandbox weapon on the lobby's workbench
; (rust/patches/src/range_bench.toml's one `code` hook; the logic is the Rust patch range_bench,
; client_patch.md section 3.156).
;
; start_item_upgrade (0x265DE0) ends with place_decal_markers(character, item) (0x265F80, `ret 8`),
; which looks the item up in the account's inventory and reads its records with no test of the
; find's answer (0x265FC9..0x265FE4: [0+64h] for an item the inventory lacks). The sandbox weapon
; has no inventory item: its id (RANGE_BENCH_ITEM, range_bench.rs SANDBOX_ITEM) is one no item has.
; Its `push edi / push esi / call 0x265F80` at 0x265EFE jumps here: the call as it was for every
; other item; for the sandbox's, only the markers' release the call makes first (0x2662E0, what it
; does for an item with no decal records past the find), and +D520h left as it was (only the decal
; editor reads it, and patch 418 swallows the editor's calls while the sandbox is open).
bits 32
section .text

%include "engine_026g.inc"

%define MARKERS 0x265F80        ; place_decal_markers: stdcall (character, item), ret 8
%define BACK 0x265F05           ; start_item_upgrade's pop ebp / ret
%define RANGE_BENCH_ITEM 0xFFFFFE00

global range_bench_markers
range_bench_markers:            ; esi the character, edi the window's item id
    cmp edi, RANGE_BENCH_ITEM
    je .sandbox
    push edi
    push esi
    call MARKERS
    jmp BACK
.sandbox:
    push esi
    call engine_lobby_character_clear_decal_markers
    add esp, 4
    jmp BACK
