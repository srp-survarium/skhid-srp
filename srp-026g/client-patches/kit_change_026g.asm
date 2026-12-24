; Patch 31: a kit chosen before the match starts is played at once (build
; 2777, client_patch.md section 3.29; the rules: ../docs/notes/
; kit-change-before-start.md). Three entries at fixed offsets (KIT_CHANGE_*
; in patch_026g.py, which checks each hook's target). The profile_changed
; callback's hiding of the kits after a pick (0x233F28) is nops
; (KIT_PICK): the kits stay shown, and the hud's cursor where it is, for
; another pick, before the start and on the death screen alike.
;   nasm -f bin -DCAVE=0xA425EC0 kit_change_026g.asm -o kit_change_026g.section.bin
BITS 32
ORG CAVE

%define SHOWN_STATE 0x1F1C60       ; network client: the time rule's state the camera was last set for
%define IN_PROCESS  3
%define ALIVE       0x33C          ; player: m_is_alive

; The switch itself is Rust, in the respawn rule's tick (patch 506); the entries keep their offsets.
times 0xE1-($-$$) db 0xcc

; The client's view of a spawn into another kit (0x2678E0, slot +60h of the
; client's respawn rule; esi = the network client, eax = the game world),
; after it has made the new kit's player the local one: `push 1` / `call
; 0x1F8200` (the player camera, first person, the input's first person
; mode) at 0x26794D. As the time rule's change does (0x27B1C8, called from
; its tick 0x267AA0 for a tick first played), the camera and the input are
; the player's in play (state 3) and the warmup's otherwise, by the state
; the network client keeps for them (+1F1C60h), which only a first play of
; a tick changes: a rollback that plays a spawn again after play began
; leaves the player in play.
kit_view:
    cmp dword [esi+SHOWN_STATE], IN_PROCESS
    jne .warmup
    push 1
    call 0x1f8200
    ret
.warmup:
    mov edx, eax
    jmp 0x1f8190                    ; switch_to_warmup_camera(edx)
times 0xF9-($-$$) db 0xcc

; game_world_ui (esi; ebp = the local player) when the local player has
; just become alive: at 0x23B7DA `call 0x23A1A0` / `push 0` / ... /
; `call 0x2383B0` (the call that shows or hides the kits, 0x23B7F5). The
; original hides them; while the camera is the warmup's (the state the
; network client set it for is not 3) they are shown, as on the death screen.
ui_alive:
    call 0x23a1a0                   ; with al and edx as the original set them
    call kits_until_play
    jmp 0x23b7fc
times 0x108-($-$$) db 0xcc

; At every update (0x23B7FC, `lea eax,[ebp+0D0h]`): a live local player has
; the kits shown before play and hidden in play (0x2383B0 returns at once
; when they are as asked). eax, ecx and edx are not read after it before
; they are written.
ui_start:
    cmp byte [ebp+ALIVE], 0
    je .done
    call kits_until_play
.done:
    lea eax, [ebp+0xd0]
    ret

; esi = the hud: the kits shown when the state the network client of the
; hud's game set the camera for is not 3, hidden when it is (0x2383B0 with
; eax = the hud and that flag in the low byte, which alone it reads).
kits_until_play:
    mov eax, [esi+0x18]             ; the game world
    mov eax, [eax+0x9c]             ; the game
    mov eax, [eax+0x53ac]           ; the network client (0x23B74F)
    cmp dword [eax+SHOWN_STATE], IN_PROCESS
    setne al
    push eax
    mov eax, esi
    call 0x2383b0
    ret
