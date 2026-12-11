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

; The tank's hud cell (the owner, 2026-12-09: "it can be in the same place"): the
; hud's quick cells 0..5 are the quick keys' (update_local_player_state 0x23B740,
; patch 256); the worn tank is drawn in a seventh, cell 6, after them, display
; only: no quick key uses it. The game's update_quick_slot (0x23A200) keeps a
; cell's cache at ui+1B5Ch + cell x 8, six of them, the ui ending at +1B8Ch
; (game_world's +1D88h follows), so the tank's cell keeps its own,
; tank_cell_cache, in update_quick_slot's copy below. Its key label is "Use
; oxygen tank"'s (hold_keys's hud.cell_key, the cell 6), its Oxygen Rush patch
; 77's activity of the cell.

%define TANK_CELL 6
%define INV_BACK 118h               ; the inventory's slot 3, the back
%define OXYGEN_TANK_VTABLE 0xA1C874
%define CELL_SITE 0x23B7A0          ; quick_slots.activity: the cell drawn from EAX's slot
%define CLEAR_QUICK_SLOT 0x23A380   ; game_world_ui::clear_quick_slot (ESI ui; cell), ret 4

; update_local_player_state at the quick loop's end (0x23B7B3, mov cl,[esi+2DEh];
; ESI ui, EBX inventory, EDI the cell after the last drawn): with a tank on the
; back the tank's cell is drawn through the loop's body (EDI 6, EAX the back),
; which comes back here with EDI 7; without one the cell is cleared once.
global tank_cell_pass
tank_cell_pass:
    cmp edi, TANK_CELL
    ja .on                          ; 7: the tank's cell drawn
    test ebx, ebx
    jz .gone
    mov eax, [ebx + INV_BACK]
    test eax, eax
    jz .gone
    cmp dword [eax], OXYGEN_TANK_VTABLE
    jne .gone
    mov edi, TANK_CELL
    mov eax, 3
    jmp CELL_SITE
.gone:
    mov eax, [tank_cell_cache]
    or eax, [tank_cell_cache + 4]
    jz .on
    and dword [tank_cell_cache], 0
    and dword [tank_cell_cache + 4], 0
    push TANK_CELL
    call CLEAR_QUICK_SLOT
.on:
    mov cl, [esi + 2DEh]
    jmp 0x23B7B9

; update_quick_slot's entry (0x23A200, sub esp,20h / mov ecx,[esi+8]): the tank's
; cell goes to the copy with its own cache.
global tank_cell_slot
tank_cell_slot:
    cmp edi, TANK_CELL
    je tank_cell_update
    sub esp, 20h
    mov ecx, [esi + 8]
    jmp 0x23A206

; clear_player's hud reset after its loop that clears cells 0..5 (0x23B5CC, push 30h /
; push 0 / add esi,1B5Ch, before the six caches' memset): the tank's cell too.
global tank_cell_reset
tank_cell_reset:
    and dword [tank_cell_cache], 0
    and dword [tank_cell_cache + 4], 0
    push TANK_CELL
    call CLEAR_QUICK_SLOT
    push 30h
    push 0
    add esi, 1B5Ch
    jmp 0x23B5D6

; initialize_match at the six caches' memset (0x234AB2, push 30h / lea eax,[ebp+1B5Ch]):
; the movie's cells are a new match's, the tank's cache with them.
global tank_cell_match
tank_cell_match:
    and dword [tank_cell_cache], 0
    and dword [tank_cell_cache + 4], 0
    push 30h
    lea eax, [ebp + 1B5Ch]
    jmp 0x234ABA

; update_quick_slot (0x23A200..0x23A36E) instruction for instruction, its cache
; [esi+edi*8+1B5Ch] tank_cell_cache. ESI ui, EDI the cell, [esp+4] the slot's entry; ret 4.
tank_cell_update:
    sub esp, 20h
    mov ecx, [esi + 8]
    push ebx
    xor eax, eax
    push ebp
    mov ebp, [esp + 2Ch]
    push eax
    push eax
    mov [esp + 18h], eax
    mov [esp + 1Ch], eax
    mov edx, [ecx + 108h]
    mov ecx, [edx + 4]
    push eax
    lea eax, [esp + 1Ch]
    push eax
    call 0x511700                   ; Scaleform::GFx::Movie::CreateObject
    xor ecx, ecx
    xor eax, eax
    mov [esp + 0Ah], cx
    mov ecx, [ebp]
    xor edx, edx
    xor bl, bl
    mov [esp + 8], ax
    mov [esp + 0Ch], dx
    mov [esp + 0Eh], al
    mov [esp + 2Ch], bl
    test ecx, ecx
    je .whole
    mov edx, [ecx]
    mov edx, [edx + 48h]
    lea eax, [esp + 8]
    push eax
    call edx                        ; the item's quick description
    mov ecx, [ebp]
    mov eax, [ecx]
    mov edx, [eax + 58h]
    call edx
    test eax, eax
    je .compare
.whole:
    mov bl, 1
    mov [esp + 2Ch], bl
.compare:
    mov ax, [esp + 8]
    cmp [tank_cell_cache], ax
    jne .changed
    mov cx, [tank_cell_cache + 2]
    cmp cx, [esp + 0Ah]
    jne .changed
    mov dx, [tank_cell_cache + 4]
    cmp dx, [esp + 0Ch]
    jne .changed
    mov cl, [tank_cell_cache + 6]
    cmp cl, [esp + 0Eh]
    jne .changed
    test bl, bl
    jne .changed
    mov edx, [esp + 14h]
    shr edx, 6
    test dl, 1
    je .done
    mov edx, [esp + 18h]
    mov ecx, [esp + 10h]
    mov eax, [ecx]
    mov eax, [eax + 8]
    push edx
    lea edx, [esp + 14h]
    push edx
    call eax                        ; the value let go
    pop ebp
    pop ebx
    add esp, 20h
    ret 4
.changed:
    mov cx, [esp + 0Ah]
    mov dx, [esp + 0Ch]
    mov [tank_cell_cache], ax
    mov al, [esp + 0Eh]
    mov [tank_cell_cache + 2], cx
    mov ecx, [esp + 2Ch]
    push ecx
    mov [tank_cell_cache + 4], dx
    lea edx, [esp + 14h]
    push edx
    mov [tank_cell_cache + 6], al
    lea eax, [esp + 10h]
    push eax
    push edi
    push esi
    call 0x239CC0                   ; game_world_ui::create_slot_value
    mov edx, [esi + 8]
    mov eax, [edx + 108h]
    push 1
    lea ecx, [esp + 14h]
    push ecx
    mov ecx, [eax + 4]
    push 0
    push 0xA038E0                   ; "root.fill_slot"
    call 0x511600                   ; Scaleform::GFx::Movie::Invoke
    mov ecx, [esp + 14h]
    shr ecx, 6
    test cl, 1
    je .done
    mov eax, [esp + 18h]
    mov ecx, [esp + 10h]
    mov edx, [ecx]
    mov edx, [edx + 8]
    push eax
    lea eax, [esp + 14h]
    push eax
    call edx
.done:
    pop ebp
    pop ebx
    add esp, 20h
    ret 4

section .bss
alignb 4
tank_cell_cache:
    resb 8                          ; as a cell's: the description's 7 bytes, 0 none drawn
