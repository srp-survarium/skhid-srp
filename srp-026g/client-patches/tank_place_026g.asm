; Patch 254: the worn oxygen tank never takes a quick key (docs/notes/quick-slots.md).
; inventory::quick_slot_to_inventory_slot (0x2FE7F0) counts the back slot (3) when
; it holds an item of a quick kind: only the oxygen tank is one. Skip it, so the
; pockets and the containers have the six keys; the tank has its own key (patch 252).
bits 32
section .text
global tank_place_count_item
tank_place_count_item:
    cmp edi, 3
    je 0x2fe837                     ; the back: the next slot, uncounted
    mov ecx, ebx
    inc ebx
    cmp ecx, [esp + 0x18]
    jmp 0x2fe835
