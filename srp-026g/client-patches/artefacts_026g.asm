; Patch 54: the artefacts (build 2777): Spring's aim time and stopping power,
; Lifebone's heal, Onyx fired together reducing a hit once (2026-10-25). Its numbers
; are in the artefacts' configs (release/content.tsv artefacts.tsv); this
; is what the stock code could not read or do.
; The arena's block artefacts.code (link_026g.py links it; patch_026g.py's
; ARTEFACTS_HOOKS jump to the entries by their names).
; client_patch.md section 3.51; the rules: ../docs/notes/artefacts.md.
;
; A Spring (artefact_spring_core, type 6) keeps its config at +340h, filled
; by its loader 0x33ACF0 (esi = +340h, ebx = the config's `data`): five
; character modifier nodes {prev, next, index, value} and the active
; duration (+390h). The passive's are +340h (4 movement_speed) and +350h
; (5 max_carried_weight, 0 in retail); the active's +360h (4), +370h (3
; stamina_regeneration_speed), +380h (19 stamina_spending_speed). A node is
; linked into the holder's list of its index: holder+6B8h + kit (+115h) *
; 704h + index * 14h + 204h, {count, head, tail, ?, sorted flag +10h}; the
; getter 0x2D5AE0 sums the values of a list's nodes.
;
; The patch: the passive's +350h node becomes aim_time (49) with the value of
; `passive/aim_time_mod`; two more nodes after the object's own fields (both
; sizes, 0x25E7A8 and 0x2EEA74, grow to 3F8h) are the active's: +3B8h
; aim_time with `active/aim_time_mod`, +3C8h list 42 with
; `active/stopping_power_mod`.
; List 42 (artefact_synergy, which no code of 0.26g reads and no config
; sets) is the stagger's: a hit's slow is times max(0, 1 + its sum).
; Spring II (the artefact tree, patch 109; artefact-skills.md): two reload
; speed nodes (list 13) after those, +3D8h the passive's and +3E8h the
; active's, their values given at the passive's link. Which nodes go in and
; out when is in rust/patches/src/vostok/spring.rs.
BITS 32
global artefacts_loader, artefacts_stagger, artefacts_popup
extern medical_skills_on_stopping  ; patch 94's generated entry (rust_patches.md, `entry`)
section .text

%define CONFIG_CHILD 0xF6B10       ; eax = a config value, edi = a key: eax = its child
%define ACTIVE_KEY 0xA1C230        ; "active", the loader's own
%define PASSIVE_KEY 0xA1C1FC       ; "passive"
%define LOADER_BACK 0x33AE1A       ; `movss [esi+4Ch],xmm0`
%define GETTER 0x2D5AE0            ; eax = a kit's modifiers, esi = an index; (B, k): xmm0, `ret 8`
%define STAGGER_BACK 0x2DBD91      ; `comiss xmm2,xmm0`
%define POPUP_SHOW 0x25F9E8        ; Onyx's client update: `push 14h`, then set_parameterized_message
%define POPUP_SKIP 0x25F9F8        ; ... after it: the state seen, the function's end
%define AIM_TIME 0x31              ; the aim_time modifier's index (49)
%define STOPPING 0x2A              ; list 42: the stagger's multiplier
%define AIM_NODE 0x3B8             ; the active's aim_time node in a Spring
%define STOP_NODE 0x3C8            ; the active's stopping power node
%define RELOAD 0xD                 ; the reload_speed modifier's index (13)
%define RELOAD_PASSIVE_NODE 0x3D8  ; Spring II's reload node of the passive
%define RELOAD_ACTIVE_NODE 0x3E8   ; ... of the active
%define FIRST_SLOT 13              ; the inventory's artefact slots, 13..18
%define LAST_SLOT 18

artefacts_loader:
    jmp near loader                ; +0  from 0x33AE13
artefacts_stagger:
    jmp near stagger               ; +5  from 0x2DBD89
artefacts_popup:
    jmp near onyx_popup            ; +10 from 0x25F9DD

; The loader at 0x33AE13 `mov dword [esi+48h],13h` (the active's third
; node): ebx = `data`, esi = the config; eax, edi and xmm0 are the next
; instructions' (the third node's value, the duration's lookup).
loader:
    mov dword [esi+0x48], 0x13
    pushad
    sub esp, 16
    movups [esp], xmm0
    mov edi, PASSIVE_KEY
    mov ebp, aim_key
    call value                     ; xmm0 = passive/aim_time_mod
    mov dword [esi+0x18], AIM_TIME
    movss [esi+0x1C], xmm0
    mov edi, ACTIVE_KEY
    call value                     ; xmm0 = active/aim_time_mod
    lea edx, [esi+AIM_NODE-0x340]
    mov ecx, AIM_TIME
    call node
    mov edi, ACTIVE_KEY
    mov ebp, stopping_key
    call value                     ; xmm0 = active/stopping_power_mod
    lea edx, [esi+STOP_NODE-0x340]
    mov ecx, STOPPING
    call node
    xorps xmm0, xmm0               ; Spring II's two: values at the passive's link
    lea edx, [esi+RELOAD_PASSIVE_NODE-0x340]
    mov ecx, RELOAD
    call node
    lea edx, [esi+RELOAD_ACTIVE_NODE-0x340]
    call node
    movups xmm0, [esp]
    add esp, 16
    popad
    jmp LOADER_BACK

; xmm0 = data/<edi>/<ebp> as a float (an int is converted, as the loader
; does). ebx = `data`; ebp and esi kept.
value:
    mov eax, ebx
    call CONFIG_CHILD
    mov edi, ebp
    call CONFIG_CHILD
    cmp word [eax+0x14], 2
    jne .int
    movss xmm0, [eax]
    ret
.int:
    cvtsi2ss xmm0, [eax]
    ret

; edx = a node: {0, 0, ecx, xmm0}.
node:
    xor eax, eax
    mov [edx], eax
    mov [edx+4], eax
    mov [edx+8], ecx
    movss [edx+0xC], xmm0
    ret

; The player's stagger 0x2DBCD0 at 0x2DBD89 `movss xmm2,[esi+31Ch]` (both
; ways there, the hits' loop or none): esi = the player, xmm0 and the local
; [esp+14h] = the sum of the recent hits' stopping power (the min after it
; reads the local), xmm1 0. The sum becomes M42(sum): times max(0, 1 + list
; 42), so an active Spring's -1 takes the slow away; then the medical
; skills' Unflinching (patch 94's entry medical_skills_on_stopping, cdecl:
; the player, the sum in and out; it keeps every register) times its own.
stagger:
    push esi
    sub esp, 8
    mov dword [esp+4], 0x3F800000  ; k = 1.0
    movss [esp], xmm0              ; B = the sum
    movzx eax, byte [esi+0x115]
    imul eax, eax, 0x704
    add eax, [esi+0x6B8]
    add eax, 0xF4                  ; the kit's modifiers
    mov esi, STOPPING
    call GETTER
    pop esi
    sub esp, 4
    movss [esp], xmm0              ; the sum, Spring's factor applied
    push esi                       ; the player
    call medical_skills_on_stopping
    add esp, 4
    movss xmm0, [esp]              ; the sum, Unflinching's factor applied
    add esp, 4
    movss [esp+0x14], xmm0
    xorps xmm1, xmm1
    movss xmm2, [esi+0x31C]
    jmp STAGGER_BACK

; Onyx's client update 0x25F640 (ecx = ebx = the Onyx +F20h) when it sees
; the state turn 4 for the local player's Onyx, at 0x25F9DD `mov ecx,
; [ebx-0C30h] / push 0BB8h`: the activation hint (+2F0h) shown by
; set_parameterized_message 0x2375C0 (the text, 21h, 14h, 3000 ms). Now
; its time on screen is the active's time left (+F14h, ms), which the hud
; writes for the hint's %s in seconds; and of the Onyx one press fired
; (state 4, the same activation time +2A0h) only the first of the slots
; shows it, so a press shows it once. An Onyx in no slot shows its own.
; esi (the game) is kept; eax, ecx, edx and edi are free there.
onyx_popup:
    push esi
    lea edi, [ebx-0xF20]           ; the Onyx
    mov eax, [edi+0x250]           ; the inventory
    test eax, eax
    jz .show
    mov edx, FIRST_SLOT
.slot:
    mov ecx, [eax+0x10C+edx*4]
    test ecx, ecx
    jz .next
    cmp ecx, edi
    je .show                       ; it is the first of its press
    mov esi, [ecx]
    cmp esi, [edi]
    jne .next
    cmp dword [ecx+0x280], 4
    jne .next
    mov esi, [ecx+0x2A0]
    cmp esi, [edi+0x2A0]
    je .skip                       ; an Onyx before it, fired by the same press
.next:
    inc edx
    cmp edx, LAST_SLOT
    jbe .slot
.show:
    pop esi
    mov ecx, [ebx-0xC30]           ; the activation hint
    push dword [ebx-0xC]           ; its time on screen: the active's time left, ms
    jmp POPUP_SHOW
.skip:
    pop esi
    jmp POPUP_SKIP

aim_key:
    db "aim_time_mod", 0
stopping_key:
    db "stopping_power_mod", 0
