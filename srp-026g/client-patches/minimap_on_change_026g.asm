; Patch 407: the minimap's players are sent to the hud movie only when what it
; would be sent changed (rust/patches/src/minimap_on_change.toml's four `code`
; hooks; README "The minimap's players sent on a change (patch 407)").
;
; game_world_ui::update_minimap_players (0x239420, every 40 ms from update_ui
; 0x23B49F) builds an Array and an Object a listed player (player_id,
; is_local_player, player_pos_x/y, player_rotation_in_rad, team,
; is_carrying_item, is_squad_player when the match has squads) and invokes the
; hud movie's root.update_players with it, every time. The movie keeps the last
; array (Minimap._data) and draws every icon from it; nothing else of the movie
; changes its players but that call and root.reset (initialize_match, once a
; match), and it tells the icons' kinds apart by the local team the last
; root.update_local_player gave it (update_minimap_local_player, just before).
;
; Here the function's movie calls are recorded instead of made: its
; CreateArray and CreateObject give values whose object interface is the
; recorder (slots SetMember and SetElement ours), so the function's own code,
; and every patch's verdict inside its loop, runs as before and its calls
; come here in its order. Each is compared with the record of the last pass
; sent, and one that differs written over it. At the function's Invoke the
; pass is sent, the same calls in the same order into the movie (the movie's
; CreateArray, CreateObject, SetMember, SetElement, ObjectRelease, Invoke),
; when it differs from the record sent, when the movie is another, or after
; initialize_match (its root.reset clears the movie's minimap); else nothing.
; The record starts with the local player's key: the team update_local_player
; gave the movie this pass, or none when it was not called (its player not in
; the world), so a change of the team the movie compares with sends the same
; array again, as the game did.
;
; check_minimap_on_change_026g.py runs update_minimap_local_player and this
; function over made-up matches in the original, the build without these four
; sites and the build.
bits 32
%include "engine_026g.inc"
section .text

%define MEMSET 0x424500             ; the CRT's memset (cdecl), initialize_match's at the site
; fields_026g.tsv's
%define PLAYER_INSERTED 33Fh        ; survarium::player.inserted
%define PLAYER_PROFILE 6B8h         ; survarium::player.profile
%define PROFILE_TEAM 45ECh          ; survarium::player_profile.team
; Scaleform::GFx::Value: 24 bytes; its interface, its type, its data
%define VALUE_SIZE 24
%define VALUE_INTERFACE 0
%define VALUE_TYPE 4
%define VALUE_DATA 8
%define VALUE_HIGH 12
%define GFX_BOOL 2
%define GFX_UINT 4
%define GFX_NUMBER 5
%define GFX_OBJECT 8
%define GFX_ARRAY 9
%define GFX_MANAGED 40h
%define GFX_TYPE 8Fh                ; the type less its flags
%define GFX_DISPLAY_OBJECT 0Ah      ; SetMember's last argument: the object is a display object
; A record entry, 16 bytes: what, then three words. A member's what is its
; name (the exe's text, never below 10000h), its words its type and its data
; (a bool's byte, a uint's word, a Number's two; the rest 0).
%define ENTRY_OBJECT 0              ; an object made
%define ENTRY_ELEMENT 1             ; the object made last put into the array: its index
%define ENTRY_LOCAL 2               ; the local player's key: 1 and the team, or 0 (not called)
%define ENTRIES 208                 ; 1 + 20 places x (an object, 8 members, its element)

; engine_movie_invoke is a cdecl thunk; the others are the game's thiscall functions, called
; directly (ECX, the stack's arguments, popped by them)
extern engine_movie_create_array, engine_movie_create_object, engine_movie_invoke
extern engine_gfx_set_member, engine_gfx_set_element, engine_gfx_release

; The pass's next entry, the four words pushed (what last), ret 10h: compared
; with the record's; one that differs is written over it and marks the pass
; new. EBX, ESI, EDI, EBP kept.
record_put:
    mov eax, [record_at]
    cmp eax, ENTRIES
    jb .room
    ud2                             ; past 20 places' objects: the loop has 14h
.room:
    inc dword [record_at]
    shl eax, 4
    add eax, record
    mov ecx, [esp + 4]
    cmp ecx, [eax]
    jne .new
    mov ecx, [esp + 8]
    cmp ecx, [eax + 4]
    jne .new
    mov ecx, [esp + 12]
    cmp ecx, [eax + 8]
    jne .new
    mov ecx, [esp + 16]
    cmp ecx, [eax + 12]
    jne .new
    ret 10h
.new:
    mov byte [record_new], 1
    mov ecx, [esp + 4]
    mov edx, [esp + 8]
    mov [eax], ecx
    mov [eax + 4], edx
    mov ecx, [esp + 12]
    mov edx, [esp + 16]
    mov [eax + 8], ecx
    mov [eax + 12], edx
    ret 10h

; update_minimap_players' Movie::CreateArray (0x23947E; thiscall, the movie,
; the value; ret 4): the pass starts, the value the recorder's array. EDI the
; local player (not 0: 0x239450).
global minimap_on_change_array
minimap_on_change_array:
    mov eax, [esp + 4]
    mov dword [eax + VALUE_INTERFACE], recorder
    mov dword [eax + VALUE_TYPE], GFX_ARRAY
    and dword [eax + VALUE_DATA], 0
    and dword [record_at], 0
    mov byte [record_new], 0
    xor eax, eax                    ; update_minimap_local_player called nothing (0x239A79)
    xor edx, edx
    cmp byte [edi + PLAYER_INSERTED], 0
    je .key
    inc eax
    mov edx, [edi + PLAYER_PROFILE]
    movzx edx, byte [edx + PROFILE_TEAM]    ; the team it gave: movzx ecx,bl (0x239B6D)
.key:
    push 0
    push edx
    push eax
    push ENTRY_LOCAL
    call record_put
    ret 4

; Its Movie::CreateObject (0x239591; thiscall, the movie, (the value, 0, 0, 0);
; ret 10h): an object of the recorder.
global minimap_on_change_object
minimap_on_change_object:
    mov eax, [esp + 4]
    mov dword [eax + VALUE_INTERFACE], recorder
    mov dword [eax + VALUE_TYPE], GFX_OBJECT
    and dword [eax + VALUE_DATA], 0
    push 0
    push 0
    push 0
    push ENTRY_OBJECT
    call record_put
    ret 10h

; The recorder's SetMember (slot +14h; thiscall, (object, name, value,
; display); ret 10h; AL true): bools, uints and Numbers are what the function
; sets.
recorder_set_member:
    mov eax, [esp + 12]
    mov ecx, [eax + VALUE_TYPE]
    mov edx, [eax + VALUE_DATA]
    cmp ecx, GFX_NUMBER
    je .number
    cmp ecx, GFX_UINT
    je .word
    cmp ecx, GFX_BOOL
    je .bool
    ud2
.bool:
    movzx edx, dl
.word:
    push 0
    jmp .put
.number:
    push dword [eax + VALUE_HIGH]
.put:
    push edx
    push ecx
    push dword [esp + 20]           ; the name
    call record_put
    mov al, 1
    ret 10h

; The recorder's SetElement (slot +34h; thiscall, (array, index, value);
; ret 0Ch; AL true): the object made last, at its index.
recorder_set_element:
    push 0
    push 0
    push dword [esp + 16]           ; the index
    push ENTRY_ELEMENT
    call record_put
    mov al, 1
    ret 0Ch

; Its Movie::Invoke (0x2399B5; thiscall, the movie, (root.update_players, 0,
; the array, 1); ret 10h; AL what it answered, which the function does not
; read): the pass sent when it is new to this movie, as the function would
; have sent it.
global minimap_on_change_send
minimap_on_change_send:
    mov eax, [record_at]
    cmp byte [record_new], 0
    jne .send
    cmp eax, [record_count]
    jne .send
    cmp ecx, [record_movie]
    jne .send
    mov al, 1
    ret 10h
.send:
    mov [record_count], eax
    mov [record_movie], ecx
    push ebp
    push ebx
    push esi
    push edi
    sub esp, 3 * VALUE_SIZE
    mov edi, esp                    ; the frame: the array, an object, a member
%define ARRAY edi
%define OBJECT edi + VALUE_SIZE
%define MEMBER edi + 2 * VALUE_SIZE
%define ARGS edi + 3 * VALUE_SIZE + 20     ; the Invoke's: past the four registers and the return
    mov ebp, ecx
    xor eax, eax
    mov [ARRAY + VALUE_INTERFACE], eax
    mov [ARRAY + VALUE_TYPE], eax
    mov [MEMBER + VALUE_INTERFACE], eax
    lea eax, [ARRAY]
    push eax
    mov ecx, ebp
    call engine_movie_create_array
    mov esi, record
    mov ebx, [record_count]
.entry:
    dec ebx
    js .invoke
    mov eax, [esi]
    cmp eax, ENTRY_LOCAL
    je .next
    cmp eax, ENTRY_OBJECT
    je .object
    cmp eax, ENTRY_ELEMENT
    je .element
    mov ecx, [esi + 4]              ; a member: its value
    mov [MEMBER + VALUE_TYPE], ecx
    mov ecx, [esi + 8]
    mov [MEMBER + VALUE_DATA], ecx
    mov ecx, [esi + 12]
    mov [MEMBER + VALUE_HIGH], ecx
    mov ecx, [OBJECT + VALUE_TYPE]  ; display: as the function's (0x239596)
    and ecx, GFX_TYPE
    cmp ecx, GFX_DISPLAY_OBJECT
    sete cl
    movzx ecx, cl
    push ecx
    lea ecx, [MEMBER]
    push ecx
    push eax
    push dword [OBJECT + VALUE_DATA]
    mov ecx, [OBJECT + VALUE_INTERFACE]
    call engine_gfx_set_member
    jmp .next
.object:
    xor eax, eax
    mov [OBJECT + VALUE_INTERFACE], eax
    mov [OBJECT + VALUE_TYPE], eax
    push eax
    push eax
    push eax
    lea ecx, [OBJECT]
    push ecx
    mov ecx, ebp
    call engine_movie_create_object
    jmp .next
.element:
    lea eax, [OBJECT]
    push eax
    push dword [esi + 4]
    push dword [ARRAY + VALUE_DATA]
    mov ecx, [ARRAY + VALUE_INTERFACE]
    call engine_gfx_set_element
    test byte [OBJECT + VALUE_TYPE], GFX_MANAGED    ; released as the function does (0x23992C)
    jz .next
    lea eax, [OBJECT]
    push dword [OBJECT + VALUE_DATA]
    push eax
    mov ecx, [OBJECT + VALUE_INTERFACE]
    call engine_gfx_release
.next:
    add esi, 16
    jmp .entry
.invoke:
    lea eax, [ARRAY]
    push dword [ARGS + 12]          ; the count
    push eax
    push dword [ARGS + 4]           ; the result
    push dword [ARGS]               ; the name
    push ebp
    call engine_movie_invoke
    add esp, 20
    mov bl, al
    test byte [ARRAY + VALUE_TYPE], GFX_MANAGED     ; (0x2399BA)
    jz .done
    lea eax, [ARRAY]
    push dword [ARRAY + VALUE_DATA]
    push eax
    mov ecx, [ARRAY + VALUE_INTERFACE]
    call engine_gfx_release
.done:
    mov al, bl
    add esp, 3 * VALUE_SIZE
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret 10h

; initialize_match's memset of the icon rows (0x234AAA), once a match, before
; its root.reset (0x234AE8) clears the movie's minimap (HUD.reset): the next
; pass is sent whatever it is. Then the memset itself.
global minimap_on_change_match
minimap_on_change_match:
    and dword [record_movie], 0
    jmp MEMSET

section .rodata
align 4
; The values' object interface while a pass is recorded: the AS3 values'
; vtable (0x8FC288, Scaleform::GFx::AS3ValueObjectInterface's) up to SetElement, its
; SetMember and SetElement ours. No other slot is reached: the recorder's
; values are not managed (no AddRef or ObjectRelease).
recorder:
    dd minimap_on_change_recorder_vtable + 4
global minimap_on_change_recorder_vtable
minimap_on_change_recorder_vtable:
    dd 0                                        ; no RTTI locator (the model's 0x8FC284)
    dd 0x65EF70, 0x78C200, 0x78E610, 0x7A05C0   ; +0 .. +0Ch
    dd 0x7CB8A0, recorder_set_member            ; +10h GetMember, +14h SetMember
    dd 0x7CBC60, 0x7CC150, 0x7A0920, 0x7CC4D0   ; +18h .. +24h
    dd 0x7837A0, 0x783800, 0x7CC9D0             ; +28h .. +30h GetElement
    dd recorder_set_element                     ; +34h SetElement

section .bss
alignb 4
record_movie: resd 1                ; the movie the record was sent to; 0 none since initialize_match
record_count: resd 1                ; the record's entries as sent
record_at: resd 1                   ; this pass's entries so far
record_new: resb 4                  ; this pass differs from the record sent
record: resb 16 * ENTRIES
