; Patch 256 (build 2777): any quick place on any quick key
; (rust/patches/src/quick_keys.toml's `code` hook; docs/notes/quick-slots.md).
;
; game_world_ui::update_local_player_state (0x23B740) draws the hud's six quick
; cells in a loop: cell n from the walk's ordinal n (quick_slot_to_inventory_slot
; 0x2FE7F0 at 0x23B796), and it ends at the walk's first 17h (cmp eax,17h / jz
; 0x23B7B3 at 0x23B79B). With the kit's own order a key's place may be any
; ordinal, and a key after an empty one may still have a place, so the loop must
; not end there: patch 256's cell hook (quick_slots.activity, 0x23B7A0, before
; patch 77's) decides for every cell, the end too (its exit `end` is the jz's
; 0x23B7B3).
;
; - quick_keys_walk_end (0x23B79B): on to 0x23B7A0, every register and the
;   flags as the call left them (the jz's test is the hook's now).
bits 32
section .text

%define CELL_HOOK 0x23B7A0          ; quick_slots.activity

global quick_keys_walk_end
quick_keys_walk_end:
    jmp CELL_HOOK
