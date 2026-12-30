; Patch 67 (build 2777): the kill feed shows a kill through a wall, a kill by
; a ricochet and a kill by pain. The arena's block kill_feed.code (link_026g.py links it;
; patch_026g.py's KILL_FEED_HOOKS call the two entries by their names, and
; KILL_FEED_ARGUMENT widens one load). client_patch.md section 3.55; the
; rules: ../docs/notes/kill-feed-icons.md.
;
; A death makes a kill event in every game alike (rust/patches/src/vostok/
; player_events.rs, patch 521): the victim (+0), the killer (+1), the weapon's
; icon (+2), the cause icon (+4: 1 a headshot, 3 a suicide or no killer, else
; 0) and ours, the marks (+5: 1 through a wall, 2 by pain, 4 by a ricochet;
; crates/game-core/src/kills.rs). When it is played, the hud's
; event handler (0x23B5F0, edi = the node) gives game_world_ui::
; on_player_killed (0x237C70; the hud, victim, killer, weapon icon, cause icon;
; `ret 14h`) the five, which sets the movie's description (action_id,
; who_name ... extra_icon, mastery_icon) and invokes root.add_log_message.
;
; - KILL_FEED_ARGUMENT, at 0x23B6F0: the handler's `movzx edx,byte [edi+4]`
;   reads the word (`movzx edx,word [edi+4]`), so the fifth argument carries
;   the flags in its second byte; on_player_killed reads its first alone
;   (0x2380EA);
; - kill_feed_row, at 0x23814F (`mov edx,[esp+30h] / mov ecx,[esp+2Ch]`, after
;   extra_icon, before mastery_icon): the description's penetration_icon,
;   ricochet_icon and pain_icon, 0 or 1 (GFx ints, set as extra_icon is), then
;   the two moves.
BITS 32
global kill_feed_row
section .text

%define WALL 1
%define PAIN 2
%define RICOCHET 4
%define GFX_INT 3                  ; a GFx value's type: int (extra_icon's)
%define SET_MEMBER 0x14            ; a GFx object interface's SetMember (thiscall: data, name, &value, is a
                                   ; display object; ret 10h)
%define ROW 8                      ; kill_feed_row's frame: the site's esp at [esp+ROW]
%define VALUE 0x14                 ; on_player_killed's frame: a GFx value (+14h interface, +18h type, +1Ch data)
%define OBJECT 0x2C                ; the description (+2Ch interface, +30h type, +34h data)
%define ARGUMENT 0x105             ; the fifth argument's second byte: the flags

; on_player_killed at 0x23814F: the description gets penetration_icon,
; ricochet_icon and pain_icon from the flags, as it got extra_icon; then the site's moves.
%macro SET_FLAG 2                  ; the name, the flag
    mov edx, [esp+ROW+OBJECT+4]
    mov ecx, [esp+ROW+OBJECT]
    and edx, 0x8F
    cmp dl, 0x0A
    sete dl
    movzx edx, dl
    push edx                       ; a display object
    lea edx, [esp+4+ROW+VALUE]
    push edx                       ; &the value
    mov edx, [esp+8+ROW+OBJECT+8]
    mov dword [esp+8+ROW+VALUE+4], GFX_INT
    xor eax, eax
    test bl, %2
    setnz al
    mov [esp+8+ROW+VALUE+8], eax
    mov eax, [ecx]
    mov eax, [eax+SET_MEMBER]
    push dword %1
    push edx
    call eax
%endmacro

kill_feed_row:
    push ebx
    movzx ebx, byte [esp+ROW+ARGUMENT]
    SET_FLAG penetration_icon, WALL
    SET_FLAG ricochet_icon, RICOCHET
    SET_FLAG pain_icon, PAIN
    pop ebx
    mov edx, [esp+4+OBJECT+4]
    mov ecx, [esp+4+OBJECT]
    ret

section .rodata
pain_name: dd pain_text            ; FIND_PART takes the address of a name's pointer
body_name: dd body_text
head_name: dd head_text
pain_text: db "pain", 0
body_text: db "body", 0
head_text: db "head", 0
penetration_icon: db "penetration_icon", 0
ricochet_icon: db "ricochet_icon", 0
pain_icon: db "pain_icon", 0
