; Patch 253 (build 2777): six quick places in all, the oxygen tank's among them
; (rust/patches/src/tank_place.toml's `code` hook; docs/notes/quick-slots.md).
;
; The match's six quick keys go to the pockets that hold an item, then the worn
; oxygen tank, then every artefact container
; (inventory::quick_slot_to_inventory_slot 0x2FE7F0). inventory::setup_from_profile
; (0x2FCB70) opens min(artefact slots, 19 - first) containers from the first quick
; slot with no item (`first`, [esp+1Ch], 0Dh..12h; 0x2FD266..0x2FD291), counting
; the tank nowhere: with it, the last container had no key and no hud cell. The
; owner (2026-11-29): "the idea is to have total 6 slots including oxygen tanks".
;
; - tank_place_containers (0x2FD29F, `mov [edi+16Ch],al`, the count's store; EDI
;   the inventory, AL the count, ECX `first`): with an oxygen tank in the back
;   slot (slot 3, +118h; its vtable oxygen_tank's, 0xA1C874, written only by its
;   constructor 0x33E029) the count is at most 12h - first, the places the
;   pockets and the tank leave; then the store, back at 0x2FD2A5. Every register
;   but AL as the original leaves it. Without a tank the count is the original's.
bits 32
section .text

%define INV_BACK 118h               ; the inventory's slot 3 (10Ch + 3 x 4), the back
%define INV_CONTAINERS 16Ch         ; the containers' count (byte)
%define OXYGEN_TANK_VTABLE 0xA1C874
%define LAST_QUICK 12h              ; the last quick slot, 18
%define COUNT_BACK 0x2FD2A5         ; the range's pointer stored next

global tank_place_containers
tank_place_containers:
    push edx
    mov edx, [edi + INV_BACK]
    test edx, edx
    jz .store
    cmp dword [edx], OXYGEN_TANK_VTABLE
    jne .store
    mov dl, LAST_QUICK
    sub dl, cl                      ; the places past the pockets, the tank's aside
    cmp al, dl
    jbe .store
    mov al, dl
.store:
    pop edx
    mov [edi + INV_CONTAINERS], al
    jmp COUNT_BACK
